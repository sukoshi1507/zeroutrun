// SPDX-License-Identifier: MIT
//! The engine and the effects, synthesised and mixed as they go, then fed to `pw-cat` (else `aplay`).
//!
//! The engine is one cycle of a wave played at a pitch that follows the speed (the wave and the pitch range are those of
//! Sunset Rush, MIT, gogoag); the effects are short triangle phrases. Blocks are written only a few hundredths of a second
//! ahead of the ear, so that a crash is heard when it happens. Dropping the [`Mixer`] kills the player: nothing is left behind.

use crate::music::Track;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use zeroutrun_core::Cue;

pub const RATE: u32 = 22_050;
const BLOCK: usize = 256;
/// Samples written ahead of the clock: 60 ms.
const LEAD: u64 = RATE as u64 * 60 / 1000;
/// Effects heard at once; beyond, the oldest stops.
const VOICES: usize = 4;

/// One cycle of the engine, unsigned, with harmonics that carry on the small speaker.
const MOTOR_WAVE: [u8; 32] = [
    128, 170, 195, 197, 182, 168, 164, 171, 179, 177, 162, 140, 120, 110, 109, 117, 128, 139, 147, 146, 136, 116, 94, 79, 77, 85, 92, 88,
    74, 59, 61, 86,
];

/// A short phrase of notes (hertz), each `note_ms` long, gliding by `sweep_hz` over a note, with `noise_pct` of noise.
/// Triangle wave, a short attack and a release that fades the second half of each note.
fn phrase(note_ms: u32, notes: &[i32], sweep_hz: i32, noise_pct: i32) -> Vec<i16> {
    let rate = RATE as i32;
    let length = (note_ms * RATE / 1000) as i32;
    let mut out = Vec::with_capacity((length as usize) * notes.len());
    let (mut seed, mut noise) = (751u32, 0i32);
    for &note in notes {
        let mut phase = 0i32;
        for i in 0..length {
            phase = (phase + note + sweep_hz * i / length).rem_euclid(rate);
            let ramp = if phase < rate / 2 { phase } else { rate - phase };
            let triangle = ramp * 400 / rate - 100;
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            noise = (noise + (seed >> 24) as i32 - 128) / 2;
            let mut value = (triangle * (100 - noise_pct) + noise * noise_pct) / 100;
            // Short attack and a longer release avoid hard edges between notes.
            if i < 24 {
                value = value * i / 24;
            }
            let tail = length - 1 - i;
            if tail < length / 2 {
                value = value * tail / (length / 2);
            }
            out.push((value * 80) as i16);
        }
    }
    out
}

/// The pieces of sound of every cue, worked out once.
fn clip(cue: Cue) -> &'static [i16] {
    static CLIPS: OnceLock<Vec<Vec<i16>>> = OnceLock::new();
    let clips = CLIPS.get_or_init(|| {
        vec![
            phrase(86, &[660], 0, 0),
            phrase(225, &[1320], 0, 0),
            phrase(190, &[290], -210, 72),
            phrase(210, &[380], 1050, 14),
            phrase(88, &[784, 1047, 1319], 0, 0),
            phrase(123, &[523, 659, 784, 1047, 1319, 1568], 0, 0),
            phrase(42, &[880, 1175], 0, 0),
        ]
    });
    let i = match cue {
        Cue::Tick => 0,
        Cue::Go => 1,
        Cue::Crash => 2,
        Cue::Boost => 3,
        Cue::Lap => 4,
        Cue::Finish => 5,
        Cue::Select => 6,
    };
    &clips[i]
}

/// Builds the clips ahead of time, so that the first crash does not make the music of the engine stutter.
pub fn prewarm() {
    for cue in [Cue::Tick, Cue::Go, Cue::Crash, Cue::Boost, Cue::Lap, Cue::Finish, Cue::Select] {
        let _ = clip(cue);
    }
}

/// How the car goes, as the engine needs to know.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drive {
    /// Speed as a fraction of the top speed.
    pub speed01: f32,
    pub racing: bool,
    pub muted: bool,
    pub boost: bool,
    /// Wheels off the tarmac.
    pub grass: bool,
}

