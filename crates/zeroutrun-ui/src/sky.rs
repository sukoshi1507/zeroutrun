// SPDX-License-Identifier: MIT
//! The sunset behind the road: sky, sun, sea, mountains and the city on the far shore.
//!
//! Port of the Sunset Coast backdrop of Sunset Rush (MIT, gogoag). Every layer is a ring of cells that closes on a whole
//! number of cells, so it scrolls with the heading of the car and only the visible slice is generated.

use crate::frame::{rgb, Color, Frame, P};
use crate::gfx::nearest;

const fn channel(a: u32, b: u32, shift: u32, t: i32, n: i32) -> u32 {
    let (x, y) = (((a >> shift) & 255) as i32, ((b >> shift) & 255) as i32);
    ((x * (n - t) + y * t) / n) as u32
}

const fn tint(a: u32, b: u32, t: i32, n: i32) -> Color {
    rgb(channel(a, b, 16, t, n) << 16 | channel(a, b, 8, t, n) << 8 | channel(a, b, 0, t, n))
}

struct Palette {
    sky: [Color; 33],
    sun: [Color; 13],
    sea: [Color; 19],
}

const fn palette() -> Palette {
    let mut p = Palette { sky: [0; 33], sun: [0; 13], sea: [0; 19] };
    let mut i = 0;
    while i <= 32 {
        p.sky[i] = if i < 11 {
            tint(0x423092, 0xb044aa, i as i32, 11)
        } else if i < 20 {
            tint(0xb044aa, 0xff658a, i as i32 - 11, 9)
        } else {
            tint(0xff658a, 0xffc574, i as i32 - 20, 12)
        };
        i += 1;
    }
    i = 0;
    while i <= 12 {
        p.sun[i] = tint(0xfffee4, 0xffa035, i as i32, 12);
        i += 1;
    }
    i = 0;
    while i <= 18 {
        p.sea[i] = if i < 7 { tint(0x5bdfda, 0x228bbf, i as i32, 7) } else { tint(0x228bbf, 0x283b80, i as i32 - 7, 11) };
        i += 1;
    }
    p
}

static PALETTE: Palette = palette();

fn hash(x: u32) -> u32 {
    let x = (x ^ 0xa38b_f129).wrapping_mul(0x7feb_352d);
    x ^ (x >> 15)
}

/// The horizon: its height at the middle of the frame, how far round the car has turned, its tilt and the zoom of the lens.
struct Sky {
    y: i32,
    turn: f32,
    roll: f32,
    zoom: f32,
    cx: i32,
    w: i32,
}

impl Sky {
    fn waterline(&self, x: i32) -> i32 {
        self.y + nearest((x - self.cx) as f32 * self.roll)
    }

    fn point(&self, x: i32, high: i32) -> P {
        P { x, y: self.waterline(x) - nearest(high as f32 * self.zoom) }
    }

    /// Each layer closes on a whole number of cells. Only the visible slice is generated, even as atan2 wraps from +pi to -pi.
    fn layer(&self, step: i32, cells: i32, offset: i32, mut draw: impl FnMut(i32, i32, u32)) {
        let phase = self.turn * (step * cells) as f32 + offset as f32;
        let w = nearest(step as f32 * self.zoom);
        // the half width of the frame in layer units, and a cell more
        let reach = (self.w as f32 * 0.5 / self.zoom) + step as f32;
        let mut cell = ((phase - reach) / step as f32) as i32;
        while (cell * step) as f32 <= phase + reach {
            let x = self.cx + nearest(((cell * step) as f32 - phase) * self.zoom);
            draw(x, w, hash((cell % cells) as u32));
            cell += 1;
        }
    }
}

fn upper(f: &mut Frame, s: &Sky, colors: &[Color; 33]) {
    let end = s.y + nearest(s.w as f32 * 0.5 * s.roll.abs()) + 2;
    for y in 0..end.min(f.h) {
        let c = if y < s.y { colors[(y * 32 / s.y) as usize] } else { colors[32] };
        f.span(y, 0, f.w, c);
    }
}

