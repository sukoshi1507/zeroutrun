// SPDX-License-Identifier: MIT
//! The switch to the external screen of the display kit, after ZeroTivi's (same rules, a leaner machine).
//!
//! The panel has no MISO line: nothing can tell whether a screen is plugged in. So the switch starts from the built-in screen,
//! shows test bands on the external one and asks whether they are seen (an answer, or 10 s of silence: back to the built-in
//! screen). Any failure falls back to the built-in screen with a short message. The panel is reached directly from this
//! process: the Gh0st OS sandbox leaves SPI, GPIO and the 5 V rail to the user's groups, and refuses `systemctl --user`.
//!
//! The worker thread owns the panel: starting it takes 1 to 6 s (the 5 V rail must have been off for 5 s) and a picture takes
//! 20 ms or more on a bus shared with the built-in screen, none of which may stall the game. One picture is in flight and one
//! waits behind it; an older waiting picture is dropped.

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, sleep, JoinHandle};
use std::time::{Duration, Instant};
use zeroutrun_ext::hardware::{self, Real};
use zeroutrun_ext::{Display, Hardware, HwError, H, W};

pub const CONFIRM_TIMEOUT: Duration = Duration::from_secs(10);
pub const NOTICE_TIME: Duration = Duration::from_secs(4);
/// How long the main loop waits for the worker to close the panel when the app leaves.
// Gh0st OS gives 3 s after SIGTERM, and the player and the last picture are still to be stopped after this: 1.5 s here.
const SHUTDOWN_WAIT: Duration = Duration::from_millis(1500);
/// Bytes of a whole picture for the panel (RGB565).
pub const PICTURE_BYTES: usize = W * H * 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExtError {
    /// Another program owns the panel.
    Busy(String),
    Other(String),
}

/// One open conversation with the panel.
pub trait Link: Send {
    /// Shows the test bands.
    fn probe(&mut self) -> Result<(), ExtError>;
    /// Shows a whole picture (`PICTURE_BYTES`, big endian). Only the rows that changed need to be sent.
    fn frame(&mut self, picture: &[u8]) -> Result<(), ExtError>;
    /// Blank the panel, put it to sleep and cut the 5 V. Best effort.
    fn close(self: Box<Self>);
}

pub trait Connect: Send {
    fn connect(&mut self) -> Result<Box<dyn Link>, ExtError>;
}

/// Six bands of colour, the decisive test of the hardware notes: it tells a wrong panel size, a wrong speed or a wrong chip
/// select apart.
pub fn test_bands() -> Vec<u8> {
    const BANDS: [u16; 6] = [0xF800, 0x07E0, 0x001F, 0xFFE0, 0xF81F, 0xFFFF];
    let mut out = Vec::with_capacity(PICTURE_BYTES);
    for y in 0..H {
        let c = BANDS[y * BANDS.len() / H];
        for _ in 0..W {
            out.extend_from_slice(&c.to_be_bytes());
        }
    }
    out
}

/// Inclusive runs of rows that differ between two pictures.
pub fn changed_runs(previous: &[u8], current: &[u8]) -> Vec<(usize, usize)> {
    crate::fb::changed_row_runs(previous, current, W * 2)
}

fn map_hw(e: HwError) -> ExtError {
    match e {
        HwError::Busy(t) => ExtError::Busy(t),
        HwError::Failed(t) => ExtError::Other(t),
    }
}

/// Drives the panel from this process. Nothing is opened until the first start.
pub struct DirectConnect;

impl Connect for DirectConnect {
    fn connect(&mut self) -> Result<Box<dyn Link>, ExtError> {
        let mut hw = Real { speed_hz: 50_000_000 };
        let display = hw.acquire().map_err(map_hw)?;
        Ok(Box::new(RealLink { hw, display: Some(display), previous: Vec::new() }))
    }
}

/// A file in the place of the panel: how the external screen is tried on a PC (`ZEROUTRUN_EXT_FILE`). Each picture is written
/// whole, big endian, as the panel would get it.
pub struct FileConnect(pub std::path::PathBuf);

struct FileLink(std::path::PathBuf);

