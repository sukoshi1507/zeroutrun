// SPDX-License-Identifier: MIT
//! The sky of Solar Orbit: a panorama of a planet and stars (1024x256 texels, a palette of 256 colours, in 16x16 tiles), turned with the
//! heading of the road and rolled with the bank, a sun with its corona, and the limb of the planet that hides it once a lap.
//!
//! The data is that of Sunset Rush (MIT, gogoag), converted to binary files by `tools/convert_orbit_assets.py`. The original draws at
//! 240x135 and one texel is about one pixel; here a texel is `width / 240` pixels, so the sky keeps its apparent size on any frame.

use crate::frame::{rgb, Color, Frame};
use crate::pose::Rig;
use zeroutrun_core::orbit::{self, SUN_RADIUS};
use zeroutrun_core::{limit, Game, Mode};

static ATLAS: &[u8] = include_bytes!("../assets/orbit_atlas.bin");
static CORONA: &[u8] = include_bytes!("../assets/orbit_corona.bin");
static PALETTE: &[u8] = include_bytes!("../assets/orbit_palette.bin");

const W: i32 = 1024;
const H: i32 = 256;
/// The row of the panorama that is at the horizon.
const LEVEL: f32 = 110.0;
const SOLAR_X: f32 = 39.0;
const SOLAR_Y: f32 = 86.0;
const EARTH_X: f32 = 124.0;
const EARTH_Y: f32 = 260.0;
const EARTH_R: f32 = 194.0;
const CORONA_R: i32 = 57;
const CORONA_SIZE: i32 = 2 * CORONA_R + 1;
const DISC: Color = rgb(0xfffcf5);
const DISC_EDGE: Color = rgb(0xfff7dc);

/// Everything the sky needs to be drawn once.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// The heading of the road, in radians (`atan2(dx, dz)`), and the direction cosine of the road along z (for the parallax).
    pub bearing: f32,
    pub dz: f32,
    pub pitch: f32,
    /// Cosine and sine of the roll of the horizon.
    pub cr: f32,
    pub sr: f32,
    /// The title and the garage look at the ring from a bit higher.
    pub raised: bool,
    /// The garage shows the car on the right: the horizon turns around another centre.
    pub garage: bool,
    pub clearance: f32,
    pub daylight: f32,
}

/// The view of the game as the camera has it.
pub fn view(game: &Game, rig: &Rig) -> View {
    let mode = game.race.mode;
    View {
        bearing: rig.sky_dx.atan2(rig.sky_dz),
        dz: rig.sky_dz,
        pitch: rig.pitch,
        cr: rig.cam.cr,
        sr: rig.cam.sr,
        raised: matches!(mode, Mode::Title | Mode::Garage),
        garage: mode == Mode::Garage,
        clearance: orbit::clearance(&game.track.points, game.race.dist),
        daylight: orbit::daylight(&game.track.points, game.race.dist),
    }
}

fn palette(i: u8) -> Color {
    Color::from_le_bytes([PALETTE[usize::from(i) * 2], PALETTE[usize::from(i) * 2 + 1]])
}

/// The index of a texel in the atlas: 16x16 tiles, 64 tiles to a row, each tile row by row.
fn atlas_index(i: i32, j: i32) -> usize {
    let (i, j) = (i & (W - 1), j);
    (((j >> 4) << 14) | ((i >> 4) << 8) | ((j & 15) << 4) | (i & 15)) as usize
}

/// Adds the light of an emitter of this `energy` to the colour: saturating, per channel, the glow of the corona.
fn radiance(c: Color, energy: u32) -> Color {
    let i = energy.min(255);
    let g = (i * (150 + 100 * i / 255)) / 255;
    let b = (i * (72 + 157 * i / 255)) / 255;
    let (r, g, b) = ((i >> 3) + u32::from(c >> 11), (g >> 2) + (u32::from(c >> 5) & 63), (b >> 3) + (u32::from(c) & 31));
    Color::try_from((r.min(31) << 11) | (g.min(63) << 5) | b.min(31)).unwrap_or(c)
}