fn sunset(f: &mut Frame, s: &Sky, sun_x: i32, cy: i32) {
    upper(f, s, &PALETTE.sky);
    s.layer(81, 8, 17, |x, w, seed| {
        let y = (s.y * (14 + (seed % 41) as i32)) / 100 + (s.waterline(x) - s.y) / 2;
        let a = x + ((seed >> 8) % 19) as i32;
        let b = a + w / 3 + ((seed >> 12) % 15) as i32;
        f.span(y, a, b, rgb(0xff8da4));
        if seed & 1 != 0 {
            f.span(y - 1, a + 9, b - 5, rgb(0xff8da4));
        }
        if seed & 2 != 0 {
            f.span(y + 2, a + 18, b + 15, rgb(0xffb08b));
        }
    });
    let r = nearest(19.0 * s.zoom);
    for i in -r..=r {
        // The cutouts near the bottom of the disc let the sky show through, and widen towards the base.
        if matches!(i, 2 | 6 | 10 | 11 | 15 | 16) {
            continue;
        }
        let w = nearest(((r * r - i * i) as f32).sqrt());
        f.span(cy + i, sun_x - w, sun_x + w + 1, PALETTE.sun[((r + i) * 6 / r) as usize]);
    }
}

fn water(f: &mut Frame, s: &Sky, colors: &[Color; 19]) {
    let (mut a, mut b) = (s.point(0, 0), s.point(s.w, 0));
    for (i, color) in colors.iter().enumerate() {
        let i = i as i32;
        // The bands spread out in the foreground.
        let d = if i == 18 { s.w.max(f.h) * 2 } else { i + 1 + (i * i) / 6 };
        let (c, e) = (s.point(s.w, -d), s.point(0, -d));
        f.quad(a, b, c, e, *color);
        a = e;
        b = c;
    }
}

fn ocean(f: &mut Frame, s: &Sky, sun_x: i32) {
    water(f, s, &PALETTE.sea);
    for i in 0..28i32 {
        let seed = hash((i + 51) as u32);
        let d = 2 + i + i * i / 15;
        let x = (seed.wrapping_add(nearest(1536.0 * s.turn) as u32) % (s.w + 20) as u32) as i32 - 10;
        let w = 3 + i / 2 + ((seed >> 10) % 8) as i32;
        f.span(s.waterline(x) + d, x, x + w, if i < 16 { rgb(0x88f9ec) } else { rgb(0x417aba) });
        // Break up the sunset's reflection as the waves grow closer.
        let mid = sun_x + ((seed >> 8) % (w as u32 + 1)) as i32 - w / 2;
        let y = s.waterline(mid) + d;
        let (a, b) = (mid - w / 2, mid + w / 2 + 1);
        let lit = if i < 9 {
            rgb(0xffe89e)
        } else if i < 17 {
            rgb(0xff9c86)
        } else {
            rgb(0xb76da6)
        };
        if seed & 3 == 0 || i < 10 {
            f.span(y, a, b, lit);
        } else {
            f.span(y, a, mid - 1, lit);
            f.span(y + 1, mid + 3, b + ((seed >> 6) % 5) as i32, lit);
        }
    }
}

fn mountains(f: &mut Frame, s: &Sky) {
    s.layer(72, 11, 6, |x, w, seed| {
        let h = 15 + (seed % 17) as i32;
        let tip = x + w * (32 + ((seed >> 5) % 35) as i32) / 100;
        let (left, right) = (s.point(x, -1), s.point(x + w + 1, -1));
        let (peak, ridge) = (s.point(tip, h), s.point(tip - w / 8, 0));
        let shoulder = s.point(tip + w / 9, h - 7);
        let east = s.point(x + 4 * w / 5, h / 2 + ((seed >> 11) % 8) as i32);
        f.tri(left, peak, ridge, rgb(0xc6568c));
        f.tri(peak, shoulder, ridge, rgb(0x8a4388));
        f.quad(ridge, shoulder, east, right, rgb(0xac4d8c));
        if seed & 2 != 0 {
            f.tri(peak, s.point(tip - w / 6, h / 2), s.point(tip - w / 12, h / 2 + 2), rgb(0xf77c8f));
        }
        f.tri(left, s.point(x + w / 6, h / 2 + ((seed >> 9) % 6) as i32), s.point(tip, h / 3), rgb(0xd7608e));
    });
    s.layer(62, 16, 25, |x, w, seed| {
        let (a, b) = (s.point(x, 0), s.point(x + w + 1, 0));
        let peak = s.point(x + w / 3, 6 + (seed % 11) as i32);
        let foot = s.point(x + w / 2, 0);
        let hill = s.point(x + 3 * w / 4, 6 + ((seed >> 6) % 6) as i32);
        f.tri(a, peak, foot, rgb(0x824182));
        f.tri(peak, hill, foot, rgb(0x693979));
        f.tri(hill, b, foot, rgb(0x793d7f));
    });
}

