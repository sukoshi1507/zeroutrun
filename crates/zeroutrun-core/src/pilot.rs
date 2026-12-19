// SPDX-License-Identifier: MIT
//! A driver that keeps the car on the road with the gas down. It exists for tests, demo scenes and benchmarks: the same
//! pictures and the same timings on every run, with nobody at the keyboard.

use crate::game::Game;
use crate::keys::Keys;

/// The keys to hold this step: gas, and steer against the drift of the bend ahead and the offset from the middle.
pub fn keys(game: &Game) -> Keys {
    let r = &game.race;
    let bend = game.track.bend_at(r.dist + r.speed * 0.25);
    let want = bend * 10.0 - r.side * 2.5;
    let mut keys = Keys::NONE.with(Keys::GAS);
    if want > 0.25 {
        keys = keys.with(Keys::RIGHT);
    } else if want < -0.25 {
        keys = keys.with(Keys::LEFT);
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use crate::race::{Mode, LAPS};
    use crate::settings::Settings;

    #[test]
    fn the_pilot_finishes_three_laps_of_every_circuit_on_the_road() {
        for course in crate::course::COURSES {
            let mut g = Game::new(Settings { course, ..Settings::default() });
            g.tick(10, Keys(Keys::START));
            g.tick(10, Keys::NONE);
            for _ in 0..310 {
                g.tick(10, Keys::NONE);
            }
            let (mut off, mut total) = (0u32, 0u32);
            while g.race.mode == Mode::Racing && total < 60_000 {
                let k = keys(&g);
                g.tick(10, k);
                total += 1;
                off += u32::from(g.race.side.abs() > 1.0);
            }
            assert_eq!(g.race.mode, Mode::Results, "{course:?}: not finished after 600 s");
            assert!(off * 25 < total, "{course:?}: off the road {off} steps of {total}");
            let best = *g.race.lap_time.iter().min().unwrap();
            // the ring is quicker: its pads push to 91 m/s (the original's author measured 16.8 s with all eight)
            let range = if course.is_orbit() { 15_000..35_000 } else { 20_000..35_000 };
            assert!(range.contains(&best), "{course:?}: lap times {:?}", g.race.lap_time);
        }
    }

    #[test]
    fn the_pilot_drives_three_laps_on_the_road_at_a_good_pace() {
        let mut g = Game::new(Settings::default());
        g.tick(10, Keys(Keys::START));
        g.tick(10, Keys::NONE);
        for _ in 0..310 {
            g.tick(10, Keys::NONE);
        }
        let (mut off, mut total) = (0u32, 0u32);
        while g.race.mode == Mode::Racing && total < 60_000 {
            let k = keys(&g);
            g.tick(10, k);
            total += 1;
            if g.race.side.abs() > 1.0 {
                off += 1;
            }
        }
        assert_eq!(g.race.mode, Mode::Results, "not finished after 600 s");
        assert!(off * 50 < total, "off the road {off} steps of {total}");
        let best = *g.race.lap_time.iter().min().unwrap();
        assert!(best > 20_000 && best < 30_000, "lap times {:?} (62.5 m/s on 1280 m is 20.5 s)", g.race.lap_time);
        assert_eq!(g.race.lap, LAPS);
    }
}
