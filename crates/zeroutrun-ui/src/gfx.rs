// SPDX-License-Identifier: MIT
//! 3D on the frame: vectors in camera space, the projection and the faces that go through it.
//!
//! Camera-space metres: right, down, forward. All 3D objects share this projection.

use crate::frame::{rgb, Color, Frame, P};
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Add for V {
    type Output = V;
    fn add(self, b: V) -> V {
        V { x: self.x + b.x, y: self.y + b.y, z: self.z + b.z }
    }
}

impl Sub for V {
    type Output = V;
    fn sub(self, b: V) -> V {
        V { x: self.x - b.x, y: self.y - b.y, z: self.z - b.z }
    }
}

impl Mul<f32> for V {
    type Output = V;
    fn mul(self, s: f32) -> V {
        V { x: self.x * s, y: self.y * s, z: self.z * s }
    }
}

pub const fn v(x: f32, y: f32, z: f32) -> V {
    V { x, y, z }
}

pub fn dot3(a: V, b: V) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

pub fn unit(a: V) -> V {
    a * (1.0 / dot3(a, a).sqrt())
}

pub fn cross(a: V, b: V) -> V {
    V { x: a.y * b.z - a.z * b.y, y: a.z * b.x - a.x * b.z, z: a.x * b.y - a.y * b.x }
}

/// Round half away from zero, as an integer.
#[inline]
pub fn nearest(a: f32) -> i32 {
    (a + if a < 0.0 { -0.5 } else { 0.5 }) as i32
}

/// Nothing closer than this is drawn: faces that cross it are clipped.
pub const NEAR: f32 = 0.85;

// The palette shared by the title, the road and the HUD.
pub const INK: Color = rgb(0x170e34);
pub const SNOW: Color = rgb(0xfff5da);
pub const AQUA: Color = rgb(0x53fff1);
pub const GOLD: Color = rgb(0xffd453);
pub const PINK: Color = rgb(0xff365d);

#[derive(Clone, Copy, Debug)]
pub struct Projection {
    pub lens: f32,
    pub cx: i32,
    pub cy: i32,
}

impl Projection {
    pub fn screen(&self, p: V) -> P {
        let k = self.lens / p.z;
        P { x: self.cx + nearest(k * p.x), y: self.cy + nearest(k * p.y) }
    }
}

/// Where the 3D draws: a frame and the projection onto it.
pub struct Gfx<'a> {
    pub f: &'a mut Frame,
    pub view: Projection,
}

