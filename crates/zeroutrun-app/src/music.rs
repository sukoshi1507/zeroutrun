// SPDX-License-Identifier: MIT
//! The music, written on the device by the engine of ZeroAIComposer (MIT): its network writes a melody over chords, its band
//! and its synthesiser play it. A thread aside, of low priority, composes the pieces while the game goes on; the title has its
//! own piece, each race a new one in a style that drives, composed during the race before so that it is ready at the lights.
//! Until a piece is ready the engine of the car is all that is heard.

use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use zeroaicomposer_core::music::{Form, Timbre, ALL_STYLE_NAMES};
use zeroaicomposer_core::settings::Settings;
use zeroaicomposer_core::{song, sound, synth};
use zeroutrun_core::Mode;

/// The styles of the engine that suit a road race, by their index in `ALL_STYLE_NAMES`: Chiptune, Game, Phonk, Synthwave,
/// Techno, Funk, Rock.
pub const RACE_STYLES: [usize; 7] = [0, 4, 5, 8, 9, 12, 14];
/// What the title plays: Synthwave, always the same piece.
pub const TITLE_STYLE: usize = 8;
const TITLE_SEED: u64 = 0x0005_eed0;

/// A loop of sound and where it has got to: the mixer moves `at`, so that a piece taken up again goes on.
#[derive(Clone, Debug)]
pub struct Track {
    pub id: u32,
    pub pcm: Arc<Vec<i16>>,
    pub at: Arc<AtomicUsize>,
    /// Tempo of the piece, in beats a minute: the help demo cuts its scenes on the bars of the title piece.
    pub bpm: f32,
}

/// Lays the echo that rings after a piece over its beginning, so that it loops without a hole.
fn looped(mut pcm: Vec<i16>, tail: usize) -> Vec<i16> {
    let body = pcm.len().saturating_sub(tail);
    if body > tail {
        for i in 0..tail {
            pcm[i] = pcm[i].saturating_add(pcm[body + i]);
        }
        pcm.truncate(body);
    }
    pcm
}

/// A whole piece of the engine in `style`: the sound of one loop and its tempo. The same seed, the same piece.
pub fn compose(style: usize, seed: u64) -> (Vec<i16>, f32) {
    let settings =
        Settings { style: (style % ALL_STYLE_NAMES.len()) as u8, form: Form::Long, band: true, sound: Timbre::Fm, ..Settings::default() };
    let piece = song::compose(&settings, seed);
    (looped(synth::render(&piece, 3), sound::TAIL), f32::from(piece.bpm))
}

/// The engine that writes a piece; [`compose`], or another in the tests.
pub type Engine = fn(usize, u64) -> (Vec<i16>, f32);

#[derive(Debug)]
enum Kind {
    Title,
    Race,
}

struct Order {
    kind: Kind,
    style: usize,
    seed: u64,
    id: u32,
}

struct Done {
    kind: Kind,
    track: Track,
    style: usize,
    took: Duration,
}

fn worker(orders: &Receiver<Order>, done: &Sender<Done>, engine: Engine) {
    // composing must not make the game stutter; the threads the engine starts inherit this
    // SAFETY: only lowers the priority of this thread.
    unsafe { libc::nice(10) };
    while let Ok(o) = orders.recv() {
        let started = Instant::now();
        // the engine is a big piece of code on a seed from the clock: if it fails, the game keeps what it has
        let Ok((pcm, bpm)) = std::panic::catch_unwind(|| engine(o.style, o.seed)) else { continue };
        if pcm.is_empty() {
            continue;
        }
        let track = Track { id: o.id, pcm: Arc::new(pcm), at: Arc::new(AtomicUsize::new(0)), bpm };
        if done.send(Done { kind: o.kind, track, style: o.style, took: started.elapsed() }).is_err() {
            return;
        }
    }
}

/// A seed from the clock and a counter: pieces differ from one race to the next.
fn next_seed(state: &mut u64) -> u64 {
    *state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
    *state >> 11
}

/// Decides what is played, and has the pieces written.
pub struct Jukebox {
    orders: Sender<Order>,
    done: Receiver<Done>,
    title: Option<Track>,
    /// The piece of the race to come, ready.
    next: Option<Track>,
    /// The piece of the race that is on.
    racing: Option<Track>,
    asked_next: bool,
    next_id: u32,
    rng: u64,
    was_racing: bool,
    /// Lines for the log: what was composed, in which style, in how long.
    notes: Vec<String>,
}

