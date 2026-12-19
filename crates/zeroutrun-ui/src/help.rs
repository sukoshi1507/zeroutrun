// SPDX-License-Identifier: MIT
//! The help, shown as a demo (stub: the scenes are being written).

use crate::frame::Frame;
use crate::text::Lang;
use zeroutrun_core::Game;

/// Bars of each scene; they add up to 32, four phrases of eight bars.
pub const SCENE_BARS: [u32; 5] = [4, 8, 8, 8, 4];

/// Draws the help at `t` seconds from the start of the music, whose tempo is `bpm`. `t` wraps around the length of the demo.
pub fn render(f: &mut Frame, _game: &Game, _lang: Lang, _t: f32, _bpm: f32) {
    f.clear(0);
}