/// The sun, its corona and the limb of the planet, in the same texels as the panorama.
fn star(f: &mut Frame, sun: (f32, f32), planet: (f32, f32), k: f32, v: &View) {
    let halo = (CORONA_R as f32 * k).ceil() as i32;
    let (px, py) = (sun.0.round() as i32, sun.1.round() as i32);
    if px < -halo || px >= f.w + halo || py < -halo || py >= f.h + halo || v.clearance <= -12.0 {
        return;
    }
    let gain = ((100.0 + 156.0 * v.daylight) * limit((v.clearance + 12.0) / 6.0, 0.0, 1.0)) as u32;
    for y in (py - halo).max(0)..=(py + halo).min(f.h - 1) {
        let tj = ((y - py) as f32 / k).round() as i32;
        if tj.abs() > CORONA_R {
            continue;
        }
        let row = ((tj + CORONA_R) * CORONA_SIZE) as usize;
        let ey = (y as f32 - planet.1) / k;
        for x in (px - halo).max(0)..=(px + halo).min(f.w - 1) {
            let ti = ((x - px) as f32 / k).round() as i32;
            if ti.abs() > CORONA_R {
                continue;
            }
            let mut energy = u32::from(CORONA[row + (ti + CORONA_R) as usize]);
            if energy == 0 {
                continue;
            }
            let ex = (x as f32 - planet.0) / k;
            let altitude = ex * ex + ey * ey - EARTH_R * EARTH_R;
            let d = (ti * ti + tj * tj) as f32;
            let idx = (y * f.w + x) as usize;
            if altitude >= 0.0 && d <= SUN_RADIUS * SUN_RADIUS {
                f.pixels_mut()[idx] = if d < (SUN_RADIUS - 1.0) * (SUN_RADIUS - 1.0) { DISC } else { DISC_EDGE };
                continue;
            }
            energy = (energy * gain) >> 8;
            if altitude < 0.0 {
                // behind the planet: only a narrow layer of light spills across the atmosphere and tapers out on the night side
                let depth = (-altitude / (2.0 * EARTH_R)) as u32;
                if depth > 8 {
                    continue;
                }
                energy = (energy * (9 - depth) * (9 - depth)) >> 7;
            }
            let c = f.pixels()[idx];
            f.pixels_mut()[idx] = radiance(c, energy);
        }
    }
}

