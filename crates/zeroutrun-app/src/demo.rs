// SPDX-License-Identifier: MIT
//! Deterministic scenes for screenshots and tests: the game is driven by a pilot, never by a clock, so every run gives the
//! same pictures.

use zeroutrun_core::{pilot, Game, Keys, Settings};

fn press(game: &mut Game, bit: u16) {
    game.tick(10, Keys(bit));
    game.tick(10, Keys::NONE);
}

fn drive(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 100.0) as u32 {
        let keys = pilot::keys(game);
        game.tick(10, keys);
    }
}

/// The names of the scenes `scene` knows.
pub const SCENES: [&str; 8] = ["title", "garage", "staging", "race", "boost", "paused", "results", "tunnel"];

/// A game in the state of the named scene, `seconds` after the start of a race where that means something.
pub fn scene(name: &str, seconds: f32, settings: Settings) -> Option<Game> {
    let mut game = Game::new(settings);
    match name {
        "title" => {
            for _ in 0..(seconds * 100.0) as u32 {
                game.tick(10, Keys::NONE);
            }
        }
        "garage" => press(&mut game, Keys::GARAGE),
        "staging" => {
            press(&mut game, Keys::START);
            for _ in 0..(seconds * 100.0) as u32 {
                game.tick(10, Keys::NONE);
            }
        }
        "race" | "boost" | "paused" | "results" | "tunnel" => {
            press(&mut game, Keys::START);
            for _ in 0..320 {
                game.tick(10, Keys::NONE);
            }
            if name == "tunnel" {
                // up to the mouth of the tunnel
                let mouth = (0..256).find(|&i| game.track.course.tunnel(i)).unwrap_or(100) as f32 * 5.0 - 40.0;
                while game.race.dist < mouth {
                    let keys = pilot::keys(&game);
                    game.tick(10, keys);
                }
            }
            let seconds = if name == "tunnel" { 1.0 } else { seconds };
            if name == "boost" {
                for _ in 0..(seconds * 100.0) as u32 {
                    let keys = pilot::keys(&game).with(Keys::BOOST);
                    game.tick(10, keys);
                }
            } else {
                drive(&mut game, seconds);
            }
            if name == "paused" {
                press(&mut game, Keys::PAUSE);
            }
            if name == "results" {
                while game.race.mode != zeroutrun_core::Mode::Results && game.race.elapsed < 300_000 {
                    let keys = pilot::keys(&game);
                    game.tick(10, keys);
                }
            }
        }
        _ => return None,
    }
    Some(game)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zeroutrun_core::Mode;

    #[test]
    fn every_scene_exists_and_is_in_the_mode_its_name_says() {
        for (name, mode) in [
            ("title", Mode::Title),
            ("garage", Mode::Garage),
            ("staging", Mode::Staging),
            ("race", Mode::Racing),
            ("boost", Mode::Racing),
            ("paused", Mode::Paused),
            ("results", Mode::Results),
            ("tunnel", Mode::Racing),
        ] {
            let g = scene(name, if name == "staging" { 1.0 } else { 5.0 }, Settings::default()).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(g.race.mode, mode, "{name}");
        }
        assert!(scene("nope", 0.0, Settings::default()).is_none());
        assert_eq!(SCENES.len(), 8);
    }

    #[test]
    fn the_same_scene_is_the_same_game() {
        let a = scene("race", 8.0, Settings::default()).unwrap();
        let b = scene("race", 8.0, Settings::default()).unwrap();
        assert_eq!((a.race.dist, a.race.side, a.race.speed), (b.race.dist, b.race.side, b.race.speed));
    }
}