impl Connect for FileConnect {
    fn connect(&mut self) -> Result<Box<dyn Link>, ExtError> {
        Ok(Box::new(FileLink(self.0.clone())))
    }
}

impl Link for FileLink {
    fn probe(&mut self) -> Result<(), ExtError> {
        self.frame(&test_bands())
    }

    fn frame(&mut self, picture: &[u8]) -> Result<(), ExtError> {
        std::fs::write(&self.0, picture).map_err(|e| ExtError::Other(e.to_string()))
    }

    fn close(self: Box<Self>) {}
}

/// The link on the real panel.
struct RealLink {
    hw: Real,
    display: Option<<Real as Hardware>::D>,
    previous: Vec<u8>,
}

impl RealLink {
    fn send(&mut self, picture: &[u8], whole: bool) -> Result<(), ExtError> {
        let Some(display) = self.display.as_mut() else { return Err(ExtError::Other("the panel is closed".into())) };
        let runs = if whole || self.previous.len() != picture.len() { vec![(0, H - 1)] } else { changed_runs(&self.previous, picture) };
        for (y0, y1) in runs {
            display.write_rows(y0, &picture[y0 * W * 2..(y1 + 1) * W * 2]).map_err(|e| ExtError::Other(format!("write failed: {e}")))?;
        }
        self.previous.clear();
        self.previous.extend_from_slice(picture);
        Ok(())
    }
}

impl Link for RealLink {
    fn probe(&mut self) -> Result<(), ExtError> {
        self.send(&test_bands(), true)
    }

    fn frame(&mut self, picture: &[u8]) -> Result<(), ExtError> {
        self.send(picture, false)
    }

    fn close(mut self: Box<Self>) {
        let _ = self.send(&vec![0u8; PICTURE_BYTES], true);
        if let Some(d) = self.display.take() {
            self.hw.release(d);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The built-in screen only.
    Off,
    /// The panel is being powered and initialised; the built-in screen keeps the game.
    Starting,
    /// The test bands are on the external screen, waiting for the answer.
    Confirming,
    /// The game is on the external screen.
    On,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    Unavailable,
    Busy,
    Lost,
    Back,
}

enum Cmd {
    Open { generation: u64, probe: bool },
    Frame { generation: u64, picture: Vec<u8> },
    Close,
    Shutdown,
}

enum Ev {
    Confirm { generation: u64 },
    On { generation: u64 },
    Failed { generation: u64, error: ExtError },
    FrameDone { generation: u64, result: Result<(), ExtError> },
}

struct Worker {
    tx: Sender<Cmd>,
    join: Option<JoinHandle<()>>,
}

pub struct Ext {
    worker: Option<Worker>,
    ev_rx: Receiver<Ev>,
    wake_rx: Option<OwnedFd>,
    phase: Phase,
    since: Instant,
    confirmed: bool,
    notice: Option<(Notice, Instant)>,
    generation: u64,
    frame_in_flight: bool,
    /// One slot only, replaced by the latest picture while one is in flight.
    pending: Option<Vec<u8>>,
    /// Pictures sent and dropped since the start, for the log.
    pub sent: u32,
    pub dropped: u32,
}

fn wake_pair() -> Option<(OwnedFd, OwnedFd)> {
    let mut fds = [0 as libc::c_int; 2];
    // SAFETY: the array has room for two descriptors; pipe2 initialises both on success.
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) } != 0 {
        return None;
    }
    // SAFETY: both descriptors were just created and are owned by the returned values.
    Some(unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) })
}

fn emit(tx: &Sender<Ev>, wake: &Option<OwnedFd>, ev: Ev) {
    if tx.send(ev).is_ok() {
        if let Some(fd) = wake {
            let byte = 1u8;
            // SAFETY: one valid byte in scope, non-blocking write to our own pipe; a full pipe is already readable.
            let _ = unsafe { libc::write(fd.as_raw_fd(), std::ptr::from_ref(&byte).cast(), 1) };
        }
    }
}