fn racing_mode(mode: Mode) -> bool {
    matches!(mode, Mode::Staging | Mode::Racing | Mode::Paused)
}

impl Jukebox {
    pub fn start(seed: u64) -> Self {
        Self::with_engine(seed, compose)
    }

    pub fn with_engine(seed: u64, engine: Engine) -> Self {
        let (orders, inbox) = channel();
        let (done_tx, done) = channel();
        std::thread::Builder::new().name("zeroutrun-music".into()).spawn(move || worker(&inbox, &done_tx, engine)).ok();
        let mut j = Self {
            orders,
            done,
            title: None,
            next: None,
            racing: None,
            asked_next: false,
            next_id: 2,
            rng: seed,
            was_racing: false,
            notes: Vec::new(),
        };
        let _ = j.orders.send(Order { kind: Kind::Title, style: TITLE_STYLE, seed: TITLE_SEED, id: 1 });
        j.ask_next();
        j
    }

    fn ask_next(&mut self) {
        let style = RACE_STYLES[(next_seed(&mut self.rng) % RACE_STYLES.len() as u64) as usize];
        let seed = next_seed(&mut self.rng);
        let id = self.next_id;
        self.next_id += 1;
        self.asked_next = self.orders.send(Order { kind: Kind::Race, style, seed, id }).is_ok();
    }

    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    /// The piece of the title, once written: the help demo is cut on its bars.
    pub fn title_track(&self) -> Option<&Track> {
        self.title.as_ref()
    }

    /// The piece to be heard in `mode`, if any is ready; the help always plays the piece of the title. Call every step.
    pub fn track_for(&mut self, mode: Mode, help: bool) -> Option<&Track> {
        if help {
            let _ = self.track(mode);
            return self.title.as_ref();
        }
        self.track(mode)
    }

