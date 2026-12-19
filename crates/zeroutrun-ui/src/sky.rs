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
    /// A zoom or width outside these bounds cannot be drawn: cells vanish or their offsets overflow.
    fn usable(&self) -> bool {
        self.w > 0 && self.zoom > 0.0 && self.zoom.is_finite() && self.zoom <= 1.0e3
    }

    fn waterline(&self, x: i32) -> i32 {
        self.y.saturating_add(nearest((i64::from(x) - i64::from(self.cx)) as f32 * self.roll))
    }

    fn point(&self, x: i32, high: i32) -> P {
        P { x, y: self.waterline(x).saturating_sub(nearest(high as f32 * self.zoom)) }
    }

    /// Each layer closes on a whole number of cells. Only the visible slice is generated, even as atan2 wraps from +pi to -pi.
    fn layer(&self, step: i32, cells: i32, offset: i32, mut draw: impl FnMut(i32, i32, u32)) {
        if !self.usable() || step <= 0 || cells <= 0 {
            return;
        }
        let phase = self.turn * (step * cells) as f32 + offset as f32;
        let w = nearest(step as f32 * self.zoom);
        // the half width of the frame in layer units, and a cell more
        let reach = (self.w as f32 * 0.5 / self.zoom) + step as f32;
        if !reach.is_finite() || reach > 1.0e6 {
            return;
        }
        let mut cell = ((phase - reach) / step as f32) as i32;
        while (cell * step) as f32 <= phase + reach {
            let x = self.cx + nearest(((cell * step) as f32 - phase) * self.zoom);
            draw(x, w, hash((cell % cells) as u32));
            cell += 1;
        }
    }
}