fn coast(f: &mut Frame, s: &Sky) {
    const SHADE: Color = rgb(0x3a2c67);
    const LIGHT: Color = rgb(0x79467f);
    s.layer(128, 9, 86, |x, w, seed| {
        let n = 5 + (seed % 5) as i32;
        let step = w / 15;
        for i in 0..n {
            let v = hash(seed.wrapping_add(i as u32));
            let l = x + step * i;
            let b = s.waterline(l) + 1;
            let size = step - (v % 3) as i32;
            let tower = i == n / 2 && seed & 1 != 0;
            let top = b - nearest(s.zoom * if tower { 18 + (v % 5) as i32 } else { 5 + ((v >> 5) % 10) as i32 } as f32);
            f.rect(l, top, size, b - top, SHADE);
            f.rect(l, top, 2, b - top, LIGHT);
            if tower {
                f.rect(l + 1, top - 3, size - 2, 3, SHADE);
                if seed & 4 != 0 {
                    f.rect(l + size / 2, top - 7, 1, 5, SHADE);
                    f.dot(l + size / 2, top - 7, rgb(0xffb08b));
                }
            }
            let mut y = top + 2;
            while y < b - 2 {
                if (v >> (((y - top) / 4) as u32 & 31)) & 1 != 0 {
                    f.span(y, l + 2, l + size - 1, rgb(0xff9c86));
                }
                y += 4;
            }
        }
        f.quad(s.point(x - 6, 1), s.point(x + n * step + 5, 1), s.point(x + n * step + 9, -2), s.point(x - 10, -2), SHADE);
    });
    s.layer(124, 11, 11, |x, w, seed| {
        let (l, r) = (s.point(x, -3), s.point(x + 3 * w / 4, -3));
        let peak = s.point(x + w / 4, 4 + (seed % 7) as i32);
        let foot = s.point(x + w / 3, -3);
        let mid = s.point(x + w / 2, 2);
        f.tri(l, peak, foot, rgb(0x56326d));
        f.quad(peak, mid, r, foot, rgb(0x332856));
        f.line(l, r, rgb(0x655794));
    });
}

/// Paints the whole backdrop. `sky_y` is the height of the horizon at the middle of the frame, `dx` and `dz` the heading of
/// the camera, `roll` the tilt of the horizon, `lens` the focal length in pixels. Everything below the horizon is sea.
pub fn draw(f: &mut Frame, sky_y: i32, dx: f32, dz: f32, roll: f32, lens: f32) {
    let w = f.w;
    let s = Sky { y: sky_y, turn: 1.0 + dx.atan2(dz) * 0.159_154_94, roll, zoom: lens / 128.0, cx: w / 2, w };
    // The sun hangs over the inland side and swings with the heading.
    let sun_x = s.cx + nearest((45.0 - 52.0 * dx + 8.0 * dz) * s.zoom);
    let cy = s.waterline(sun_x) - nearest(19.0 * s.zoom) - 3;
    sunset(f, &s, sun_x, cy);
    ocean(f, &s, sun_x);
    mountains(f, &s);
    coast(f, &s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_palette_runs_from_the_first_colour_to_the_last() {
        assert_eq!(PALETTE.sky[0], rgb(0x423092));
        assert_eq!(PALETTE.sky[32], rgb(0xffc574));
        assert_eq!(PALETTE.sun[0], rgb(0xfffee4));
        assert_eq!(PALETTE.sun[12], rgb(0xffa035));
        assert_eq!(PALETTE.sea[0], rgb(0x5bdfda));
        assert_eq!(PALETTE.sea[18], rgb(0x283b80));
    }

    #[test]
    fn the_backdrop_covers_every_pixel_whatever_the_frame_and_the_tilt() {
        for (w, h) in [(240, 135), (320, 170), (320, 240)] {
            for roll in [-0.05, 0.0, 0.05] {
                let mut f = Frame::new(w, h);
                f.clear(0);
                draw(&mut f, h * 36 / 100, 0.3, 0.9, roll, 133.0 * w as f32 / 240.0);
                let black = f.pixels().iter().filter(|&&p| p == 0).count();
                assert_eq!(black, 0, "{black} pixels left unpainted on {w}x{h} with roll {roll}");
            }
        }
    }

    #[test]
    fn the_sun_swings_with_the_heading() {
        let at = |dx: f32, dz: f32| {
            let mut f = Frame::new(320, 170);
            draw(&mut f, 60, dx, dz, 0.0, 177.0);
            f.pixels().iter().position(|&p| p == PALETTE.sun[0])
        };
        assert!(at(0.0, 1.0).is_some(), "the sun is on screen when looking straight");
        assert_ne!(at(0.0, 1.0), at(0.9, 0.4));
    }
}
