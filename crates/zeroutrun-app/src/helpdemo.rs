// SPDX-License-Identifier: MIT
//! The state of the help demo: whether it is open, where it is, and the music it is cut on.
//!
//! The demo is cut in scenes of whole bars of the piece of the title, and its clock is the wall clock: the piece is slaved to it
//! when the help opens and when a scene is skipped (the position of the piece is set to the time of the demo), so that the two
//! stay together without either one waiting for the other.

use crate::music::Track;
use std::sync::atomic::Ordering;
use zerostack_cardputer3d::demo::Timeline;
use zeroutrun_core::Mode;
use zeroutrun_ui::help::SCENE_BARS;
use zeroutrun_ui::HelpAt;

/// What the player hears is later than what is written to the sound card: the demo runs this much ahead of its clock.
pub const SOUND_LAG: f32 = 0.12;
/// The tempo used until the piece of the title is written.
pub const DEFAULT_BPM: f32 = 120.0;
const RATE: f32 = crate::audio::RATE as f32;

#[derive(Default)]
pub struct HelpDemo {
    /// Seconds since the start of the music while the help is open.
    t: Option<f32>,
}

/// In which modes of the game the help may be opened: not while the car is moving or the lights are on.
pub fn may_open(mode: Mode) -> bool {
    matches!(mode, Mode::Title | Mode::Garage | Mode::Paused | Mode::Results)
}

impl HelpDemo {
    pub fn is_open(&self) -> bool {
        self.t.is_some()
    }

    fn timeline(bpm: f32) -> Timeline {
        Timeline { bpm, scene_bars: &SCENE_BARS }
    }

    /// Sets the position of the piece to the time of the demo (inside one pass of the demo, so that bars stay on bars).
    fn slave(track: Option<&Track>, t: f32) {
        if let Some(track) = track {
            let len = Self::timeline(track.bpm).length();
            track.at.store((t.rem_euclid(len) * RATE) as usize, Ordering::Relaxed);
        }
    }

    pub fn open(&mut self, title: Option<&Track>) {
        self.t = Some(0.0);
        Self::slave(title, 0.0);
    }

    pub fn close(&mut self) {
        self.t = None;
    }

    pub fn tick(&mut self, dt: f32) {
        if let Some(t) = &mut self.t {
            *t += dt;
        }
    }

    /// Goes to the next (`dir` > 0) or the previous scene, and takes the piece along.
    pub fn jump(&mut self, dir: i32, title: Option<&Track>) {
        let Some(t) = self.t else { return };
        let bpm = title.map_or(DEFAULT_BPM, |t| t.bpm);
        let to = Self::timeline(bpm).jump(t, dir);
        self.t = Some(to);
        Self::slave(title, to);
    }

    /// What the picture needs.
    pub fn at(&self, title: Option<&Track>) -> Option<HelpAt> {
        self.t.map(|t| HelpAt { t: t + SOUND_LAG, bpm: title.map_or(DEFAULT_BPM, |t| t.bpm) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;

    fn track(bpm: f32) -> Track {
        Track { id: 1, pcm: Arc::new(vec![0; 10]), at: Arc::new(AtomicUsize::new(12_345)), bpm }
    }

    #[test]
    fn it_opens_at_the_start_of_the_music_and_runs_with_the_clock() {
        let tr = track(120.0);
        let mut h = HelpDemo::default();
        assert!(!h.is_open() && h.at(Some(&tr)).is_none());
        h.open(Some(&tr));
        assert_eq!(tr.at.load(Ordering::Relaxed), 0, "the piece starts over with the demo");
        h.tick(1.5);
        let at = h.at(Some(&tr)).unwrap();
        assert!((at.t - (1.5 + SOUND_LAG)).abs() < 1e-5 && (at.bpm - 120.0).abs() < 1e-5);
        h.close();
        assert!(!h.is_open());
        h.tick(1.0); // closed: nothing moves
        assert!(h.at(None).is_none());
    }

    #[test]
    fn a_scene_jump_lands_on_a_bar_line_and_takes_the_music_along() {
        let tr = track(120.0);
        let mut h = HelpDemo::default();
        h.open(Some(&tr));
        h.tick(2.0); // inside the first scene (4 bars of 2 s)
        h.jump(1, Some(&tr));
        let bar = 2.0;
        let now = h.at(Some(&tr)).unwrap().t - SOUND_LAG;
        assert!((now - 4.0 * bar).abs() < 1e-4, "the second scene starts after 4 bars: {now}");
        assert_eq!(tr.at.load(Ordering::Relaxed), (4.0 * bar * RATE) as usize);
        // back: well into the scene it restarts it, shortly after its start it goes to the previous one
        h.tick(3.0);
        h.jump(-1, Some(&tr));
        assert!((h.at(Some(&tr)).unwrap().t - SOUND_LAG - 4.0 * bar).abs() < 1e-4);
        h.jump(-1, Some(&tr));
        assert!(h.at(Some(&tr)).unwrap().t - SOUND_LAG < 1e-4, "the first scene");
    }

    #[test]
    fn without_a_piece_it_uses_a_default_tempo_and_does_not_touch_the_sound() {
        let mut h = HelpDemo::default();
        h.open(None);
        h.jump(1, None);
        assert!((h.at(None).unwrap().bpm - DEFAULT_BPM).abs() < 1e-5);
    }

    #[test]
    fn the_help_opens_only_when_nothing_is_moving() {
        for (m, ok) in [
            (Mode::Title, true),
            (Mode::Garage, true),
            (Mode::Paused, true),
            (Mode::Results, true),
            (Mode::Racing, false),
            (Mode::Staging, false),
        ] {
            assert_eq!(may_open(m), ok, "{m:?}");
        }
    }
}
