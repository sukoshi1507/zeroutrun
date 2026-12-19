// SPDX-License-Identifier: MIT
//! The game as a whole: modes, the 10 ms clock, the keys that move between screens and the garage.

use crate::course::{Course, COURSES};
use crate::keys::Keys;
use crate::race::{Mode, Race, GRID_MS, STEP_MS};
use crate::settings::Settings;
use crate::track::Track;

/// Something to be heard. The app turns these into sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Tick,
    Go,
    Crash,
    Boost,
    Lap,
    Finish,
    Select,
}

/// Number of liveries.
pub const PAINTS: u8 = 6;
/// Rows of the garage: the circuit, the livery and the statistics line.
pub const GARAGE_ROWS: usize = 3;
/// A long stall (a stopped process, a slow frame) is not replayed: at most this much game time passes in one tick.
const MAX_ELAPSED_MS: u32 = 240;

struct Saved {
    race: Race,
    settings: Settings,
    leftover: u32,
}

pub struct Game {
    pub track: Track,
    pub race: Race,
    pub settings: Settings,
    /// The row of the garage under the cursor.
    pub selection: usize,
    leftover: u32,
    previous: Keys,
    saved: Option<Saved>,
    cues: Vec<Cue>,
    save_due: bool,
}

impl Game {
    pub fn new(settings: Settings) -> Self {
        let mut race = Race::new();
        race.best = settings.best_here();
        let mut game = Self {
            track: Track::new(settings.course),
            race,
            settings,
            selection: 0,
            leftover: 0,
            previous: Keys::NONE,
            saved: None,
            cues: Vec::new(),
            save_due: false,
        };
        game.race.grid();
        game.race.mode = Mode::Title;
        game.advance(Keys::NONE);
        game
    }

    /// The sounds to play since the last call.
    pub fn take_cues(&mut self) -> Vec<Cue> {
        std::mem::take(&mut self.cues)
    }

    /// True once after the settings changed and should be written to disk.
    pub fn take_save(&mut self) -> bool {
        std::mem::take(&mut self.save_due)
    }

    fn cue(&mut self, cue: Cue) {
        self.cues.push(cue);
    }

    /// A paused race that the garage can go back to.
    pub fn can_resume(&self) -> bool {
        self.saved.as_ref().is_some_and(|s| s.race.mode == Mode::Paused && s.settings.course == self.settings.course)
    }

    /// Puts the circuit of the settings under the cars.
    fn use_course(&mut self) {
        if self.track.course != self.settings.course {
            self.track = Track::new(self.settings.course);
        }
        self.race.best = self.settings.best_here();
    }

    fn new_race(&mut self) {
        self.use_course();
        // on the ring the rivals stand wide, the launch pad is in the middle
        self.race.grid_lane(if self.settings.course.is_orbit() { 0.70 } else { 0.42 });
        self.leftover = 0;
        self.saved = None;
    }

    fn advance(&mut self, keys: Keys) {
        let r = &mut self.race;
        r.timer += STEP_MS;
        match r.mode {
            Mode::Title | Mode::Garage => r.demo_drive(),
            Mode::Staging => {
                if r.timer >= GRID_MS {
                    r.mode = Mode::Racing;
                    r.timer = 0;
                    self.cues.push(Cue::Go);
                } else if r.timer.is_multiple_of(1000) {
                    self.cues.push(Cue::Tick);
                }
            }
            Mode::Racing => {
                let new_best = r.step(&self.track, keys, &mut self.cues);
                if new_best {
                    self.settings.best[self.settings.course.index()] = self.race.best;
                    self.save_due = true;
                }
            }
            Mode::Paused | Mode::Results => {}
        }
    }

    fn open_garage(&mut self) {
        let race = self.race.clone();
        self.saved = Some(Saved { race, settings: self.settings.clone(), leftover: self.leftover });
        self.race.best = self.settings.best_here();
        self.race.grid();
        self.leftover = 0;
        self.selection = 0;
        self.race.mode = Mode::Garage;
        self.advance(Keys::NONE);
    }

