// SPDX-License-Identifier: MIT
//! A frame of 16-bit pixels (RGB565) of any size, and the flat triangle rasteriser that fills it.
//!
//! The rasteriser is the one of Sunset Rush (MIT, gogoag) in fixed point: a pixel is covered when its centre is inside, edges
//! shared by two triangles follow the same rounding, so a mesh has no gaps and no double paint. The size is a parameter, so
//! the same code draws the 320x170 screen of the CardputerZero and the 320x240 external one.

/// RGB565, in the byte order of the machine.
pub type Color = u16;

/// RGB565 from `0xRRGGBB`.
pub const fn rgb(c: u32) -> Color {
    (((c >> 8) & 0xf800) | ((c >> 5) & 0x07e0) | ((c >> 3) & 31)) as u16
}

/// A point on the frame, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct P {
    pub x: i32,
    pub y: i32,
}

const ONE: i64 = 1 << 16;
/// A frame of more pixels than this is refused (it becomes a 0x0 frame): it can only be a mistake or an overflow.
const MAX_PIXELS: usize = 1 << 24;

/// Blends `b` over `a`; `weight` is in `0..=32` (0 gives `a`, 32 gives `b`). Both colours are processed in two lanes.
#[inline]
pub fn blend565(a: Color, b: Color, weight: i32) -> Color {
    const MASK: u32 = 0x07e0_f81f;
    let expand = |c: u32| (c | (c << 16)) & MASK;
    let (x, y) = (expand(u32::from(a)), expand(u32::from(b)));
    let x = x.wrapping_add(y.wrapping_sub(x).wrapping_mul(weight.clamp(0, 32) as u32) >> 5) & MASK;
    (x | (x >> 16)) as u16
}

pub struct Frame {
    pub w: i32,
    pub h: i32,
    px: Vec<Color>,
}

#[inline]
fn step(a: P, b: P) -> i64 {
    // Always walk edges top to bottom so shared edges round identically.
    i64::from(b.x - a.x) * ONE / i64::from(b.y - a.y)
}

#[inline]
fn sample(v: P, dx: i64, y: i32) -> i64 {
    // Sample at y + 0.5, with a bias so an arithmetic shift gives ceil(x - 0.5).
    i64::from(v.x) * ONE + i64::from(y - v.y) * dx + dx / 2 + ONE / 2 - 1
}

impl Frame {
    pub fn new(w: i32, h: i32) -> Self {
        let (w, h) = (w.max(0), h.max(0));
        match (w as usize).checked_mul(h as usize).filter(|&n| n <= MAX_PIXELS) {
            Some(n) => Self { w, h, px: vec![0; n] },
            None => Self { w: 0, h: 0, px: Vec::new() },
        }
    }

    pub fn pixels(&self) -> &[Color] {
        &self.px
    }

    pub fn pixels_mut(&mut self) -> &mut [Color] {
        &mut self.px
    }

    pub fn clear(&mut self, c: Color) {
        self.px.fill(c);
    }