    /// The piece to be heard in `mode`, if any is ready. Call every step.
    pub fn track(&mut self, mode: Mode) -> Option<&Track> {
        while let Ok(d) = self.done.try_recv() {
            self.notes.push(format!(
                "music: {} written in {:.1} s ({} s of sound)",
                ALL_STYLE_NAMES[d.style % 16],
                d.took.as_secs_f32(),
                d.track.pcm.len() / 22_050
            ));
            match d.kind {
                Kind::Title => self.title = Some(d.track),
                Kind::Race => {
                    self.next = Some(d.track);
                    self.asked_next = false;
                }
            }
        }
        let racing = racing_mode(mode);
        if racing && !self.was_racing {
            // the lights: the piece written meanwhile is the one of this race, and the next one is written now
            self.racing = self.next.take();
            if !self.asked_next {
                self.ask_next();
            }
        }
        self.was_racing = racing;
        if racing {
            self.racing.as_ref().or(self.title.as_ref())
        } else {
            self.title.as_ref()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A piece whose first sample says which style it is, so that a test can tell what was asked.
    fn fake(style: usize, seed: u64) -> (Vec<i16>, f32) {
        let mut v = vec![0i16; 100];
        v[0] = style as i16 + 1;
        v[1] = (seed % 1000) as i16;
        (v, 100.0 + style as f32)
    }

    fn wait_for(j: &mut Jukebox, mode: Mode, mut ok: impl FnMut(Option<&Track>) -> bool) -> bool {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(3) {
            if ok(j.track(mode)) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        false
    }

    #[test]
    fn the_title_plays_its_own_piece_and_the_race_waits_for_its_own() {
        let mut j = Jukebox::with_engine(1, fake);
        assert!(wait_for(&mut j, Mode::Title, |t| t.is_some_and(|t| t.pcm[0] == TITLE_STYLE as i16 + 1)));
        assert!(j.take_notes().iter().any(|n| n.contains("Synthwave")));
        // the lights: the piece of the race is a race style and is not the title
        assert!(wait_for(&mut j, Mode::Staging, |t| t.is_some_and(|t| t.id != 1)));
        let id = j.track(Mode::Racing).unwrap().id;
        let style = j.track(Mode::Racing).unwrap().pcm[0] as usize - 1;
        assert!(RACE_STYLES.contains(&style), "{style}");
        // the same piece goes on through the race, the pause and back
        assert_eq!(j.track(Mode::Paused).unwrap().id, id);
        assert_eq!(j.track(Mode::Racing).unwrap().id, id);
        // the results go back to the title piece
        assert_eq!(j.track(Mode::Results).unwrap().id, 1);
    }

    #[test]
    fn each_race_has_a_new_piece_written_during_the_one_before() {
        let mut j = Jukebox::with_engine(7, fake);
        assert!(wait_for(&mut j, Mode::Title, |t| t.is_some()));
        // let the first race piece be written
        std::thread::sleep(Duration::from_millis(50));
        let _ = j.track(Mode::Title);
        let mut ids = Vec::new();
        for _ in 0..3 {
            assert!(wait_for(&mut j, Mode::Staging, |t| t.is_some_and(|t| t.id != 1)));
            ids.push(j.track(Mode::Racing).unwrap().id);
            let _ = j.track(Mode::Results);
            std::thread::sleep(Duration::from_millis(50)); // the next piece is written while the results are shown
            let _ = j.track(Mode::Results);
        }
        ids.dedup();
        assert_eq!(ids.len(), 3, "{ids:?}");
    }

    #[test]
    fn the_help_plays_the_title_piece_whatever_the_mode_and_it_has_a_tempo() {
        let mut j = Jukebox::with_engine(1, fake);
        assert!(wait_for(&mut j, Mode::Title, |t| t.is_some()));
        assert!(wait_for(&mut j, Mode::Staging, |t| t.is_some_and(|t| t.id != 1)));
        assert_ne!(j.track_for(Mode::Paused, false).unwrap().id, 1);
        let help = j.track_for(Mode::Paused, true).unwrap();
        assert_eq!(help.id, 1);
        assert!((help.bpm - (100.0 + TITLE_STYLE as f32)).abs() < 1e-3);
        assert_eq!(j.title_track().unwrap().id, 1);
    }

    #[test]
    fn until_a_piece_is_ready_nothing_is_heard() {
        fn slow(style: usize, seed: u64) -> (Vec<i16>, f32) {
            std::thread::sleep(Duration::from_millis(300));
            fake(style, seed)
        }
        let mut j = Jukebox::with_engine(3, slow);
        assert!(j.track(Mode::Title).is_none());
        assert!(j.track(Mode::Staging).is_none());
    }

    #[test]
    fn an_engine_that_fails_leaves_the_game_without_music_and_alive() {
        fn broken(_: usize, _: u64) -> (Vec<i16>, f32) {
            panic!("the engine broke");
        }
        let mut j = Jukebox::with_engine(3, broken);
        std::thread::sleep(Duration::from_millis(100));
        assert!(j.track(Mode::Title).is_none());
    }

    #[test]
    fn the_seeds_differ_and_a_loop_closes_without_a_hole() {
        let mut s = 5u64;
        let seeds: Vec<u64> = (0..8).map(|_| next_seed(&mut s)).collect();
        let mut sorted = seeds.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 8);
        let pcm: Vec<i16> = (0..1000).map(|i| if i >= 800 { 100 } else { 0 }).collect();
        let l = looped(pcm, 200);
        assert_eq!(l.len(), 800);
        assert!(l[..200].iter().all(|&s| s == 100), "the tail rings over the start");
    }

    #[test]
    fn the_race_styles_exist_and_drive() {
        for s in RACE_STYLES {
            assert!(s < ALL_STYLE_NAMES.len());
        }
        let names: Vec<_> = RACE_STYLES.iter().map(|&s| ALL_STYLE_NAMES[s]).collect();
        assert_eq!(names, ["Chiptune", "Game", "Phonk", "Synthwave", "Techno", "Funk", "Rock"]);
        assert_eq!(ALL_STYLE_NAMES[TITLE_STYLE], "Synthwave");
    }

    #[test]
    #[ignore = "writes a real piece: slow in a debug build"]
    fn the_real_engine_writes_a_piece_of_sound() {
        let (pcm, bpm) = compose(TITLE_STYLE, TITLE_SEED);
        assert!(pcm.len() > 22_050 * 10, "{} samples", pcm.len());
        assert!(pcm.iter().any(|&s| s.abs() > 1000));
        assert!((60.0..=200.0).contains(&bpm), "{bpm}");
        assert_eq!(compose(TITLE_STYLE, TITLE_SEED), (pcm, bpm), "the same seed, the same piece and tempo");
    }
}