fn spawn_worker(mut connect: Box<dyn Connect>, rx: Receiver<Cmd>, ev_tx: Sender<Ev>, wake: Option<OwnedFd>) -> JoinHandle<()> {
    thread::Builder::new()
        .name("zeroutrun-ext-panel".into())
        .spawn(move || {
            let mut link: Option<Box<dyn Link>> = None;
            while let Ok(cmd) = rx.recv() {
                match cmd {
                    Cmd::Open { generation, probe } => match connect.connect() {
                        Ok(mut l) => {
                            if probe {
                                match l.probe() {
                                    Ok(()) => {
                                        link = Some(l);
                                        emit(&ev_tx, &wake, Ev::Confirm { generation });
                                    }
                                    Err(e) => {
                                        l.close();
                                        emit(&ev_tx, &wake, Ev::Failed { generation, error: e });
                                    }
                                }
                            } else {
                                link = Some(l);
                                emit(&ev_tx, &wake, Ev::On { generation });
                            }
                        }
                        Err(e) => emit(&ev_tx, &wake, Ev::Failed { generation, error: e }),
                    },
                    Cmd::Frame { generation, picture } => {
                        let result = match link.as_mut() {
                            Some(l) => l.frame(&picture),
                            None => Err(ExtError::Other("no external screen link".into())),
                        };
                        if result.is_err() {
                            if let Some(l) = link.take() {
                                l.close();
                            }
                        }
                        emit(&ev_tx, &wake, Ev::FrameDone { generation, result });
                    }
                    Cmd::Close => {
                        if let Some(l) = link.take() {
                            l.close();
                        }
                    }
                    Cmd::Shutdown => break,
                }
            }
            if let Some(l) = link.take() {
                l.close();
            }
        })
        .expect("cannot spawn the external screen worker")
}

/// Waits for the worker to finish for at most `limit`. False when it did not: it is left behind, still closing the panel.
fn join_bounded(handle: JoinHandle<()>, limit: Duration) -> bool {
    let started = Instant::now();
    while !handle.is_finished() {
        if started.elapsed() >= limit {
            return false;
        }
        sleep(Duration::from_millis(5));
    }
    let _ = handle.join();
    true
}