impl Gfx<'_> {
    pub fn face(&mut self, a: V, b: V, c: V, d: V, color: Color) {
        let near = [a, b, c, d].map(|p| p.z >= NEAR);
        if near.iter().all(|&n| n) {
            let (a, b, c, d) = (self.view.screen(a), self.view.screen(b), self.view.screen(c), self.view.screen(d));
            self.f.quad(a, b, c, d, color);
        } else if near.iter().any(|&n| n) {
            self.clip_face([a, b, c, d], color);
        }
    }

    pub fn facet(&mut self, a: V, b: V, c: V, color: Color) {
        if a.z >= NEAR && b.z >= NEAR && c.z >= NEAR {
            let (a, b, c) = (self.view.screen(a), self.view.screen(b), self.view.screen(c));
            self.f.tri(a, b, c, color);
        } else if a.z >= NEAR || b.z >= NEAR || c.z >= NEAR {
            self.clip_face([a, b, c, c], color);
        }
    }

    /// Clip in camera space. Clamping a single vertex to a positive Z instead would stretch the nearest guardrails, roof and
    /// tyre faces across the screen.
    fn clip_face(&mut self, q: [V; 4], color: Color) {
        let mut pts = [P::default(); 6];
        let mut n = 0;
        let mut prev = q[3];
        for p in q {
            if (prev.z < NEAR) != (p.z < NEAR) {
                let t = (NEAR - prev.z) / (p.z - prev.z);
                let mut hit = prev + (p - prev) * t;
                hit.z = NEAR;
                pts[n] = self.view.screen(hit);
                n += 1;
            }
            if p.z >= NEAR {
                pts[n] = self.view.screen(p);
                n += 1;
            }
            prev = p;
        }
        for i in 2..n {
            self.f.tri(pts[0], pts[i - 1], pts[i], color);
        }
    }

    /// A line between two points in space, clipped to the near plane and the frame.
    pub fn stroke(&mut self, mut a: V, mut b: V, color: Color) {
        if a.z < NEAR && b.z < NEAR {
            return;
        }
        if a.z < NEAR {
            a = a + (b - a) * ((NEAR - a.z) / (b.z - a.z));
        }
        if b.z < NEAR {
            b = b + (a - b) * ((NEAR - b.z) / (a.z - b.z));
        }
        let (p, q) = (self.view.screen(a), self.view.screen(b));
        let (w, h) = (self.f.w, self.f.h);
        if (p.x < 0 && q.x < 0) || (p.x >= w && q.x >= w) || (p.y < 0 && q.y < 0) || (p.y >= h && q.y >= h) {
            return;
        }
        self.f.line(p, q, color);
    }

    /// Like `stroke` but a line that has an end behind the near plane is dropped: keeps thin objects connected when their
    /// projected width drops below one pixel.
    pub fn wire(&mut self, a: V, b: V, color: Color) {
        if a.z < NEAR || b.z < NEAR {
            return;
        }
        let (l, r) = (self.view.screen(a), self.view.screen(b));
        let (w, h) = (self.f.w, self.f.h);
        if (l.x < 0 && r.x < 0) || (l.y < 0 && r.y < 0) || (l.x >= w && r.x >= w) || (l.y >= h && r.y >= h) {
            return;
        }
        self.f.line(l, r, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_in_front_is_painted_and_one_behind_is_not() {
        let mut f = Frame::new(100, 80);
        let mut g = Gfx { f: &mut f, view: Projection { lens: 100.0, cx: 50, cy: 40 } };
        g.face(v(-1.0, -1.0, 5.0), v(1.0, -1.0, 5.0), v(1.0, 1.0, 5.0), v(-1.0, 1.0, 5.0), 7);
        assert_eq!(g.f.get(50, 40), Some(7));
        g.face(v(-1.0, -1.0, -5.0), v(1.0, -1.0, -5.0), v(1.0, 1.0, -5.0), v(-1.0, 1.0, -5.0), 9);
        assert!(!g.f.pixels().contains(&9));
    }

    #[test]
    fn a_face_that_crosses_the_near_plane_is_clipped_not_stretched() {
        let mut f = Frame::new(200, 100);
        let mut g = Gfx { f: &mut f, view: Projection { lens: 100.0, cx: 100, cy: 50 } };
        // a floor strip from behind the camera to far ahead
        g.face(v(-2.0, 1.0, -3.0), v(2.0, 1.0, -3.0), v(2.0, 1.0, 40.0), v(-2.0, 1.0, 40.0), 5);
        assert_eq!(g.f.get(100, 80), Some(5), "the near part of the floor is there");
        let n = g.f.pixels().iter().filter(|&&p| p == 5).count();
        assert!(n > 0 && n < 200 * 100, "{n}");
    }

    #[test]
    fn projection_centres_the_axis_and_scales_with_depth() {
        let p = Projection { lens: 100.0, cx: 160, cy: 85 };
        assert_eq!(p.screen(v(0.0, 0.0, 10.0)), P { x: 160, y: 85 });
        assert_eq!(p.screen(v(1.0, 0.0, 10.0)), P { x: 170, y: 85 });
        assert_eq!(p.screen(v(1.0, 0.0, 20.0)), P { x: 165, y: 85 });
        assert_eq!(nearest(1.5), 2);
        assert_eq!(nearest(-1.5), -2);
        assert_eq!(nearest(0.49), 0);
    }

    #[test]
    fn vector_helpers() {
        let c = cross(v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0));
        assert_eq!(c, v(0.0, 0.0, 1.0));
        assert!((dot3(unit(v(3.0, 4.0, 0.0)), v(1.0, 0.0, 0.0)) - 0.6).abs() < 1e-6);
    }
}