fn upper(f: &mut Frame, s: &Sky, colors: &[Color; 33]) {
    let end = s.y.saturating_add(nearest(s.w as f32 * 0.5 * s.roll.abs())).saturating_add(2);
    for y in 0..end.min(f.h) {
        let c = if y < s.y { colors[((i64::from(y) * 32 / i64::from(s.y)) as usize).min(32)] } else { colors[32] };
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
    if r >= 1 {
        for i in -r..=r {
            // The cutouts near the bottom of the disc let the sky show through, and widen towards the base.
            if matches!(i, 2 | 6 | 10 | 11 | 15 | 16) {
                continue;
            }
            let w = nearest(((r * r - i * i) as f32).sqrt());
            f.span(cy + i, sun_x - w, sun_x + w + 1, PALETTE.sun[((r + i) * 6 / r) as usize]);
        }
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

/// A sky and a water gradient from three and three colours: the circuits other than the coast share this shape.
struct Backdrop {
    sky: [Color; 33],
    water: [Color; 19],
}

const fn backdrop(high: u32, mid: u32, low: u32, shore: u32, shallows: u32, deep: u32) -> Backdrop {
    let mut b = Backdrop { sky: [0; 33], water: [0; 19] };
    let mut i = 0;
    while i <= 32 {
        b.sky[i] = if i < 13 { tint(high, mid, i as i32, 13) } else { tint(mid, low, i as i32 - 13, 19) };
        i += 1;
    }
    i = 0;
    while i <= 18 {
        b.water[i] = if i < 6 { tint(shore, shallows, i as i32, 6) } else { tint(shallows, deep, i as i32 - 6, 12) };
        i += 1;
    }
    b
}

static NIGHT: Backdrop = backdrop(0x0b1033, 0x433593, 0xff78aa, 0x654ab8, 0x1a2961, 0x101537);
static DAY: Backdrop = backdrop(0x1870bd, 0x70c7f2, 0xdbfdff, 0xd5fafa, 0x59cecf, 0x337aa9);

/// The cream white of the original's stars and lamps.
const SNOW: Color = rgb(0xfff5da);

/// Night sky, stars and the cool moon with its stepped halo. Its altitude follows the road pitch through the horizon.
fn moonlight(f: &mut Frame, s: &Sky, x: i32) {
    upper(f, s, &NIGHT.sky);
    s.layer(6, 104, 0, |a, _, v| {
        let y = s.waterline(a) - 18 - (v % 52) as i32;
        f.dot(a, y, if v & 1 != 0 { rgb(0xb1c3ff) } else { rgb(0x8272d5) });
        // One star in eight twinkles as a little cross.
        if v & 14 == 0 {
            f.span(y, a - 1, a + 2, rgb(0x98c3ff));
            f.dot(a, y + 1, rgb(0x98c3ff));
            f.dot(a, y - 1, rgb(0x98c3ff));
            f.dot(a, y, SNOW);
        }
    });
    let r = nearest(10.0 * s.zoom);
    let y = s.waterline(x) - nearest(29.0 * s.zoom);
    for j in -r - 2..=r + 2 {
        let w = nearest((((r + 2) * (r + 2) - j * j) as f32).sqrt());
        f.span(y + j, x - w, x + w + 1, rgb(0xa77bde));
        if j < -r || j > r {
            continue;
        }
        let w = nearest(((r * r - j * j) as f32).sqrt());
        f.span(y + j, x - w, x + w + 1, if j > r / 3 { rgb(0xffcce3) } else { rgb(0xfff4ea) });
    }
    // Craters and the shadow of the lower limb.
    f.span(y - 3, x + 1, x + 6, rgb(0xffd9e7));
    f.span(y - 2, x + 3, x + 7, rgb(0xffd9e7));
    f.span(y, x - 6, x - 2, rgb(0xffd9e7));
    f.span(y + 5, x - 19, x - 3, rgb(0xd991cb));
    f.span(y + 7, x - 10, x + 15, rgb(0xd991cb));
}

/// The neon harbour: water, the far bank, the lit towers with their reflections and the observation decks.
fn harbor(f: &mut Frame, s: &Sky) {
    water(f, s, &NIGHT.water);
    const DEEP: Color = rgb(0x11133c);
    const WALL: Color = rgb(0x292366);
    const VIOLET: Color = rgb(0x503888);
    const ICE: Color = rgb(0x4df8ff);
    const ROSE: Color = rgb(0xff4eae);
    // Far bank and the primary skyline scroll at different angular speeds.
    s.layer(7, 102, 23, |x, w, v| {
        let h = nearest((9 + (v % 13) as i32) as f32 * s.zoom);
        let top = s.waterline(x) - h;
        f.rect(x, top, w + 1, h, if v & 2 != 0 { VIOLET } else { rgb(0x734692) });
        if v & 4 != 0 {
            f.rect(x + 2, top - 3, w - 3, 4, VIOLET);
        }
        if v & 8 != 0 {
            f.span(top + 2, x + 1, x + w - 2, rgb(0xcd77af));
        }
    });
    s.layer(13, 70, 41, |x, w, v| {
        let n = 6 + (v % 6) as i32;
        let h = nearest((8 + ((v >> 10) % 16) as i32 + if v % 5 == 1 { 8 } else { 0 }) as f32 * s.zoom);
        let y = s.waterline(x);
        let top = y - h;
        let lit = if v & 64 != 0 { ICE } else { ROSE };
        let dim = if v & 64 != 0 { rgb(0x3b7fc1) } else { rgb(0xac3f9f) };
        f.rect(x, top, n, h, DEEP);
        f.rect(x, top, 3, h, WALL);
        if v & 8 != 0 {
            f.rect(x + 1, top - 3, n - 2, 3, DEEP);
            f.rect(x + 3, top - 7, 1, 5, DEEP);
            f.dot(x + 3, top - 7, ROSE);
        }
        f.span(top, x + 1, x + n - 1, lit);
        if v & 16 != 0 {
            f.rect(x + n - 2, top + 2, 1, h - 3, dim);
            let mut j = 3;
            while j < h - 2 {
                f.span(top + j, x + 2, x + n - 3, if (v >> (j & 15) as u32) & 1 != 0 { dim } else { lit });
                j += 3;
            }
        } else {
            let mut j = 2;
            while j < h - 2 {
                let mut k = 2;
                while k < n - 1 {
                    if (v >> ((j + k * 3) & 15) as u32) & 1 != 0 {
                        f.dot(x + k, top + j, lit);
                    }
                    k += 3;
                }
                j += 3;
            }
        }
        // Step down the reflected facade in short strips. Nearer waves spread the slivers of light further apart and break them up.
        for j in 0..9i32 {
            let d = 3 + j + j * j / 3;
            let a = x + ((v >> (2 * j as u32)) & 7) as i32 - 3;
            f.span(y + d, a, a + n - j / 2, if j < 3 { dim } else { WALL });
            if j < 6 && v & (1u32 << j) != 0 {
                f.span(y + d, a + 2, a + 5, if j < 3 { lit } else { dim });
            }
        }
        f.rect(x, y - 5, w + 1, 6, DEEP);
        f.span(y - 3, x + 1, x + w - 2, dim);
    });
    // A pair of ringed observation decks and a lit mast.
    s.layer(210, 5, 62, |x, _, _| {
        let b = s.waterline(x);
        let top = b - nearest(34.0 * s.zoom);
        f.tri(P { x: x - 5, y: b }, P { x, y: top - 2 }, P { x: x + 6, y: b }, DEEP);
        f.line(P { x: x - 4, y: b }, P { x, y: top }, VIOLET);
        f.rect(x, top - 10, 1, 11, DEEP);
        f.dot(x, top - 10, ROSE);
        f.rect(x - 4, top, 9, 4, DEEP);
        f.span(top + 1, x - 5, x + 6, ICE);
        f.rect(x - 6, top + 8, 13, 5, DEEP);
        f.span(top + 9, x - 7, x + 8, ROSE);
        f.span(top + 10, x - 4, x + 5, rgb(0xffb1ee));
    });
}

/// The alpine lake: snow shelves, two ranges of white peaks, blue foothills and a fringe of pines.
fn alpine(f: &mut Frame, s: &Sky) {
    upper(f, s, &DAY.sky);
    water(f, s, &DAY.water);
    const WHITE: Color = rgb(0xf9ffff);
    const ICE: Color = rgb(0xb2ddf9);
    const SLATE: Color = rgb(0x527ab7);
    const STONE: Color = rgb(0x3867a5);
    s.layer(70, 9, 44, |x, w, v| {
        let y = s.waterline(x) - nearest((23 + (v % 27) as i32) as f32 * s.zoom);
        let (l, r) = (x + w / 4, x + 3 * w / 4);
        f.span(y + 2, x, r + 5, ICE);
        f.span(y + 1, x + 3, r + 10, WHITE);
        f.span(y + 3, l, r + 17, ICE);
        for j in 0..5i32 {
            let h = 2 + ((v >> (3 * j as u32)) & 3) as i32;
            let a = x + 8 + j * 7;
            f.rect(a, y - h + 1, 12, h, WHITE);
            f.span(y - h, a + 3, a + 10, WHITE);
        }
    });
    // Two staggered ranges. Snow on the sunlit slopes drops much lower than the bright cornices on the steep eastern faces.
    s.layer(52, 14, 4, |x, w, v| {
        let top = s.point(x + w / 2, 15 + (v % 13) as i32);
        let foot = s.point(x + w / 4, 0);
        f.tri(s.point(x - w / 3, 0), top, foot, rgb(0xcfedff));
        f.tri(top, s.point(x + w + w / 4, 0), foot, rgb(0x84b6e2));
    });
    s.layer(72, 11, 13, |x, w, v| {
        let h = 23 + (v % 19) as i32;
        let mx = x + w * (38 + ((v >> 7) % 23) as i32) / 100;
        let lean = ((v >> 11) % 29) as i32 - 14;
        // Points in percent of the width and of the height of the peak, leaning with the wind.
        let p = |a: i32, b: i32| s.point(mx + (a + lean * b / 100) * w / 100, b * h / 100);
        let (peak, base, ridge) = (p(0, 100), p(-12, 0), p(10, 0));
        let (left, saddle, ledge) = (p(-73, 0), p(-25, 60), p(-35, 63 + ((v >> 1) % 22) as i32));
        let (right, tip, notch) = (p(69, 0), p(31, 58 + ((v >> 4) % 28) as i32), p(22, 56));
        f.tri(left, ledge, base, SLATE);
        f.tri(ledge, saddle, base, STONE);
        f.tri(saddle, peak, base, rgb(0x80afe0));
        f.tri(peak, ridge, base, SLATE);
        f.tri(peak, notch, ridge, STONE);
        f.tri(notch, tip, ridge, SLATE);
        f.tri(tip, right, ridge, STONE);
        f.tri(ledge, p(-51, 39), p(-39, 53), WHITE);
        f.tri(ledge, saddle, p(-39, 53), ICE);
        if v & 2 != 0 {
            let spur = p(-19, 84);
            f.tri(spur, saddle, p(-10, 78), WHITE);
            f.tri(spur, p(-24, 60), p(-22, 44), ICE);
        }
        f.tri(peak, saddle, p(-21, 51), WHITE);
        f.tri(peak, p(-19, 60), p(-20, 41), WHITE);
        f.tri(peak, p(-12, 62), p(-7, 41), WHITE);
        f.tri(peak, p(-7, 41), p(-3, 72), WHITE);
        f.tri(peak, p(-6, 51), p(2, 70), ICE);
        f.tri(peak, p(3, 69), p(17, 66), ICE);
        f.tri(peak, p(12, 71), p(13, 48), rgb(0x77a5df));
        f.tri(tip, notch, p(21, 36), ICE);
        f.tri(tip, p(21, 36), p(36, 51), rgb(0x89bce6));
        f.tri(tip, p(31, 58), p(44, 41), ICE);
    });
    s.layer(46, 21, 6, |x, w, v| {
        let l = s.point(x - w / 3, -1);
        let r = s.point(x + w + w / 3, -1);
        let a = s.point(x + w / 3, 6 + (v % 10) as i32);
        let b = s.point(x + w / 2, 0);
        f.tri(l, a, b, rgb(0x4286b1));
        f.tri(a, r, b, rgb(0x2a5d91));
        let y = s.waterline(x) + ((v >> 6) % 24) as i32 + 3;
        f.span(y, x, x + w / 3, ICE);
        f.span(y + 5, x + w / 2, x + 3 * w / 4, rgb(0x4392ac));
    });
    const PINE: Color = rgb(0x164064);
    s.layer(6, 198, 48, |x, w, v| {
        let h = 3 + (v % 7) as i32;
        let y = s.waterline(x);
        let top = x + ((v >> 3) % 4) as i32 - 2;
        f.tri(P { x: top - 4, y }, P { x: top, y: y - h }, P { x: top + 4, y }, PINE);
        if h > 5 {
            f.tri(P { x: top - 3, y: y - 3 }, P { x: top, y: y - h - 4 }, P { x: top + 3, y: y - 3 }, PINE);
            f.line(P { x: top, y: y - h - 3 }, P { x: top - 2, y: y - 4 }, rgb(0x77b5d0));
        }
        f.rect(x - 2, y - 1, w + 1, 2, PINE);
    });
}

fn sky_of(f: &Frame, sky_y: i32, dx: f32, dz: f32, roll: f32, lens: f32) -> Sky {
    Sky { y: sky_y, turn: 1.0 + dx.atan2(dz) * 0.159_154_94, roll, zoom: lens / 128.0, cx: f.w / 2, w: f.w }
}

/// The backdrop of NEON HARBOR: a night sky with a moon over the water of the bay. Same parameters as `draw`.
pub fn draw_harbor(f: &mut Frame, sky_y: i32, dx: f32, dz: f32, roll: f32, lens: f32) {
    if f.w <= 0 || f.h <= 0 {
        return;
    }
    let s = sky_of(f, sky_y, dx, dz, roll, lens);
    if !s.usable() {
        return;
    }
    // The moon sits 50 px right of the centre of the original's 240 px frame and swings with the heading.
    moonlight(f, &s, s.cx + 50 + nearest((25.0 * dx + 14.0 * dz) * s.zoom));
    harbor(f, &s);
}

/// The backdrop of ALPINE PASS: a clear sky over a mountain lake. Same parameters as `draw`.
pub fn draw_alpine(f: &mut Frame, sky_y: i32, dx: f32, dz: f32, roll: f32, lens: f32) {
    if f.w <= 0 || f.h <= 0 {
        return;
    }
    let s = sky_of(f, sky_y, dx, dz, roll, lens);
    if !s.usable() {
        return;
    }
    alpine(f, &s);
}

/// Paints the whole backdrop. `sky_y` is the height of the horizon at the middle of the frame, `dx` and `dz` the heading of
/// the camera, `roll` the tilt of the horizon, `lens` the focal length in pixels. Everything below the horizon is sea.
pub fn draw(f: &mut Frame, sky_y: i32, dx: f32, dz: f32, roll: f32, lens: f32) {
    if f.w <= 0 || f.h <= 0 {
        return;
    }
    let w = f.w;
    let s = Sky { y: sky_y, turn: 1.0 + dx.atan2(dz) * 0.159_154_94, roll, zoom: lens / 128.0, cx: w / 2, w };
    if !s.usable() {
        return;
    }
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

    type Draw = fn(&mut Frame, i32, f32, f32, f32, f32);
    const OTHER_CIRCUITS: [(&str, Draw); 2] = [("harbor", draw_harbor), ("alpine", draw_alpine)];

    #[test]
    fn the_other_backdrops_cover_every_pixel_whatever_the_frame_and_the_tilt() {
        for (name, paint) in OTHER_CIRCUITS {
            for (w, h) in [(240, 135), (320, 170), (320, 240)] {
                for roll in [-0.05, 0.0, 0.05] {
                    let mut f = Frame::new(w, h);
                    f.clear(0);
                    paint(&mut f, h * 36 / 100, 0.3, 0.9, roll, 133.0 * w as f32 / 240.0);
                    let black = f.pixels().iter().filter(|&&p| p == 0).count();
                    assert_eq!(black, 0, "{name}: {black} pixels left unpainted on {w}x{h} with roll {roll}");
                }
            }
        }
    }

    #[test]
    fn the_far_scenery_of_the_other_circuits_scrolls_with_the_heading() {
        for (name, paint) in OTHER_CIRCUITS {
            let at = |dx: f32, dz: f32| {
                let mut f = Frame::new(320, 170);
                paint(&mut f, 60, dx, dz, 0.0, 177.0);
                f.pixels().to_vec()
            };
            assert_eq!(at(0.0, 1.0), at(0.0, 1.0), "{name} is deterministic");
            assert_ne!(at(0.0, 1.0), at(0.3, 0.95), "{name} scrolls");
        }
    }

    #[test]
    fn the_night_and_day_palettes_run_from_the_first_colour_to_the_last() {
        assert_eq!(NIGHT.sky[0], rgb(0x0b1033));
        assert_eq!(NIGHT.sky[32], rgb(0xff78aa));
        assert_eq!(NIGHT.water[0], rgb(0x654ab8));
        assert_eq!(NIGHT.water[18], rgb(0x101537));
        assert_eq!(DAY.sky[0], rgb(0x1870bd));
        assert_eq!(DAY.sky[32], rgb(0xdbfdff));
        assert_eq!(DAY.water[0], rgb(0xd5fafa));
        assert_eq!(DAY.water[18], rgb(0x337aa9));
    }

    #[test]
    fn the_moon_is_on_screen_when_looking_straight() {
        let mut f = Frame::new(320, 170);
        draw_harbor(&mut f, 60, 0.0, 1.0, 0.0, 177.0);
        assert!(f.pixels().contains(&rgb(0xfff4ea)));
    }

    #[test]
    fn the_three_backdrops_survive_any_frame_size_and_lens() {
        type Draw = fn(&mut Frame, i32, f32, f32, f32, f32);
        const ALL: [(&str, Draw); 3] = [("coast", draw), ("harbor", draw_harbor), ("alpine", draw_alpine)];
        const SIZES: [(i32, i32); 11] =
            [(0, 0), (1, 1), (4, 4), (30, 170), (31, 170), (320, 4), (320, 100), (320, 116), (320, 170), (320, 240), (500, 300)];
        for (name, paint) in ALL {
            for (w, h) in SIZES {
                for lens in [0.0f32, -177.0, 1e-9, 133.0 * w as f32 / 240.0] {
                    for sky_y in [0, h * 36 / 100] {
                        for roll in [-0.05f32, 0.0, 0.05] {
                            let mut f = Frame::new(w, h);
                            paint(&mut f, sky_y, 0.3, 0.9, roll, lens);
                            assert_eq!(f.pixels().len(), f.w as usize * f.h as usize, "{name} on {w}x{h}");
                        }
                    }
                }
                if w >= 100 && h >= 60 {
                    let mut f = Frame::new(w, h);
                    paint(&mut f, h * 36 / 100, 0.3, 0.9, 0.0, 133.0 * w as f32 / 240.0);
                    let px = f.pixels();
                    assert!(px.iter().any(|&p| p != px[0]), "{name} paints nothing on {w}x{h}");
                }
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