impl Ext {
    pub fn new(connect: Box<dyn Connect>, confirmed: bool, now: Instant) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (ev_tx, ev_rx) = mpsc::channel();
        let (wake_rx, wake_tx) = match wake_pair() {
            Some((rx, tx)) => (Some(rx), Some(tx)),
            None => (None, None),
        };
        let join = spawn_worker(connect, cmd_rx, ev_tx, wake_tx);
        Self {
            worker: Some(Worker { tx: cmd_tx, join: Some(join) }),
            ev_rx,
            wake_rx,
            phase: Phase::Off,
            since: now,
            confirmed,
            notice: None,
            generation: 0,
            frame_in_flight: false,
            pending: None,
            sent: 0,
            dropped: 0,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn confirmed(&self) -> bool {
        self.confirmed
    }

    pub fn notice(&self) -> Option<Notice> {
        self.notice.map(|(n, _)| n)
    }

    /// File descriptor the main loop can poll to wake as soon as the worker answers.
    pub fn wake_fd(&self) -> Option<RawFd> {
        self.wake_rx.as_ref().map(AsRawFd::as_raw_fd)
    }

    /// The game goes to the external screen: the picture to send is the 320x240 one.
    pub fn is_on(&self) -> bool {
        self.phase == Phase::On
    }

    fn send_cmd(&self, cmd: Cmd) -> bool {
        self.worker.as_ref().is_some_and(|w| w.tx.send(cmd).is_ok())
    }

    /// Connects. Without a previous confirmation, shows the test bands and waits for the answer.
    pub fn start(&mut self, now: Instant) {
        if self.phase != Phase::Off {
            return;
        }
        self.notice = None;
        self.generation = self.generation.wrapping_add(1);
        self.phase = Phase::Starting;
        self.since = now;
        self.frame_in_flight = false;
        self.pending = None;
        hardware::clear_interrupt();
        if !self.send_cmd(Cmd::Open { generation: self.generation, probe: !self.confirmed }) {
            self.fail(&ExtError::Other("the external screen worker stopped".into()), now);
        }
    }

    fn fail(&mut self, e: &ExtError, now: Instant) {
        eprintln!("zeroutrun: external screen: {e:?}");
        self.phase = Phase::Off;
        self.frame_in_flight = false;
        self.pending = None;
        self.notice = Some((if matches!(e, ExtError::Busy(_)) { Notice::Busy } else { Notice::Unavailable }, now));
    }

    fn lost(&mut self, e: &ExtError, now: Instant) {
        eprintln!("zeroutrun: external screen lost: {e:?}");
        self.stop(Some(Notice::Lost), now);
    }

    /// Back to the built-in screen only. The panel is put to sleep and the 5 V cut.
    pub fn stop(&mut self, notice: Option<Notice>, now: Instant) {
        self.generation = self.generation.wrapping_add(1);
        self.frame_in_flight = false;
        self.pending = None;
        let _ = self.send_cmd(Cmd::Close);
        self.phase = Phase::Off;
        self.notice = notice.map(|n| (n, now));
    }

    pub fn toggle(&mut self, now: Instant) {
        match self.phase {
            Phase::Off => self.start(now),
            _ => self.stop(Some(Notice::Back), now),
        }
    }

    /// The answer to "do you see the picture?". Ignored outside the confirmation.
    pub fn answer(&mut self, yes: bool, now: Instant) {
        if self.phase != Phase::Confirming {
            return;
        }
        if yes {
            self.confirmed = true;
            self.phase = Phase::On;
        } else {
            self.stop(Some(Notice::Back), now);
        }
    }

    fn handle_event(&mut self, ev: Ev, now: Instant) -> bool {
        match ev {
            Ev::Confirm { generation } if generation == self.generation && self.phase == Phase::Starting => {
                self.phase = Phase::Confirming;
                self.since = now;
                true
            }
            Ev::On { generation } if generation == self.generation && self.phase == Phase::Starting => {
                self.phase = Phase::On;
                true
            }
            Ev::Failed { generation, error } if generation == self.generation && self.phase == Phase::Starting => {
                self.fail(&error, now);
                true
            }
            Ev::FrameDone { generation, result } if generation == self.generation && self.phase == Phase::On => match result {
                Ok(()) => {
                    self.frame_in_flight = false;
                    self.sent += 1;
                    if let Some(picture) = self.pending.take() {
                        if !self.send_picture(picture) {
                            self.lost(&ExtError::Other("the external screen worker stopped".into()), now);
                            return true;
                        }
                    }
                    false
                }
                Err(e) => {
                    self.lost(&e, now);
                    true
                }
            },
            _ => false,
        }
    }

    fn drain_events(&mut self, now: Instant) -> bool {
        if let Some(fd) = &self.wake_rx {
            let mut buf = [0u8; 64];
            loop {
                // SAFETY: the buffer is valid for its length and the descriptor is ours, non-blocking.
                let n = unsafe { libc::read(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
                if n <= 0 {
                    break;
                }
            }
        }
        let mut changed = false;
        while let Ok(ev) = self.ev_rx.try_recv() {
            changed |= self.handle_event(ev, now);
        }
        changed
    }

    /// Time passes: worker answers are processed, the confirmation times out, a message fades. True when something changed.
    pub fn tick(&mut self, now: Instant) -> bool {
        let mut changed = self.drain_events(now);
        if self.phase == Phase::Confirming && now.saturating_duration_since(self.since) >= CONFIRM_TIMEOUT {
            self.stop(Some(Notice::Back), now);
            changed = true;
        }
        if let Some((_, at)) = self.notice {
            if now.saturating_duration_since(at) >= NOTICE_TIME {
                self.notice = None;
                changed = true;
            }
        }
        changed
    }

    /// How long until [`Ext::tick`] has something to do, if it has.
    pub fn deadline(&self, now: Instant) -> Option<Duration> {
        let confirm = (self.phase == Phase::Confirming).then(|| CONFIRM_TIMEOUT.saturating_sub(now.saturating_duration_since(self.since)));
        let notice = self.notice.map(|(_, at)| NOTICE_TIME.saturating_sub(now.saturating_duration_since(at)));
        match (confirm, notice) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// Seconds left to answer.
    pub fn confirm_left(&self, now: Instant) -> Option<u64> {
        (self.phase == Phase::Confirming).then(|| CONFIRM_TIMEOUT.saturating_sub(now.saturating_duration_since(self.since)).as_secs() + 1)
    }

    fn send_picture(&mut self, picture: Vec<u8>) -> bool {
        if self.send_cmd(Cmd::Frame { generation: self.generation, picture }) {
            self.frame_in_flight = true;
            true
        } else {
            false
        }
    }

    /// Sends a whole 320x240 picture (RGB565 big endian) when the game is on the external screen. At most one picture is in
    /// flight and one waits behind it; an older waiting picture is dropped.
    pub fn present(&mut self, picture: &[u8], now: Instant) {
        if self.phase != Phase::On {
            return;
        }
        if self.frame_in_flight {
            if self.pending.replace(picture.to_vec()).is_some() {
                self.dropped += 1;
            }
        } else if !self.send_picture(picture.to_vec()) {
            self.lost(&ExtError::Other("the external screen worker stopped".into()), now);
        }
    }

    /// Frees the panel without a message (the app is leaving).
    pub fn shutdown(&mut self) {
        self.phase = Phase::Off;
        self.pending = None;
        self.frame_in_flight = false;
        self.notice = None;
        self.generation = self.generation.wrapping_add(1);
        let Some(worker) = self.worker.take() else { return };
        hardware::interrupt_acquire();
        let Worker { tx, mut join } = worker;
        let _ = tx.send(Cmd::Shutdown);
        drop(tx);
        if let Some(handle) = join.take() {
            if !join_bounded(handle, SHUTDOWN_WAIT) {
                // the worker is stuck in the middle of closing the panel and the process is about to go: the 5 V rail must not be
                // left on, nor the time of the cut left unwritten (the next start would not wait out the cool-down)
                eprintln!("zeroutrun: the external screen did not close in time, cutting the 5 V");
                hardware::power_off();
            }
        }
    }
}

impl Drop for Ext {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    type Log = Arc<Mutex<Vec<String>>>;

    struct FakeLink {
        log: Log,
        fail_probe: Option<ExtError>,
        fail_frames: bool,
    }

    impl Link for FakeLink {
        fn probe(&mut self) -> Result<(), ExtError> {
            self.log.lock().unwrap().push("probe".into());
            self.fail_probe.clone().map_or(Ok(()), Err)
        }
        fn frame(&mut self, picture: &[u8]) -> Result<(), ExtError> {
            assert_eq!(picture.len(), PICTURE_BYTES);
            self.log.lock().unwrap().push(format!("frame {}", picture[0]));
            if self.fail_frames {
                Err(ExtError::Other("write".into()))
            } else {
                Ok(())
            }
        }
        fn close(self: Box<Self>) {
            self.log.lock().unwrap().push("close".into());
        }
    }

    #[derive(Clone, Default)]
    struct Options {
        refuse: Option<ExtError>,
        fail_probe: Option<ExtError>,
        fail_frames: bool,
    }

    struct FakeConnect {
        log: Log,
        o: Options,
    }

    impl Connect for FakeConnect {
        fn connect(&mut self) -> Result<Box<dyn Link>, ExtError> {
            self.log.lock().unwrap().push("connect".into());
            if let Some(e) = self.o.refuse.clone() {
                return Err(e);
            }
            Ok(Box::new(FakeLink { log: self.log.clone(), fail_probe: self.o.fail_probe.clone(), fail_frames: self.o.fail_frames }))
        }
    }

    fn ext(confirmed: bool, o: Options) -> (Ext, Log, Instant) {
        let log: Log = Arc::default();
        let now = Instant::now();
        (Ext::new(Box::new(FakeConnect { log: log.clone(), o }), confirmed, now), log, now)
    }

    fn wait_until(e: &mut Ext, limit: Duration, mut done: impl FnMut(&Ext) -> bool) -> bool {
        let t = Instant::now();
        while t.elapsed() < limit {
            e.tick(Instant::now());
            if done(e) {
                return true;
            }
            sleep(Duration::from_millis(2));
        }
        false
    }

    fn wait_log(e: &mut Ext, log: &Log, pred: impl Fn(&[String]) -> bool) -> bool {
        wait_until(e, Duration::from_secs(3), |_| pred(&log.lock().unwrap()))
    }

    fn picture(v: u8) -> Vec<u8> {
        vec![v; PICTURE_BYTES]
    }

    #[test]
    fn it_starts_on_the_built_in_screen_and_says_nothing() {
        let (e, log, _) = ext(false, Options::default());
        assert_eq!((e.phase(), e.notice()), (Phase::Off, None));
        assert!(log.lock().unwrap().is_empty());
    }

    #[test]
    fn the_first_time_the_bands_are_shown_and_yes_turns_it_on_for_good() {
        let (mut e, log, now) = ext(false, Options::default());
        e.start(now);
        assert_eq!(e.phase(), Phase::Starting);
        assert!(wait_until(&mut e, Duration::from_secs(3), |e| e.phase() == Phase::Confirming));
        assert_eq!(*log.lock().unwrap(), ["connect", "probe"]);
        e.answer(true, Instant::now());
        assert_eq!(e.phase(), Phase::On);
        assert!(e.confirmed());
    }

    #[test]
    fn no_goes_back_and_frees_the_panel() {
        let (mut e, log, now) = ext(false, Options::default());
        e.start(now);
        assert!(wait_until(&mut e, Duration::from_secs(3), |e| e.phase() == Phase::Confirming));
        e.answer(false, Instant::now());
        assert_eq!((e.phase(), e.notice()), (Phase::Off, Some(Notice::Back)));
        assert!(wait_log(&mut e, &log, |l| l.last().is_some_and(|s| s == "close")));
        assert!(!e.confirmed());
    }

    #[test]
    fn no_answer_in_ten_seconds_is_a_no() {
        let (mut e, _, now) = ext(false, Options::default());
        e.start(now);
        assert!(wait_until(&mut e, Duration::from_secs(3), |e| e.phase() == Phase::Confirming));
        assert!(e.deadline(Instant::now()).is_some());
        e.tick(Instant::now() + CONFIRM_TIMEOUT + Duration::from_millis(5));
        assert_eq!(e.phase(), Phase::Off);
        assert_eq!(e.confirm_left(Instant::now()), None);
    }

    #[test]
    fn an_answer_outside_the_question_does_nothing() {
        let (mut e, _, now) = ext(false, Options::default());
        e.answer(true, now);
        assert_eq!((e.phase(), e.confirmed()), (Phase::Off, false));
    }

    #[test]
    fn once_confirmed_the_bands_are_skipped() {
        let (mut e, log, now) = ext(true, Options::default());
        e.start(now);
        assert!(wait_until(&mut e, Duration::from_secs(3), |e| e.phase() == Phase::On));
        assert_eq!(*log.lock().unwrap(), ["connect"]);
    }

    #[test]
    fn a_picture_in_flight_keeps_only_the_latest_waiting() {
        let (mut e, log, now) = ext(true, Options::default());
        e.start(now);
        assert!(wait_until(&mut e, Duration::from_secs(3), |e| e.phase() == Phase::On));
        // three pictures at once: one goes, the middle one is dropped, the last one follows
        e.present(&picture(1), Instant::now());
        e.present(&picture(2), Instant::now());
        e.present(&picture(3), Instant::now());
        assert!(wait_log(&mut e, &log, |l| l.iter().filter(|s| s.starts_with("frame")).count() == 2));
        let frames: Vec<_> = log.lock().unwrap().iter().filter(|s| s.starts_with("frame")).cloned().collect();
        assert_eq!(frames, ["frame 1", "frame 3"]);
        assert_eq!(e.dropped, 1);
    }

    #[test]
    fn a_picture_is_ignored_off_the_external_screen() {
        let (mut e, log, now) = ext(true, Options::default());
        e.present(&picture(9), now);
        sleep(Duration::from_millis(30));
        assert!(log.lock().unwrap().is_empty());
    }

    #[test]
    fn a_refused_panel_leaves_the_built_in_screen_with_a_message() {
        let (mut e, _, now) = ext(true, Options { refuse: Some(ExtError::Other("no spi".into())), ..Options::default() });
        e.start(now);
        assert!(wait_until(&mut e, Duration::from_secs(3), |e| e.phase() == Phase::Off));
        assert_eq!(e.notice(), Some(Notice::Unavailable));
    }

    #[test]
    fn a_busy_panel_says_so() {
        let (mut e, _, now) = ext(true, Options { refuse: Some(ExtError::Busy("sek".into())), ..Options::default() });
        e.start(now);
        assert!(wait_until(&mut e, Duration::from_secs(3), |e| e.phase() == Phase::Off));
        assert_eq!(e.notice(), Some(Notice::Busy));
    }

    #[test]
    fn a_failing_write_drops_back_to_the_built_in_screen() {
        let (mut e, log, now) = ext(true, Options { fail_frames: true, ..Options::default() });
        e.start(now);
        assert!(wait_until(&mut e, Duration::from_secs(3), |e| e.phase() == Phase::On));
        e.present(&picture(1), Instant::now());
        assert!(wait_until(&mut e, Duration::from_secs(3), |e| e.phase() == Phase::Off));
        assert_eq!(e.notice(), Some(Notice::Lost));
        assert!(wait_log(&mut e, &log, |l| l.iter().any(|s| s == "close")));
    }

    #[test]
    fn a_failing_probe_closes_the_link_and_says_unavailable() {
        let (mut e, log, now) = ext(false, Options { fail_probe: Some(ExtError::Other("x".into())), ..Options::default() });
        e.start(now);
        assert!(wait_until(&mut e, Duration::from_secs(3), |e| e.phase() == Phase::Off));
        assert!(wait_log(&mut e, &log, |l| l.iter().any(|s| s == "close")));
    }

    #[test]
    fn a_worker_that_does_not_finish_is_given_up_on_and_one_that_does_is_joined() {
        let done = thread::spawn(|| {});
        assert!(join_bounded(done, Duration::from_secs(1)));
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let stuck = thread::spawn(move || {
            let _ = stop_rx.recv();
        });
        let t = Instant::now();
        assert!(!join_bounded(stuck, Duration::from_millis(60)), "a stuck worker is reported, not waited for");
        assert!(t.elapsed() < Duration::from_millis(500));
        drop(stop_tx);
    }

    #[test]
    fn leaving_frees_the_panel_within_the_bound() {
        let (mut e, log, now) = ext(true, Options::default());
        e.start(now);
        assert!(wait_until(&mut e, Duration::from_secs(3), |e| e.phase() == Phase::On));
        let t = Instant::now();
        e.shutdown();
        assert!(t.elapsed() < SHUTDOWN_WAIT);
        assert_eq!(log.lock().unwrap().last().map(String::as_str), Some("close"));
    }

    #[test]
    fn a_stale_answer_of_an_earlier_start_is_ignored() {
        let (mut e, _, now) = ext(true, Options::default());
        e.start(now);
        e.stop(None, now); // before the worker answers
        sleep(Duration::from_millis(50));
        e.tick(Instant::now());
        assert_eq!(e.phase(), Phase::Off, "the late `On` of the first start must not turn it on");
    }

    #[test]
    fn the_test_bands_have_six_colours_over_the_whole_panel() {
        let b = test_bands();
        assert_eq!(b.len(), PICTURE_BYTES);
        let mut colours: Vec<[u8; 2]> = b.chunks(2).map(|c| [c[0], c[1]]).collect();
        colours.dedup();
        assert_eq!(colours.len(), 6);
    }

    #[test]
    fn only_changed_rows_are_found() {
        let a = vec![0u8; PICTURE_BYTES];
        let mut b = a.clone();
        b[W * 2 * 10] = 1;
        b[W * 2 * 11 + 5] = 1;
        b[W * 2 * 200] = 1;
        assert_eq!(changed_runs(&a, &b), [(10, 11), (200, 200)]);
    }
}