/// Paints the whole sky.
pub fn draw(f: &mut Frame, v: &View) {
    if f.w <= 0 || f.h <= 0 {
        return;
    }
    let k = f.w as f32 / 240.0;
    let bearing = v.bearing * (W as f32 / std::f32::consts::TAU);
    let horizon_orig = if v.raised { 61.0 } else { 58.0 } + v.pitch * 78.0;
    let horizon = f.h as f32 - (135.0 - horizon_orig) * k;
    let cx = if v.garage { 179.0 * k } else { f.w as f32 / 2.0 };
    // the near limb of the planet has a small parallax against the distant star; the star stays fixed against its field when it is on
    // the other side of the ring
    let (nx, ny) = (EARTH_X - SOLAR_X, EARTH_Y - SOLAR_Y);
    let distance = (nx * nx + ny * ny).sqrt();
    let parallax = (EARTH_R + v.clearance - distance) * limit((v.dz + 0.26) * 1.6, 0.0, 1.0) / distance;
    let (ox, oy) = (nx * parallax, ny * parallax);
    let (cr, sr) = (v.cr, v.sr);
    let step = 1.0 / k;
    for y in 0..f.h {
        let dy = (y as f32 - horizon) * step;
        // the texel at the left end of this row, and how it moves along the row
        let dx0 = (0.0 - cx) * step;
        let mut u = bearing - ox + dx0 * cr + dy * sr;
        let mut t = LEVEL - oy + dy * cr - dx0 * sr;
        let (du, dv) = (cr * step, -sr * step);
        let row = (y * f.w) as usize;
        let width = f.w as usize;
        let px = f.pixels_mut();
        for x in 0..width {
            let j = t.floor() as i32;
            px[row + x] = if (0..H).contains(&j) { palette(ATLAS[atlas_index(u.floor() as i32, j)]) } else { 0 };
            u += du;
            t += dv;
        }
    }
    // the sun: its place in the panorama, then on the screen with the roll
    let mut x = SOLAR_X - bearing;
    if x > W as f32 / 2.0 {
        x -= W as f32;
    }
    let y = SOLAR_Y - LEVEL;
    let sx = cx + (x * cr - y * sr) * k;
    let sy = horizon + (x * sr + y * cr) * k;
    let planet = (sx + ((nx + ox) * cr - (ny + oy) * sr) * k, sy + ((nx + ox) * sr + (ny + oy) * cr) * k);
    star(f, (sx, sy), planet, k, v);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn straight(bearing: f32) -> View {
        View { bearing, dz: 1.0, pitch: 0.0, cr: 1.0, sr: 0.0, raised: false, garage: false, clearance: 5.0, daylight: 1.0 }
    }

    #[test]
    fn the_data_has_the_size_the_layout_says() {
        assert_eq!(ATLAS.len(), (W * H) as usize);
        assert_eq!(CORONA.len(), (CORONA_SIZE * CORONA_SIZE) as usize);
        assert_eq!(PALETTE.len(), 512);
        assert_eq!(palette(0), rgb(0x000000), "index 0 is black");
        assert_eq!(palette(1), rgb(0xf8fcf8));
    }

    #[test]
    fn texels_are_in_tiles_of_sixteen_and_every_one_has_its_own_place() {
        assert_eq!(atlas_index(0, 0), 0);
        assert_eq!(atlas_index(1, 0), 1);
        assert_eq!(atlas_index(0, 1), 16);
        assert_eq!(atlas_index(16, 0), 256, "the next tile");
        assert_eq!(atlas_index(0, 16), 64 * 256, "the next row of tiles");
        assert_eq!(atlas_index(W - 1, H - 1), (W * H) as usize - 1);
        assert_eq!(atlas_index(W, 0), atlas_index(0, 0), "the panorama wraps round the yaw");
        assert_eq!(atlas_index(-1, 0), atlas_index(W - 1, 0));
        let mut seen = vec![false; (W * H) as usize];
        for j in 0..H {
            for i in 0..W {
                let n = atlas_index(i, j);
                assert!(!seen[n]);
                seen[n] = true;
            }
        }
    }

    #[test]
    fn the_sky_is_painted_everywhere_the_panorama_reaches_and_the_stars_move_with_the_heading() {
        let mut a = Frame::new(320, 170);
        let mut b = Frame::new(320, 170);
        draw(&mut a, &straight(0.0));
        draw(&mut b, &straight(1.0));
        let lit = |f: &Frame| f.pixels().iter().filter(|&&p| p != 0).count();
        assert!(lit(&a) > 320 * 40, "{} pixels painted", lit(&a));
        assert_ne!(a.pixels(), b.pixels());
        let mut c = Frame::new(320, 170);
        draw(&mut c, &straight(0.0));
        assert_eq!(a.pixels(), c.pixels(), "the same view, the same sky");
    }

    #[test]
    fn the_sun_is_there_when_looking_at_it_and_hidden_by_the_planet_in_the_eclipse() {
        // the sun is at texel 39 of the panorama: looking at it, its disc is on the middle of the screen
        let bearing = SOLAR_X / (W as f32 / std::f32::consts::TAU);
        let mut f = Frame::new(320, 170);
        draw(&mut f, &View { clearance: 9.0, ..straight(bearing) });
        let disc = f.pixels().iter().filter(|&&p| p == DISC).count();
        assert!(disc > 100, "the disc of the sun has {disc} pixels");
        let mut eclipse = Frame::new(320, 170);
        draw(&mut eclipse, &View { clearance: -12.0, daylight: 0.0, ..straight(bearing) });
        assert_eq!(eclipse.pixels().iter().filter(|&&p| p == DISC).count(), 0, "the planet is in front of the sun");
        // half way: a part of the disc shows
        let mut half = Frame::new(320, 170);
        draw(&mut half, &View { clearance: 0.0, daylight: 0.5, ..straight(bearing) });
        let part = half.pixels().iter().filter(|&&p| p == DISC).count();
        assert!(part > 0 && part < disc, "{part} of {disc}");
    }

    #[test]
    fn the_roll_turns_the_horizon_and_any_size_is_safe() {
        let mut level = Frame::new(320, 170);
        let mut rolled = Frame::new(320, 170);
        draw(&mut level, &straight(0.3));
        draw(&mut rolled, &View { cr: 0.9, sr: 0.436, ..straight(0.3) });
        assert_ne!(level.pixels(), rolled.pixels());
        for (w, h) in [(0, 0), (1, 1), (4, 4), (30, 170), (320, 4), (240, 135), (320, 240), (500, 300)] {
            let mut f = Frame::new(w, h);
            draw(&mut f, &View { clearance: 9.0, ..straight(SOLAR_X / (W as f32 / std::f32::consts::TAU)) });
        }
    }

    #[test]
    fn the_glow_adds_light_and_never_overflows() {
        assert_eq!(radiance(0, 0), 0);
        assert!(radiance(0, 255) > 0);
        assert_eq!(radiance(0xffff, 255), 0xffff, "saturates");
        let dim = radiance(rgb(0x102030), 40);
        assert!(dim > rgb(0x102030) || dim == rgb(0x102030));
    }

    #[test]
    fn drawing_the_sky_is_cheap() {
        let mut f = Frame::new(320, 240);
        let v = View { clearance: 9.0, ..straight(SOLAR_X / (W as f32 / std::f32::consts::TAU)) };
        let t = std::time::Instant::now();
        for _ in 0..20 {
            draw(&mut f, &v);
        }
        let each = t.elapsed() / 20;
        println!("orbit sky at 320x240: {each:?}");
        assert!(each.as_millis() < 5, "{each:?}");
    }
}