    pub fn get(&self, x: i32, y: i32) -> Option<Color> {
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| self.px[(y * self.w + x) as usize])
    }

    /// A horizontal run `[x0, x1)` on row `y`, clipped.
    #[inline]
    pub fn span(&mut self, y: i32, x0: i32, x1: i32, c: Color) {
        if y < 0 || y >= self.h || self.w <= 0 {
            return;
        }
        let (x0, x1) = (x0.max(0), x1.min(self.w));
        if x1 > x0 {
            let row = (y * self.w) as usize;
            self.px[row + x0 as usize..row + x1 as usize].fill(c);
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        for row in y.max(0)..y.saturating_add(h).min(self.h) {
            self.span(row, x, x.saturating_add(w), c);
        }
    }

    #[inline]
    pub fn dot(&mut self, x: i32, y: i32, c: Color) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
        }
    }

    /// Bresenham line, clipped pixel by pixel.
    pub fn line(&mut self, mut a: P, b: P, c: Color) {
        let (dx, dy) = ((b.x - a.x).abs(), -(b.y - a.y).abs());
        let (sx, sy) = (if b.x < a.x { -1 } else { 1 }, if b.y < a.y { -1 } else { 1 });
        let mut err = dx + dy;
        loop {
            self.dot(a.x, a.y, c);
            if a == b {
                break;
            }
            let t = 2 * err;
            if t >= dy {
                err += dy;
                a.x += sx;
            }
            if t <= dx {
                err += dx;
                a.y += sy;
            }
        }
    }

    /// One half of a triangle, between the long edge from `top` (slope `slope`) and the edge `a`-`b`.
    #[allow(clippy::too_many_arguments)] // the two edges and the side they are on
    fn half(&mut self, top: P, slope: i64, a: P, b: P, long_left: bool, color: Color) {
        let (y0, y1) = (a.y.max(0), b.y.min(self.h));
        if y0 >= y1 {
            return; // flat edge or vertically clipped half
        }
        let other = step(a, b);
        let x = sample(top, slope, y0);
        let x_other = sample(a, other, y0);
        let (mut left, mut right, ls, rs) = if long_left { (x, x_other, slope, other) } else { (x_other, x, other, slope) };
        let limit = i64::from(self.w) * ONE;
        for y in y0..y1 {
            let x0 = if left < 0 { 0 } else { (left >> 16).min(i64::from(self.w)) as i32 };
            let x1 = if right > limit { self.w } else { (right >> 16).max(0) as i32 };
            if x1 > x0 {
                let row = (y * self.w) as usize;
                self.px[row + x0 as usize..row + x1 as usize].fill(color);
            }
            left += ls;
            right += rs;
        }
    }

    pub fn tri(&mut self, p0: P, p1: P, p2: P, color: Color) {
        if self.w <= 0 || self.h <= 0 {
            return;
        }
        if (p0.x <= 0 && p1.x <= 0 && p2.x <= 0) || (p0.x >= self.w && p1.x >= self.w && p2.x >= self.w) {
            return;
        }
        let (mut a, mut b, mut c) = (p0, p1, p2);
        if a.y > b.y {
            std::mem::swap(&mut a, &mut b);
        }
        if b.y > c.y {
            std::mem::swap(&mut b, &mut c);
        }
        if a.y > b.y {
            std::mem::swap(&mut a, &mut b);
        }
        if a.y >= self.h || c.y <= 0 || a.y == c.y {
            return;
        }
        let area = i64::from(b.x - a.x) * i64::from(c.y - a.y) - i64::from(c.x - a.x) * i64::from(b.y - a.y);
        if area == 0 {
            return;
        }
        let slope = step(a, c);
        self.half(a, slope, a, b, area > 0, color);
        self.half(a, slope, b, c, area > 0, color);
    }

    pub fn quad(&mut self, a: P, b: P, c: P, d: P, color: Color) {
        self.tri(a, b, c, color);
        self.tri(a, c, d, color);
    }

    /// RGBA bytes, for a PNG.
    pub fn to_rgba(&self) -> Vec<u8> {
        self.px
            .iter()
            .flat_map(|&c| {
                let (r, g, b) = (u32::from(c >> 11) & 31, u32::from(c >> 5) & 63, u32::from(c) & 31);
                [((r << 3) | (r >> 2)) as u8, ((g << 2) | (g >> 4)) as u8, ((b << 3) | (b >> 2)) as u8, 255]
            })
            .collect()
    }

    /// The pixels as the framebuffer of the CardputerZero wants them: RGB565, little endian.
    pub fn write_le(&self, out: &mut Vec<u8>) {
        out.clear();
        out.extend(self.px.iter().flat_map(|c| c.to_le_bytes()));
    }

    /// The pixels as the SPI panel of the external screen wants them: RGB565, big endian.
    pub fn write_be(&self, out: &mut Vec<u8>) {
        out.clear();
        out.extend(self.px.iter().flat_map(|c| c.to_be_bytes()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_pack_to_565_and_back() {
        assert_eq!(rgb(0xffffff), 0xffff);
        assert_eq!(rgb(0xff0000), 0xf800);
        assert_eq!(rgb(0x00ff00), 0x07e0);
        assert_eq!(rgb(0x0000ff), 0x001f);
        let mut f = Frame::new(1, 1);
        f.dot(0, 0, rgb(0xff0000));
        assert_eq!(f.to_rgba(), [255, 0, 0, 255]);
        f.dot(0, 0, 0xffff);
        assert_eq!(f.to_rgba(), [255, 255, 255, 255]);
    }

    #[test]
    fn blending_is_exact_at_the_ends_and_in_between() {
        let (a, b) = (rgb(0x102030), rgb(0xf0e0d0));
        assert_eq!(blend565(a, b, 0), a);
        assert_eq!(blend565(a, b, 32), b);
        let mid = blend565(rgb(0x000000), rgb(0xffffff), 16);
        assert_eq!(mid, rgb(0x7f7f7f), "half way between black and white");
    }

    #[test]
    fn a_diagonal_split_leaves_no_gap_and_no_overlap() {
        let (w, h) = (37, 23);
        let mut f = Frame::new(w, h);
        f.tri(P { x: 0, y: 0 }, P { x: w, y: h }, P { x: w, y: 0 }, 0xabcd);
        f.tri(P { x: 0, y: 0 }, P { x: 0, y: h }, P { x: w, y: h }, 0x1234);
        assert!(f.pixels().iter().all(|&p| p == 0xabcd || p == 0x1234));
        assert!(f.pixels().contains(&0xabcd) && f.pixels().contains(&0x1234));
    }

    #[test]
    fn a_whole_screen_quad_fills_every_pixel() {
        let mut f = Frame::new(320, 170);
        f.quad(P { x: 0, y: 0 }, P { x: 320, y: 0 }, P { x: 320, y: 170 }, P { x: 0, y: 170 }, 7);
        assert!(f.pixels().iter().all(|&p| p == 7));
    }

    #[test]
    fn triangles_far_outside_or_off_the_edge_are_clipped_and_do_not_panic() {
        let mut f = Frame::new(40, 30);
        f.tri(P { x: -9000, y: -9000 }, P { x: 12000, y: 5 }, P { x: 3, y: 12000 }, 9);
        assert!(f.pixels().iter().all(|&p| p == 9), "a huge triangle covers the frame");
        let mut g = Frame::new(40, 30);
        g.tri(P { x: -50, y: 5 }, P { x: -10, y: 5 }, P { x: -30, y: 25 }, 9);
        g.tri(P { x: 50, y: 5 }, P { x: 90, y: 5 }, P { x: 70, y: 25 }, 9);
        g.tri(P { x: 5, y: 40 }, P { x: 9, y: 50 }, P { x: 15, y: 45 }, 9);
        assert!(g.pixels().iter().all(|&p| p == 0));
    }

    #[test]
    fn a_triangle_covers_about_its_area() {
        let mut f = Frame::new(100, 100);
        f.tri(P { x: 10, y: 10 }, P { x: 90, y: 10 }, P { x: 10, y: 90 }, 1);
        let n = f.pixels().iter().filter(|&&p| p == 1).count() as f32;
        assert!((n - 3200.0).abs() < 100.0, "{n}");
    }

    #[test]
    fn spans_boxes_and_lines_are_clipped() {
        let mut f = Frame::new(10, 10);
        f.span(-1, 0, 10, 1);
        f.span(3, -5, 4, 2);
        f.rect(8, 8, 9, 9, 3);
        f.line(P { x: -5, y: -5 }, P { x: 20, y: 20 }, 4);
        assert_eq!(f.get(0, 3), Some(2));
        assert_eq!(f.get(3, 3), Some(4), "the diagonal crosses the span");
        assert_eq!(f.get(9, 9), Some(4));
        assert_eq!(f.get(8, 9), Some(3));
        assert_eq!(f.get(10, 0), None);
    }

    #[test]
    fn zero_negative_and_huge_frames_are_safe() {
        let exercise = |f: &mut Frame| {
            f.span(0, -10, 10, 1);
            f.span(3, 0, 5, 2);
            f.rect(0, 0, 10, 10, 3);
            f.rect(-5, -5, 20, 20, 4);
            f.rect(i32::MAX, i32::MAX, i32::MAX, i32::MAX, 5);
            f.dot(0, 0, 6);
            f.dot(-1, -1, 6);
            f.line(P { x: 0, y: 0 }, P { x: 5, y: 5 }, 7);
            f.tri(P { x: 0, y: 0 }, P { x: 10, y: 0 }, P { x: 0, y: 10 }, 8);
            f.quad(P { x: 0, y: 0 }, P { x: 10, y: 0 }, P { x: 10, y: 10 }, P { x: 0, y: 10 }, 9);
            f.clear(1);
            let _ = f.get(0, 0);
            let _ = f.get(-1, -1);
            let _ = f.to_rgba();
            let _ = f.pixels().len();
        };
        for (w, h) in [(0, 0), (0, 10), (10, 0), (-1, -1), (-5, 10), (10, -5), (i32::MIN, i32::MIN), (1, 1)] {
            let (ew, eh) = (w.max(0), h.max(0));
            let mut f = Frame::new(w, h);
            assert_eq!((f.w, f.h), (ew, eh), "Frame::new({w}, {h})");
            assert_eq!(f.pixels().len(), ew as usize * eh as usize, "Frame::new({w}, {h})");
            exercise(&mut f);
        }
        for (w, h) in [(65_536, 65_536), (i32::MAX, i32::MAX), (i32::MAX, 1), (50_000, 50_000)] {
            let mut f = Frame::new(w, h);
            assert_eq!((f.w, f.h), (0, 0), "overflowing Frame::new({w}, {h}) is empty");
            assert!(f.pixels().is_empty());
            exercise(&mut f);
        }
    }

    #[test]
    fn the_byte_orders_differ_only_by_a_swap() {
        let mut f = Frame::new(2, 1);
        f.dot(0, 0, 0xf800);
        f.dot(1, 0, 0x07e0);
        let (mut le, mut be) = (Vec::new(), Vec::new());
        f.write_le(&mut le);
        f.write_be(&mut be);
        assert_eq!(le, [0x00, 0xf8, 0xe0, 0x07]);
        assert_eq!(be, [0xf8, 0x00, 0x07, 0xe0]);
    }
}
