// SPDX-License-Identifier: MIT
//! The picture of ZerOutrun: a software renderer on a 16-bit frame of any size.
//!
//! `scene::render` draws the whole picture (sky, road, cars, overlay) on a [`Frame`]; the frame is then written to a screen.
//! The code is a port of Sunset Rush by gogoag (MIT), see `THIRD_PARTY.md`.

pub mod car;
pub mod cjk;
pub mod dash;
pub mod effects;
pub mod frame;
pub mod gfx;
pub mod help;
pub mod hud;
pub mod pose;
pub mod road;
pub mod road_alpine;
pub mod road_harbor;
pub mod road_orbit;
pub mod scene;
pub mod sky;
pub mod sky_orbit;
pub mod text;
pub mod title;

pub use frame::{rgb, Color, Frame};
pub use hud::{ExtNote, HelpAt, Info};
pub use text::Lang;