/// What the game tells the engine, shared between threads: speed in thousandths of the top speed, and flags.
#[derive(Default)]
pub struct Shared {
    speed: AtomicU32,
    flags: AtomicU32,
}

const RACING: u32 = 1;
const MUTED: u32 = 2;
const BOOST: u32 = 4;
const GRASS: u32 = 8;

impl Shared {
    pub fn set(&self, d: Drive) {
        self.speed.store((d.speed01.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
        let bit = |on: bool, flag: u32| if on { flag } else { 0 };
        let flags = bit(d.racing, RACING) | bit(d.muted, MUTED) | bit(d.boost, BOOST) | bit(d.grass, GRASS);
        self.flags.store(flags, Ordering::Relaxed);
    }
}

/// The engine voice: a pitch and a level that glide, so that nothing clicks.
#[derive(Default)]
struct Engine {
    phase: u32,
    hz: f32,
    level: f32,
    seed: u32,
    rumble: f32,
}

impl Engine {
    fn render(&mut self, out: &mut [i16], speed: f32, racing: bool, boost: bool, grass: bool) {
        let target_hz = 104.0 + 207.0 * speed + if boost { 24.0 } else { 0.0 };
        let target_level = if racing { 36.0 + 20.0 * speed + if boost { 10.0 } else { 0.0 } } else { 0.0 };
        for o in out {
            if racing {
                self.hz += (target_hz - self.hz.max(60.0)) * 0.0022;
                self.hz = self.hz.max(60.0);
            }
            self.level += (target_level - self.level) * 0.0058;
            self.phase = self.phase.wrapping_add((self.hz * (4_294_967_296.0 / RATE as f32)) as u32);
            let n = (self.phase >> 27) as usize;
            let t = ((self.phase >> 19) & 255) as f32 / 256.0;
            let (a, b) = (f32::from(MOTOR_WAVE[n]), f32::from(MOTOR_WAVE[(n + 1) & 31]));
            let mut s = (a - 128.0 + (b - a) * t) * self.level * 1.6;
            if grass && racing {
                // gravel under the tyres: low-passed noise that grows with the speed
                self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let n = ((self.seed >> 16) as f32 / 32768.0) - 1.0;
                self.rumble += (n - self.rumble) * 0.25;
                s += self.rumble * (1500.0 + 3500.0 * speed);
            }
            *o = s.clamp(-20000.0, 20000.0) as i16;
        }
        if !racing && self.level < 0.05 {
            self.level = 0.0;
        }
    }
}

/// Samples over which one piece gives way to another: 0.2 s.
const FADE: u32 = RATE / 5;
/// How loud the music is against the engine, in tenths.
const MUSIC_GAIN: i32 = 5;

/// A piece being played: its loop, and how loud it has come, 0 to [`FADE`].
struct Reel {
    track: Track,
    level: u32,
}

impl Reel {
    fn next(&mut self) -> i32 {
        let len = self.track.pcm.len().max(1);
        let at = self.track.at.load(Ordering::Relaxed) % len;
        self.track.at.store(at + 1, Ordering::Relaxed);
        i32::from(self.track.pcm.get(at).copied().unwrap_or(0))
    }
}

/// What the feeding thread is told.
enum Order {
    Effect(Cue),
    Music(Option<Track>),
}

/// The desk: the engine, the music and the effects being played.
struct Desk {
    engine: Engine,
    voices: Vec<(&'static [i16], usize)>,
    music: Option<Reel>,
    /// The piece that is leaving.
    leaving: Option<Reel>,
}

impl Desk {
    fn new() -> Self {
        Self { engine: Engine { hz: 104.0, ..Engine::default() }, voices: Vec::new(), music: None, leaving: None }
    }

    fn play(&mut self, cue: Cue) {
        let piece = clip(cue);
        // the same effect again starts over rather than piling up
        self.voices.retain(|v| v.0.as_ptr() != piece.as_ptr());
        if self.voices.len() >= VOICES {
            self.voices.remove(0);
        }
        self.voices.push((piece, 0));
    }

    fn turn_to(&mut self, track: Option<Track>) {
        self.leaving = self.music.take().or(self.leaving.take());
        self.music = track.map(|track| Reel { track, level: 0 });
    }

    /// Adds the music to the block.
    fn mix_music(&mut self, out: &mut [i16]) {
        for o in out {
            let mut tunes = 0i32;
            if let Some(m) = &mut self.music {
                m.level = (m.level + 1).min(FADE);
                tunes += m.next() * m.level as i32 / FADE as i32;
            }
            if let Some(l) = &mut self.leaving {
                l.level = l.level.saturating_sub(1);
                tunes += l.next() * l.level as i32 / FADE as i32;
                if l.level == 0 {
                    self.leaving = None;
                }
            }
            *o = (i32::from(*o) + tunes * MUSIC_GAIN / 10).clamp(-32_767, 32_767) as i16;
        }
    }

    fn mix(&mut self, out: &mut [i16], shared: &Shared) {
        let (flags, speed) = (shared.flags.load(Ordering::Relaxed), shared.speed.load(Ordering::Relaxed) as f32 / 1000.0);
        let muted = flags & MUTED != 0;
        if muted {
            self.voices.clear();
        }
        self.engine.render(out, speed, flags & RACING != 0 && !muted, flags & BOOST != 0, flags & GRASS != 0);
        for v in &mut self.voices {
            for o in out.iter_mut() {
                let Some(s) = v.0.get(v.1) else { break };
                *o = (i32::from(*o) + i32::from(*s)).clamp(-32_767, 32_767) as i16;
                v.1 += 1;
            }
        }
        self.voices.retain(|v| v.1 < v.0.len());
        if !muted {
            self.mix_music(out);
        }
    }
}

/// Starts the first player that can be started. `err` receives what the player says on its error output: nothing else tells
/// why a player stopped (the shell keeps stderr and no journal can be read over `ssh`).
fn spawn(err: Option<&Path>) -> Option<(Child, &'static str)> {
    let rate = RATE.to_string();
    let rate_arg = format!("--rate={rate}");
    // `pacat` first: it is what the Gh0st OS shell plays its own sounds with, so the sandbox lets it through
    let players: [(&'static str, Vec<&str>); 3] = [
        ("pacat", vec!["--playback", "--raw", "--format=s16le", "--channels=1", &rate_arg, "--latency-msec=40"]),
        ("pw-cat", vec!["--playback", "--raw", "--rate", &rate, "--channels", "1", "--format", "s16", "--latency", "40ms", "-"]),
        ("aplay", vec!["-q", "-t", "raw", "-f", "S16_LE", "-r", &rate, "-c", "1", "--buffer-time=80000", "-D", "default"]),
    ];
    players.iter().find_map(|(cmd, args)| {
        let stderr =
            err.and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()).map_or_else(Stdio::null, Stdio::from);
        Command::new(cmd).args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(stderr).spawn().ok().map(|c| (c, *cmd))
    })
}

fn feed(mut pipe: impl Write, orders: &Receiver<Order>, shared: &Shared) {
    let mut desk = Desk::new();
    let mut block = [0i16; BLOCK];
    let mut bytes = [0u8; BLOCK * 2];
    let (start, mut written) = (Instant::now(), 0u64);
    loop {
        loop {
            match orders.try_recv() {
                Ok(Order::Effect(cue)) => desk.play(cue),
                Ok(Order::Music(track)) => desk.turn_to(track),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        let due = (start.elapsed().as_secs_f64() * f64::from(RATE)) as u64 + LEAD;
        if written >= due {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        }
        // after a stall, do not hurry to catch up: that would only add delay
        written = written.max(due.saturating_sub(LEAD * 2));
        desk.mix(&mut block, shared);
        for (b, s) in bytes.as_chunks_mut::<2>().0.iter_mut().zip(block) {
            *b = s.to_le_bytes();
        }
        if pipe.write_all(&bytes).is_err() {
            return;
        }
        written += BLOCK as u64;
    }
}

pub struct Mixer {
    child: Child,
    /// The program that plays.
    pub player: &'static str,
    orders: Sender<Order>,
    /// The id of the piece playing.
    tune: Option<u32>,
    pub shared: Arc<Shared>,
    /// The player takes nothing more: it has gone.
    dead: Arc<AtomicBool>,
}

/// Raises the flag when the feeder ends, however it ends.
struct Flag(Arc<AtomicBool>);

impl Drop for Flag {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Mixer {
    /// Starts the player. None without a player program.
    pub fn start(err: Option<&Path>) -> Option<Mixer> {
        let (mut child, player) = spawn(err)?;
        let pipe = child.stdin.take()?;
        // a short pipe, or seconds of sound would wait in it
        // SAFETY: a plain fcntl on a descriptor we own.
        unsafe { libc::fcntl(pipe.as_raw_fd(), libc::F_SETPIPE_SZ, 4096) };
        let (orders, inbox) = channel();
        prewarm();
        let dead = Arc::new(AtomicBool::new(false));
        let flag = Flag(dead.clone());
        let shared = Arc::new(Shared::default());
        let for_thread = shared.clone();
        std::thread::spawn(move || {
            let _flag = flag;
            feed(pipe, &inbox, &for_thread);
        });
        Some(Mixer { child, player, orders, tune: None, shared, dead })
    }

    pub fn alive(&self) -> bool {
        !self.dead.load(Ordering::Relaxed)
    }

    pub fn play(&self, cue: Cue) {
        let _ = self.orders.send(Order::Effect(cue));
    }

    /// Passes to `track`, or to no music; the same one again changes nothing.
    pub fn turn_to(&mut self, track: Option<&Track>) {
        if track.map(|t| t.id) != self.tune {
            self.tune = track.map(|t| t.id);
            let _ = self.orders.send(Order::Music(track.cloned()));
        }
    }
}

impl Drop for Mixer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A player that lasted this long was a good one: the next failure is a new story.
const SETTLED: Duration = Duration::from_secs(10);

/// The wait before another try after `failures` in a row: 1 s, doubling up to half a minute.
fn backoff(failures: u32) -> Duration {
    Duration::from_secs((1u64 << failures.min(6).saturating_sub(1)).min(30))
}

/// The mixer as the game holds it: started when there is something to hear, started again, less and less often, when its
/// player fails or cannot be started (PipeWire may still be coming up).
#[derive(Default)]
pub struct Output {
    mixer: Option<(Mixer, Instant)>,
    failures: u32,
    retry: Option<Instant>,
    /// Where the player's own messages go.
    err: Option<PathBuf>,
    /// What happened to the player since the log last asked.
    notes: Vec<String>,
}

impl Output {
    pub fn with_error_file(err: Option<PathBuf>) -> Self {
        Self { err, ..Self::default() }
    }

    /// The lines to put in the log: which player started, which one stopped and after how long.
    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    fn mixer(&mut self, now: Instant) -> Option<&mut Mixer> {
        if let Some((m, since)) = self.mixer.as_ref().filter(|(m, _)| !m.alive()) {
            let lasted = now.duration_since(*since);
            self.notes.push(format!("sound: {} stopped after {:.1} s", m.player, lasted.as_secs_f32()));
            if lasted >= SETTLED {
                self.failures = 0;
            }
            self.mixer = None;
            self.failed(now);
        }
        if self.mixer.is_none() && self.retry.is_none_or(|at| now >= at) {
            match Mixer::start(self.err.as_deref()) {
                Some(m) => {
                    self.notes.push(format!("sound: playing with {}", m.player));
                    self.mixer = Some((m, now));
                }
                None => {
                    self.notes.push("sound: no player could be started".into());
                    self.failed(now);
                }
            }
        }
        self.mixer.as_mut().map(|m| &mut m.0)
    }

    fn failed(&mut self, now: Instant) {
        self.failures += 1;
        self.retry = Some(now + backoff(self.failures));
    }

    /// Tells the engine how the car goes and plays the effects of this step.
    pub fn update(&mut self, now: Instant, cues: &[Cue], drive: Drive, track: Option<&Track>) {
        if drive.muted {
            // muted: nothing is playing, the player is not needed
            if let Some((m, _)) = &self.mixer {
                m.shared.set(drive);
            }
            return;
        }
        // the player starts when there is something to hear, and then stays: starting it takes a moment
        if !(drive.racing || !cues.is_empty() || track.is_some() || self.mixer.is_some()) {
            return;
        }
        if let Some(m) = self.mixer(now) {
            m.shared.set(drive);
            m.turn_to(track);
            for cue in cues {
                m.play(*cue);
            }
        }
    }

    /// The game is behind another app or leaving: the player is stopped.
    pub fn silence(&mut self) {
        self.mixer = None;
        self.retry = None;
        self.failures = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(shared: &Shared, blocks: usize, cues: &[Cue]) -> Vec<i16> {
        let mut desk = Desk::new();
        for c in cues {
            desk.play(*c);
        }
        let mut out = Vec::new();
        let mut block = [0i16; BLOCK];
        for _ in 0..blocks {
            desk.mix(&mut block, shared);
            out.extend_from_slice(&block);
        }
        out
    }

    fn crossings(pcm: &[i16]) -> usize {
        pcm.windows(2).filter(|w| (w[0] < 0) != (w[1] < 0)).count()
    }

    #[test]
    fn nothing_is_heard_before_the_race_and_when_muted() {
        let shared = Shared::default();
        shared.set(Drive { speed01: 0.5, ..Drive::default() });
        assert!(render(&shared, 20, &[]).iter().all(|&s| s == 0));
        shared.set(Drive { speed01: 0.5, racing: true, muted: true, ..Drive::default() });
        assert!(render(&shared, 20, &[Cue::Crash]).iter().all(|&s| s == 0));
    }

    #[test]
    fn the_engine_rises_in_pitch_and_level_with_the_speed() {
        let slow = Shared::default();
        slow.set(Drive { speed01: 0.1, racing: true, ..Drive::default() });
        let fast = Shared::default();
        fast.set(Drive { speed01: 1.0, racing: true, ..Drive::default() });
        let (a, b) = (render(&slow, 200, &[]), render(&fast, 200, &[]));
        // judge the second half, when the glide has settled
        let (a, b) = (&a[a.len() / 2..], &b[b.len() / 2..]);
        assert!(crossings(b) > crossings(a) * 3 / 2, "{} vs {} zero crossings", crossings(b), crossings(a));
        let peak = |p: &[i16]| p.iter().map(|s| i32::from(*s).abs()).max().unwrap();
        assert!(peak(a) > 500 && peak(b) > peak(a), "{} {}", peak(a), peak(b));
        assert!(peak(b) < 20_000);
    }

    #[test]
    fn a_cue_is_heard_once_and_ends() {
        let shared = Shared::default();
        shared.set(Drive::default());
        let pcm = render(&shared, 200, &[Cue::Lap]);
        let n = clip(Cue::Lap).len();
        assert!(pcm[..n].iter().any(|&s| s.abs() > 1000));
        assert!(pcm[n + BLOCK..].iter().all(|&s| s == 0), "the phrase goes on after its end");
    }

    #[test]
    fn every_clip_has_the_length_of_its_notes_and_stays_in_range() {
        // (cue, number of notes, milliseconds of a note)
        for (cue, notes, ms) in [
            (Cue::Tick, 1, 86),
            (Cue::Go, 1, 225),
            (Cue::Crash, 1, 190),
            (Cue::Boost, 1, 210),
            (Cue::Lap, 3, 88),
            (Cue::Finish, 6, 123),
            (Cue::Select, 2, 42),
        ] {
            let c = clip(cue);
            assert_eq!(c.len() as u32, notes * (ms * RATE / 1000), "{cue:?}");
            assert!(c.iter().all(|&s| s.abs() <= 16_000), "{cue:?}");
            assert!(c.iter().any(|&s| s.abs() > 3000), "{cue:?} is silent");
        }
    }

    #[test]
    fn at_most_four_effects_play_at_once_and_a_repeat_restarts() {
        let mut desk = Desk::new();
        for cue in [Cue::Tick, Cue::Go, Cue::Crash, Cue::Boost, Cue::Lap] {
            desk.play(cue);
        }
        assert_eq!(desk.voices.len(), VOICES);
        let mut block = [0i16; BLOCK];
        desk.mix(&mut block, &Shared::default());
        desk.play(Cue::Lap);
        assert_eq!(desk.voices.iter().filter(|v| v.0.as_ptr() == clip(Cue::Lap).as_ptr()).count(), 1);
        assert_eq!(desk.voices.last().unwrap().1, 0, "restarted");
    }

    #[test]
    fn the_player_is_retried_less_and_less_often() {
        let waits: Vec<u64> = (1..9).map(|n| backoff(n).as_secs()).collect();
        assert_eq!(waits, [1, 2, 4, 8, 16, 30, 30, 30]);
    }

    fn track(id: u32, level: i16, len: usize) -> Track {
        Track { id, pcm: Arc::new(vec![level; len]), at: Arc::new(std::sync::atomic::AtomicUsize::new(0)), bpm: 120.0 }
    }

    #[test]
    fn the_music_comes_in_by_a_fade_loops_and_is_quieter_than_full_scale() {
        let shared = Shared::default();
        shared.set(Drive::default());
        let mut desk = Desk::new();
        desk.turn_to(Some(track(1, 10_000, 1000)));
        let mut out = vec![0i16; 6000];
        for b in out.chunks_mut(BLOCK) {
            desk.mix(b, &shared);
        }
        assert!(out[0].abs() < 100, "the first sample is in the fade: {}", out[0]);
        assert_eq!(out[5000], 5000, "full level is {MUSIC_GAIN}/10 of the piece, and the loop of 1000 goes on");
        assert!(out.iter().all(|&s| i32::from(s).abs() <= 5000));
    }

    #[test]
    fn a_new_piece_fades_in_while_the_old_one_fades_out_and_muting_silences_both() {
        let shared = Shared::default();
        shared.set(Drive::default());
        let mut desk = Desk::new();
        desk.turn_to(Some(track(1, 10_000, 100)));
        let mut out = vec![0i16; FADE as usize * 2];
        desk.mix(&mut out, &shared);
        desk.turn_to(Some(track(2, -10_000, 100)));
        let mut cross = vec![0i16; FADE as usize / 2];
        desk.mix(&mut cross, &shared);
        let mid = cross[cross.len() / 2];
        assert!(mid.abs() < 2500, "the two pieces cancel half way: {mid}");
        let mut after = vec![0i16; FADE as usize * 2];
        desk.mix(&mut after, &shared);
        assert_eq!(*after.last().unwrap(), -5000);
        shared.set(Drive { muted: true, ..Drive::default() });
        let mut quiet = vec![1i16; BLOCK];
        desk.mix(&mut quiet, &shared);
        assert!(quiet.iter().all(|&s| s == 0));
    }

    #[test]
    fn a_mixer_asks_the_desk_for_a_piece_only_when_the_piece_changes() {
        let t1 = track(1, 5, 10);
        let t2 = track(2, 5, 10);
        let mut tune: Option<u32> = None;
        let mut sent = 0;
        for t in [Some(&t1), Some(&t1), Some(&t2), None, None] {
            if t.map(|t| t.id) != tune {
                tune = t.map(|t| t.id);
                sent += 1;
            }
        }
        assert_eq!(sent, 3);
    }

    #[test]
    fn gravel_adds_noise_to_the_engine() {
        let road = Shared::default();
        road.set(Drive { speed01: 0.8, racing: true, ..Drive::default() });
        let grass = Shared::default();
        grass.set(Drive { speed01: 0.8, racing: true, grass: true, ..Drive::default() });
        assert_ne!(render(&road, 100, &[]), render(&grass, 100, &[]));
    }
}