    fn garage_keys(&mut self, pressed: Keys) {
        if pressed.has(Keys::GARAGE | Keys::MENU) {
            // leave without keeping what was changed
            if let Some(saved) = self.saved.take() {
                let clock = self.race.clock;
                self.settings = saved.settings;
                self.race = saved.race;
                self.race.clock = clock;
                self.leftover = saved.leftover;
                self.use_course();
            }
        } else if pressed.has(Keys::START) {
            let changed = self.saved.as_ref().is_none_or(|s| s.settings != self.settings);
            if changed {
                self.save_due = true;
            }
            if self.can_resume() {
                if let Some(saved) = self.saved.take() {
                    let clock = self.race.clock;
                    self.race = saved.race;
                    self.race.clock = clock;
                    self.leftover = saved.leftover;
                    self.race.mode = Mode::Racing;
                }
            } else {
                self.new_race();
            }
        } else if pressed.has(Keys::GAS | Keys::BRAKE) {
            let step = if pressed.has(Keys::GAS) { GARAGE_ROWS - 1 } else { 1 };
            self.selection = (self.selection + step) % GARAGE_ROWS;
        } else if pressed.has(Keys::LEFT | Keys::RIGHT) {
            let dir: i32 = if pressed.has(Keys::LEFT) { -1 } else { 1 };
            if self.selection == 0 {
                let i = (self.settings.course.index() as i32 + dir).rem_euclid(COURSES.len() as i32) as usize;
                self.settings.course = Course::from_index(i);
                // the backdrop of the garage is the circuit that is chosen
                self.use_course();
                self.race.timer = 0;
                self.advance(Keys::NONE);
            } else if self.selection == 1 {
                self.settings.paint = (i32::from(self.settings.paint) + dir).rem_euclid(i32::from(PAINTS)) as u8;
            } else {
                self.settings.telemetry = !self.settings.telemetry;
            }
        } else {
            return;
        }
        self.cue(Cue::Select);
    }

