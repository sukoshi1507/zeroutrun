// SPDX-License-Identifier: MIT
//! The rules of ZerOutrun: the track, the race, the rivals, the contacts and the saved settings.
//!
//! Nothing here draws or touches a device, so all of it is tested on a PC. The rules are a port of Sunset Rush by gogoag
//! (MIT, <https://github.com/gogoag/sunset_rush>), see `THIRD_PARTY.md`.
//!
//! Units: metres and seconds. A car's side position is measured in half road widths (`-1` and `1` are the road edges).

pub mod contact;
pub mod course;
pub mod game;
pub mod keys;
pub mod orbit;
pub mod pilot;
pub mod race;
pub mod settings;
pub mod track;

pub use course::{Course, COURSES};
pub use game::{Cue, Game};
pub use keys::Keys;
pub use race::{Mode, Opponent, Race, LAPS, RIVALS};
pub use settings::Settings;
pub use track::{Track, TrackPoint, HALF_ROAD, LENGTH, SEGMENT};

/// Keeps `x` between `a` and `b` (the original's `limit`).
#[inline]
pub fn limit(x: f32, a: f32, b: f32) -> f32 {
    if x < a {
        a
    } else if x > b {
        b
    } else {
        x
    }
}

/// Linear interpolation.
#[inline]
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