    /// Advances the game by `elapsed_ms` of real time with the keys `held` down now.
    pub fn tick(&mut self, elapsed_ms: u32, held: Keys) {
        let pressed = held.pressed_since(self.previous);
        self.previous = held;
        // the clock only drives animations and blinking: after 49 days it wraps rather than panics
        self.race.clock = self.race.clock.wrapping_add(elapsed_ms);
        if self.race.mode == Mode::Garage {
            self.garage_keys(pressed);
            if self.race.mode != Mode::Garage {
                return;
            }
            self.leftover += elapsed_ms.min(MAX_ELAPSED_MS);
            while self.leftover >= STEP_MS {
                self.leftover -= STEP_MS;
                self.advance(Keys::NONE);
            }
            return;
        }
        let mode = self.race.mode;
        if pressed.has(Keys::GARAGE) && matches!(mode, Mode::Title | Mode::Results | Mode::Paused) {
            self.open_garage();
            self.cue(Cue::Select);
            return;
        }
        if pressed.has(Keys::MUTE) {
            self.race.muted = !self.race.muted;
        }
        if pressed.has(Keys::MENU) && mode != Mode::Title {
            if mode == Mode::Racing {
                self.race.mode = Mode::Paused;
            } else {
                // from the lights, the pause or the results back to the title
                self.new_race();
                self.race.mode = Mode::Title;
                self.advance(Keys::NONE);
            }
            self.cue(Cue::Select);
            return;
        }
        let mut elapsed = elapsed_ms;
        if (matches!(mode, Mode::Title | Mode::Results) && pressed.has(Keys::START)) || pressed.has(Keys::RESET) {
            self.new_race();
            self.cue(Cue::Tick);
            elapsed = 0;
        } else if (mode == Mode::Racing && pressed.has(Keys::PAUSE | Keys::START))
            || (mode == Mode::Paused && pressed.has(Keys::PAUSE | Keys::START))
        {
            self.race.mode = if mode == Mode::Paused { Mode::Racing } else { Mode::Paused };
            self.cue(Cue::Select);
            elapsed = 0;
        }
        // Fixed step; a long stall is discarded.
        if self.race.mode != Mode::Paused {
            self.leftover += elapsed.min(MAX_ELAPSED_MS);
            while self.leftover >= STEP_MS {
                self.leftover -= STEP_MS;
                self.advance(held);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::{LAPS, RIVALS};
    use crate::track::LENGTH;

    fn press(game: &mut Game, bit: u16) {
        game.tick(10, Keys(bit));
        game.tick(10, Keys::NONE);
    }

    fn drive(game: &mut Game, ms: u32, keys: Keys) {
        for _ in 0..ms / 10 {
            game.tick(10, keys);
        }
    }

    #[test]
    fn it_opens_on_the_title_and_enter_puts_the_cars_on_the_grid() {
        let mut g = Game::new(Settings::default());
        assert_eq!(g.race.mode, Mode::Title);
        press(&mut g, Keys::START);
        assert_eq!(g.race.mode, Mode::Staging);
        assert_eq!((g.race.dist, g.race.speed, g.race.rank), (0.0, 0.0, 1 + RIVALS));
    }

    #[test]
    fn the_lights_count_three_seconds_then_go() {
        let mut g = Game::new(Settings::default());
        press(&mut g, Keys::START);
        let _ = g.take_cues();
        drive(&mut g, 2900, Keys::NONE);
        assert_eq!(g.race.mode, Mode::Staging);
        drive(&mut g, 200, Keys::NONE);
        assert_eq!(g.race.mode, Mode::Racing);
        let cues = g.take_cues();
        assert!(cues.contains(&Cue::Tick) && cues.contains(&Cue::Go), "{cues:?}");
    }

    #[test]
    fn the_gas_makes_the_car_go_and_brakes_stop_it() {
        let mut g = Game::new(Settings::default());
        press(&mut g, Keys::START);
        drive(&mut g, 3100, Keys::NONE);
        drive(&mut g, 2000, Keys::NONE.with(Keys::GAS));
        assert!(g.race.speed > 25.0, "{}", g.race.speed);
        drive(&mut g, 3000, Keys::NONE.with(Keys::BRAKE));
        assert_eq!(g.race.speed, 0.0);
    }

    #[test]
    fn a_long_stall_is_not_replayed() {
        let mut g = Game::new(Settings::default());
        press(&mut g, Keys::START);
        drive(&mut g, 3100, Keys::NONE);
        let before = g.race.elapsed;
        g.tick(60_000, Keys::NONE.with(Keys::GAS));
        assert!(g.race.elapsed - before <= 250, "{}", g.race.elapsed - before);
    }

    #[test]
    fn enter_pauses_a_race_and_resumes_it() {
        let mut g = Game::new(Settings::default());
        press(&mut g, Keys::START);
        drive(&mut g, 4000, Keys::NONE.with(Keys::GAS));
        press(&mut g, Keys::START);
        assert_eq!(g.race.mode, Mode::Paused);
        press(&mut g, Keys::START);
        assert_eq!(g.race.mode, Mode::Racing);
    }

    #[test]
    fn pause_freezes_the_race_and_resumes() {
        let mut g = Game::new(Settings::default());
        press(&mut g, Keys::START);
        drive(&mut g, 4000, Keys::NONE.with(Keys::GAS));
        press(&mut g, Keys::PAUSE);
        assert_eq!(g.race.mode, Mode::Paused);
        let frozen = (g.race.elapsed, g.race.dist);
        drive(&mut g, 2000, Keys::NONE.with(Keys::GAS));
        assert_eq!((g.race.elapsed, g.race.dist), frozen);
        press(&mut g, Keys::PAUSE);
        assert_eq!(g.race.mode, Mode::Racing);
    }

    #[test]
    fn a_pilot_finishes_three_laps_and_the_time_is_a_record() {
        let mut g = Game::new(Settings::default());
        press(&mut g, Keys::START);
        drive(&mut g, 3100, Keys::NONE);
        let mut laps_seen = 1;
        for _ in 0..(300_000 / 10) {
            let keys = crate::pilot::keys(&g);
            g.tick(10, keys);
            laps_seen = laps_seen.max(g.race.lap);
            if g.race.mode == Mode::Results {
                break;
            }
        }
        assert_eq!(g.race.mode, Mode::Results, "not finished after 300 s: lap {} at {} m", g.race.lap, g.race.dist);
        assert_eq!(laps_seen, LAPS);
        assert!(g.race.record && g.race.best == g.race.elapsed);
        assert!(g.take_save(), "a new best time is saved");
        assert_eq!(g.settings.best_here(), g.race.elapsed);
        assert_eq!(g.settings.best[1..], [0, 0, 0], "the other circuits keep their own record");
        assert!(g.race.lap_time.iter().all(|t| *t > 15_000 && *t < 90_000), "{:?}", g.race.lap_time);
        let total: u32 = g.race.lap_time.iter().sum();
        assert_eq!(total, g.race.elapsed);
        assert!(g.race.dist >= LAPS as f32 * LENGTH);
    }

    #[test]
    fn a_slower_race_than_the_best_is_not_a_record() {
        let mut g = Game::new(Settings { best: [1000, 0, 0, 0], ..Settings::default() });
        press(&mut g, Keys::START);
        drive(&mut g, 3100, Keys::NONE);
        for _ in 0..(300_000 / 10) {
            let keys = crate::pilot::keys(&g);
            g.tick(10, keys);
            if g.race.mode == Mode::Results {
                break;
            }
        }
        assert!(!g.race.record && g.race.best == 1000);
        assert!(!g.take_save());
    }

    #[test]
    fn the_garage_changes_the_livery_and_keeps_it_on_enter_only() {
        let mut g = Game::new(Settings::default());
        press(&mut g, Keys::GARAGE);
        assert_eq!(g.race.mode, Mode::Garage);
        press(&mut g, Keys::BRAKE); // down to the livery
        press(&mut g, Keys::RIGHT);
        assert_eq!(g.settings.paint, 1);
        press(&mut g, Keys::GARAGE);
        assert_eq!((g.race.mode, g.settings.paint), (Mode::Title, 0), "C goes back and drops the change");
        press(&mut g, Keys::GARAGE);
        press(&mut g, Keys::BRAKE);
        press(&mut g, Keys::LEFT);
        assert_eq!(g.settings.paint, PAINTS - 1, "the livery wraps");
        press(&mut g, Keys::START);
        assert_eq!(g.race.mode, Mode::Staging);
        assert!(g.take_save());
        assert_eq!(g.settings.paint, PAINTS - 1);
    }

    #[test]
    fn the_garage_changes_the_circuit_and_each_has_its_own_record() {
        use crate::course::Course;
        let mut g = Game::new(Settings { best: [61_000, 0, 77_000, 0], ..Settings::default() });
        press(&mut g, Keys::GARAGE);
        assert_eq!(g.selection, 0, "the circuit is the first line");
        press(&mut g, Keys::RIGHT);
        assert_eq!((g.settings.course, g.track.course, g.race.best), (Course::Harbor, Course::Harbor, 0));
        press(&mut g, Keys::RIGHT);
        assert_eq!((g.track.course, g.race.best), (Course::Alpine, 77_000));
        press(&mut g, Keys::RIGHT);
        assert_eq!((g.track.course, g.race.best), (Course::Orbit, 0));
        press(&mut g, Keys::RIGHT);
        assert_eq!((g.track.course, g.race.best), (Course::Coast, 61_000), "round and round");
        press(&mut g, Keys::LEFT);
        assert_eq!(g.track.course, Course::Orbit);
        // C goes back to what it was, circuit included
        press(&mut g, Keys::GARAGE);
        assert_eq!((g.settings.course, g.track.course), (Course::Coast, Course::Coast));
        // Enter keeps it and starts a race on it
        press(&mut g, Keys::GARAGE);
        press(&mut g, Keys::RIGHT);
        press(&mut g, Keys::START);
        assert_eq!((g.race.mode, g.track.course), (Mode::Staging, Course::Harbor));
        assert!(g.take_save());
    }

    #[test]
    fn on_the_ring_the_first_pad_pushes_the_car_once_and_nowhere_else_does() {
        use crate::course::Course;
        let run = |course: Course| {
            let mut g = Game::new(Settings { course, ..Settings::default() });
            press(&mut g, Keys::START);
            drive(&mut g, 3100, Keys::NONE);
            let _ = g.take_cues();
            let (mut boosts, mut max_pad, mut top, mut at_push) = (0, 0, 0.0f32, None);
            for _ in 0..800 {
                let keys = crate::pilot::keys(&g);
                g.tick(10, keys);
                boosts += g.take_cues().iter().filter(|c| **c == Cue::Boost).count();
                if g.race.pad_ms > max_pad {
                    max_pad = g.race.pad_ms;
                    at_push.get_or_insert(g.race.dist);
                }
                top = top.max(g.race.speed);
            }
            (boosts, max_pad, top, at_push, g.race.pad_ms)
        };
        let (boosts, max_pad, top, at, left) = run(Course::Orbit);
        assert_eq!(max_pad, crate::orbit::PAD_MS, "the push lasts as long as a pad says");
        assert!(boosts >= 1 && top > 79.0, "{boosts} boosts, top {top} m/s");
        let at = at.unwrap();
        assert!((14.0 * 5.0..17.0 * 5.0).contains(&at), "the first push is on the first pad: {at} m");
        assert_eq!(left, 0, "after 8 s the push is over");
        let (_, pad_elsewhere, top_elsewhere, ..) = run(Course::Coast);
        assert_eq!(pad_elsewhere, 0, "no pads on the coast");
        assert!(top_elsewhere <= 79.0 + 1e-3, "{top_elsewhere}");
    }

    #[test]
    fn braking_on_a_pad_cancels_its_push_and_a_spent_pad_does_not_restart() {
        use crate::course::Course;
        let mut g = Game::new(Settings { course: Course::Orbit, ..Settings::default() });
        press(&mut g, Keys::START);
        drive(&mut g, 3100, Keys::NONE);
        while g.race.pad_ms == 0 {
            let keys = crate::pilot::keys(&g);
            g.tick(10, keys);
            assert!(g.race.dist < 200.0, "never reached a pad");
        }
        assert!(g.race.boost, "the pad boosts");
        g.tick(10, Keys(Keys::GAS | Keys::BRAKE));
        assert_eq!(g.race.pad_ms, 0, "the brake ends the push");
        // on the same pad again with the gas: it was spent on this pass
        let before = g.race.last_pad;
        for _ in 0..20 {
            g.tick(10, Keys(Keys::GAS));
        }
        if crate::orbit::pad_under(g.race.dist, g.race.side) == Some(before) {
            assert_eq!(g.race.pad_ms, 0, "a spent pad does not push again");
        }
    }

    #[test]
    fn a_paused_race_is_not_resumed_on_another_circuit() {
        let mut g = Game::new(Settings::default());
        press(&mut g, Keys::START);
        drive(&mut g, 5000, Keys::NONE.with(Keys::GAS));
        press(&mut g, Keys::PAUSE);
        press(&mut g, Keys::GARAGE);
        assert!(g.can_resume());
        press(&mut g, Keys::RIGHT);
        assert!(!g.can_resume());
        press(&mut g, Keys::START);
        assert_eq!(g.race.mode, Mode::Staging, "a new race on the new circuit");
    }

    #[test]
    fn the_garage_resumes_a_paused_race() {
        let mut g = Game::new(Settings::default());
        press(&mut g, Keys::START);
        drive(&mut g, 5000, Keys::NONE.with(Keys::GAS));
        press(&mut g, Keys::PAUSE);
        let at = (g.race.elapsed, g.race.dist);
        press(&mut g, Keys::GARAGE);
        assert_eq!(g.race.mode, Mode::Garage);
        press(&mut g, Keys::START);
        // `press` lets one more step pass after the key: the race goes on from where it stopped, not from the start
        assert_eq!(g.race.mode, Mode::Racing);
        assert!(g.race.elapsed >= at.0 && g.race.elapsed <= at.0 + 10 && (g.race.dist - at.1).abs() < 1.0);
    }

    #[test]
    fn escape_pauses_a_race_and_then_goes_back_to_the_title() {
        let mut g = Game::new(Settings::default());
        press(&mut g, Keys::START);
        drive(&mut g, 4000, Keys::NONE.with(Keys::GAS));
        press(&mut g, Keys::MENU);
        assert_eq!(g.race.mode, Mode::Paused);
        press(&mut g, Keys::MENU);
        assert_eq!(g.race.mode, Mode::Title);
        press(&mut g, Keys::MENU);
        assert_eq!(g.race.mode, Mode::Title, "the title is left to the app, which quits");
        press(&mut g, Keys::GARAGE);
        press(&mut g, Keys::MENU);
        assert_eq!(g.race.mode, Mode::Title, "Esc leaves the garage like C");
    }

    #[test]
    fn reset_restarts_from_the_grid_and_mute_toggles() {
        let mut g = Game::new(Settings::default());
        press(&mut g, Keys::START);
        drive(&mut g, 6000, Keys::NONE.with(Keys::GAS));
        press(&mut g, Keys::RESET);
        assert_eq!((g.race.mode, g.race.elapsed), (Mode::Staging, 0));
        press(&mut g, Keys::MUTE);
        assert!(g.race.muted);
        press(&mut g, Keys::RESET);
        assert!(g.race.muted, "the mute switch survives a restart");
    }
}
