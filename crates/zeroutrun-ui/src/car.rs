// SPDX-License-Identifier: MIT
//! The cars, seen from behind and above: a low wedge with a canopy, four octagonal tyres, tail lights and a small wing.
//! Rivals far away are drawn as a few flat shapes. After the car of Sunset Rush (MIT, gogoag), lowest level of detail.

use crate::frame::{rgb, Color};
use crate::gfx::{dot3, Gfx, AQUA, INK, PINK, SNOW, V};
use crate::pose::Body;

#[derive(Clone, Copy)]
struct Paint {
    edge: Color,
    sun: Color,
    body: Color,
    shade: Color,
    dark: Color,
}

const fn paint(edge: u32, sun: u32, body: u32, shade: u32, dark: u32) -> Paint {
    Paint { edge: rgb(edge), sun: rgb(sun), body: rgb(body), shade: rgb(shade), dark: rgb(dark) }
}

const PAINTS: [Paint; 6] = [
    paint(0xffefbc, 0xff7749, 0xff2341, 0xb30e48, 0x610f40),
    paint(0xeaffff, 0x72ffff, 0x1ad3ed, 0x137db6, 0x153575),
    paint(0xfffecd, 0xffdf58, 0xffa91c, 0xdf552c, 0x8d2244),
    paint(0xffc6fb, 0xff8ef7, 0xd854f2, 0x8022ae, 0x461c74),
    paint(0xf5ffb0, 0xd7ff6e, 0x8edb32, 0x258954, 0x164764),
    Paint { edge: 0xffff, sun: rgb(0xeee6fe), body: rgb(0xc0d5fd), shade: rgb(0x768ad5), dark: rgb(0x453e8b) },
];

/// The names of the liveries, in the order of the garage.
pub const PAINT_NAMES: [&str; 6] = ["EMBER", "LAGOON", "MANGO", "ORCHID", "LIME", "FROST"];
/// A colour of each livery for the garage swatch.
pub const PAINT_SWATCH: [Color; 6] = [PINK, AQUA, crate::gfx::GOLD, rgb(0xe370ff), rgb(0xa8ff38), SNOW];

const RUBBER: Color = rgb(0x100c22);
const GLASS: Color = rgb(0x18224e);
const CHROME: Color = rgb(0xbbb3d3);

struct Profile {
    z: f32,
    half: f32,
    shoulder: f32,
    belt: f32,
}

const SHELL: [Profile; 6] = [
    Profile { z: 2.03, half: 0.89, shoulder: 0.45, belt: 0.37 },
    Profile { z: 1.36, half: 1.04, shoulder: 0.71, belt: 0.56 },
    Profile { z: 0.63, half: 0.99, shoulder: 0.78, belt: 0.60 },
    Profile { z: -0.58, half: 1.00, shoulder: 0.83, belt: 0.64 },
    Profile { z: -1.31, half: 1.10, shoulder: 0.87, belt: 0.68 },
    Profile { z: -1.92, half: 1.03, shoulder: 0.81, belt: 0.66 },
];

/// What changes from one car to the next.
#[derive(Clone, Copy, Debug, Default)]
pub struct Look {
    /// The car of the player: always the full model, with its own livery.
    pub player: bool,
    /// Livery index of the car. For a rival the one of the player is swapped with the first so that all six stay distinct.
    pub livery: usize,
    pub tunnel: bool,
    pub braking: bool,
    /// The boost flames, with a counter that makes them flicker.
    pub flames: Option<u32>,
}

/// The livery a rival wears, given the one the player chose.
pub fn rival_livery(index: usize, chosen: usize) -> usize {
    let paint = index + 1;
    if paint == chosen {
        0
    } else {
        paint
    }
}

/// A wheel: an octagonal tyre with an inset sidewall and a hub.
fn wheel(g: &mut Gfx, f: &Body, side: f32, axle: f32, visible: bool) {
    const H: f32 = std::f32::consts::FRAC_1_SQRT_2;
    const CIRCLE: [f32; 9] = [0.0, H, 1.0, H, 0.0, -H, -1.0, -H, 0.0];
    let hub = f.at(side * 1.09, 0.34, axle);
    let inner = f.right * (-0.31 * side);
    let mut ring = [V::default(); 9];
    ring[0] = hub + f.forward * 0.34;
    for i in 1..=8 {
        let radial = f.up * CIRCLE[i] + f.forward * CIRCLE[(i + 2) & 7];
        ring[i] = hub + radial * 0.34;
        if i >= 5 {
            g.face(ring[i - 1], ring[i], ring[i] + inner, ring[i - 1] + inner, RUBBER);
        }
    }
    if !visible {
        return;
    }
    for i in 0..8 {
        let (a, b) = (ring[i] - hub, ring[i + 1] - hub);
        g.face(ring[i], ring[i + 1], hub + b * 0.62, hub + a * 0.62, RUBBER);
        let rim = if i & 1 == 1 { CHROME } else { rgb(0x686589) };
        g.facet(hub, hub + a * 0.62, hub + b * 0.62, rim);
    }
    let (r, u) = (f.forward * 0.081, f.up * 0.081);
    g.face(hub - r - u, hub + r - u, hub + r + u, hub - r + u, INK);
}

/// A rival far away: a rear view in a few flat shapes.
fn distant(g: &mut Gfx, f: &Body, p: Paint) {
    let at = |x: f32, y: f32, z: f32| f.at(x, y, z);
    g.face(at(-1.04, 0.0, -1.9), at(1.04, 0.0, -1.9), at(1.04, 0.78, -1.9), at(-1.04, 0.78, -1.9), RUBBER);
    for s in [-1.0f32, 1.0] {
        g.face(at(s, 0.0, -1.9), at(s, 0.72, -1.9), at(s, 0.7, 1.9), at(s, 0.0, 1.9), p.shade);
    }
    g.face(at(-1.06, 0.26, -1.94), at(1.06, 0.26, -1.94), at(1.06, 0.84, -1.94), at(-1.06, 0.84, -1.94), p.body);
    g.face(at(-1.02, 0.84, -1.94), at(1.02, 0.84, -1.94), at(0.73, 1.32, 0.5), at(-0.73, 1.32, 0.5), p.sun);
    g.face(at(-0.84, 0.86, -1.42), at(0.84, 0.86, -1.42), at(0.65, 1.26, -0.45), at(-0.65, 1.26, -0.45), GLASS);
    if f.pos.z < 38.0 {
        g.face(at(-0.88, 0.44, -1.95), at(0.88, 0.44, -1.95), at(0.88, 0.65, -1.95), at(-0.88, 0.65, -1.95), INK);
        for i in [-1.0f32, 1.0] {
            g.face(at(0.52 * i, 0.49, -1.96), at(0.88 * i, 0.49, -1.96), at(0.88 * i, 0.65, -1.96), at(0.52 * i, 0.65, -1.96), PINK);
        }
    }
}

pub fn draw(g: &mut Gfx, f: &Body, look: Look) {
    if f.pos.z < 1.45 || f.pos.x.abs() > f.pos.z * 1.15 + 3.5 {
        return;
    }
    let mut p = PAINTS[look.livery % PAINTS.len()];
    if look.tunnel {
        p.sun = p.body;
        p.body = p.shade;
        p.shade = p.dark;
        p.edge = AQUA;
    }
    let at = |x: f32, y: f32, z: f32| f.at(x, y, z);
    // The contact shadow, on the road plane.
    g.face(at(-1.41, 0.01, -2.12), at(1.13, 0.01, -2.12), at(1.14, 0.01, 1.66), at(-1.69, 0.01, 1.66), rgb(0x2c2147));
    g.face(at(-1.05, 0.02, -1.95), at(1.06, 0.02, -1.95), at(1.1, 0.02, 1.63), at(-1.11, 0.02, 1.63), INK);
    if !look.player && f.pos.z > 19.0 {
        distant(g, f, p);
        return;
    }

    let eye = -dot3(f.pos, f.right);
    let side = if eye > 0.0 { 1.0f32 } else { -1.0 };
    // Build the shoulders, rocker panels and deck from successive cross sections.
    for i in 0..5 {
        let (a, b) = (&SHELL[i], &SHELL[i + 1]);
        for j in [-1.0f32, 1.0] {
            let s = side * j;
            let (a0, b0) = (at(s * a.half, 0.145, a.z), at(s * b.half, 0.145, b.z));
            let (a1, b1) = (at(s * a.half, a.belt, a.z), at(s * b.half, b.belt, b.z));
            let (a2, b2) = (at(s * (a.half - 0.095), a.shoulder, a.z), at(s * (b.half - 0.095), b.shoulder, b.z));
            g.face(a0, b0, b1, a1, if i == 2 { p.shade } else { p.body });
            g.face(a1, b1, b2, a2, if s > 0.0 { p.sun } else { p.body });
        }
        g.face(
            at(0.095 - a.half, a.shoulder, a.z),
            at(a.half - 0.095, a.shoulder, a.z),
            at(b.half - 0.095, b.shoulder, b.z),
            at(0.095 - b.half, b.shoulder, b.z),
            p.sun,
        );
    }

    // Canopy, sloping windscreen, side glass and roof.
    g.face(at(-0.87, 0.79, 0.95), at(0.87, 0.79, 0.95), at(0.69, 1.32, 0.27), at(-0.69, 1.32, 0.27), GLASS);
    for i in [-1.0f32, 1.0] {
        let s = side * i;
        g.face(at(0.87 * s, 0.79, 0.95), at(0.69 * s, 1.32, 0.27), at(0.71 * s, 1.34, -0.62), at(0.87 * s, 0.85, -1.53), p.body);
        g.face(at(0.85 * s, 0.84, 0.80), at(0.705 * s, 1.26, 0.22), at(0.72 * s, 1.26, -0.55), at(0.86 * s, 0.86, -1.23), GLASS);
        g.face(at(0.83 * s, 0.81, 0.58), at(1.17 * s, 0.84, 0.51), at(1.16 * s, 0.97, 0.49), at(0.98 * s, 0.97, 0.53), p.body);
    }
    g.face(at(-0.69, 1.32, 0.27), at(0.69, 1.32, 0.27), at(0.71, 1.34, -0.62), at(-0.71, 1.34, -0.62), p.edge);
    g.face(at(-0.67, 1.33, 0.18), at(0.67, 1.33, 0.18), at(0.7, 1.35, -0.61), at(-0.7, 1.35, -0.61), p.body);
    g.face(at(-0.71, 1.34, -0.62), at(0.71, 1.34, -0.62), at(0.91, 0.84, -1.59), at(-0.91, 0.84, -1.59), p.sun);
    let window = |x: f32, t: f32| at(x, 1.30 - 0.43 * t, -0.69 - 0.82 * t);
    g.face(window(-0.67, 0.0), window(0.67, 0.0), window(0.81, 1.0), window(-0.81, 1.0), GLASS);
    let glint = (eye * 0.05).clamp(-0.18, 0.18);
    g.face(window(-0.35 + glint, 0.0), window(0.13 + glint, 0.0), window(-0.24 + glint, 1.0), window(-0.60 + glint, 1.0), rgb(0x885680));
    g.face(window(-0.65, 0.0), window(0.65, 0.0), window(0.65, 0.09), window(-0.65, 0.09), rgb(0x94b2ef));

    wheel(g, f, -side, -1.22, false);
    if eye.abs() > 0.93 {
        g.face(
            at(side * 1.01, 0.21, -0.85),
            at(side * 1.01, 0.52, -0.65),
            at(side * 1.01, 0.33, 0.72),
            at(side * 1.01, 0.21, 0.76),
            p.dark,
        );
        wheel(g, f, side, 1.32, true);
    }
    wheel(g, f, side, -1.22, eye.abs() > 0.93);

    // Tail fascia. All details have world dimensions and share the camera.
    let tail = |g: &mut Gfx, l: f32, y: f32, r: f32, top: f32, c: Color, z: f32| {
        g.face(f.at(l, y, z), f.at(r, y, z), f.at(r, top, z), f.at(l, top, z), c);
    };
    const Z: f32 = -1.93;
    tail(g, -1.01, 0.12, 1.01, 0.81, p.shade, Z);
    tail(g, -0.98, 0.09, 0.98, 0.17, INK, Z);
    tail(g, -1.05, 0.26, 1.05, 0.72, p.body, Z);
    tail(g, -1.01, 0.72, 1.01, 0.81, p.sun, Z);
    tail(g, -0.96, 0.41, 0.96, 0.71, RUBBER, Z);
    tail(g, -0.9, 0.10, 0.9, 0.22, RUBBER, Z);
    tail(g, -0.23, 0.26, 0.23, 0.47, INK, Z);
    tail(g, -0.18, 0.29, 0.18, 0.41, SNOW, Z);
    tail(g, -0.08, 0.32, 0.08, 0.36, p.dark, Z);
    for s in [-1.0f32, 1.0] {
        tail(g, 0.35 * s, 0.47, 0.9 * s, 0.65, if look.braking { SNOW } else { rgb(0xff2743) }, Z);
        tail(g, 0.35 * s, 0.60, 0.9 * s, 0.65, if look.braking { 0xffff } else { rgb(0xffac70) }, Z);
        tail(g, 0.61 * s, 0.49, 0.66 * s, 0.65, p.dark, Z);
        tail(g, 0.44 * s, 0.13, 0.70 * s, 0.25, CHROME, Z);
        tail(g, 0.49 * s, 0.13, 0.66 * s, 0.22, RUBBER, Z);
        if let Some(t) = look.flames {
            let len = 0.80 + ((t / 40 + (s as i32 * 5) as u32) % 7) as f32 * 0.061;
            g.facet(at(0.39 * s, 0.21, -1.95), at(0.78 * s, 0.21, -1.95), at(0.57 * s, 0.08, -1.95 - len), rgb(0x2cd8ff));
            g.facet(at(0.47 * s, 0.20, -1.96), at(0.69 * s, 0.20, -1.96), at(0.57 * s, 0.11, -1.95 - len * 0.65), SNOW);
        }
    }
    // Small wing with two end plates, deliberately below the window line.
    tail(g, -0.77, 0.77, -0.69, 0.98, INK, -1.81);
    tail(g, 0.69, 0.77, 0.77, 0.98, INK, -1.81);
    g.face(at(-1.08, 1.0, -1.63), at(1.08, 1.0, -1.63), at(1.08, 1.0, -1.93), at(-1.08, 1.0, -1.93), p.edge);
    tail(g, -1.08, 0.91, 1.08, 1.0, INK, Z);
    for s in [-1.0f32, 1.0] {
        g.face(at(1.08 * s, 0.89, -1.60), at(1.08 * s, 1.06, -1.60), at(1.08 * s, 1.05, -1.96), at(1.08 * s, 0.86, -1.96), p.shade);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Frame;
    use crate::gfx::{unit, v, Projection};

    fn body_at(z: f32, x: f32) -> Body {
        Body { pos: v(x, 2.0, z), right: v(1.0, 0.0, 0.0), up: v(0.0, -1.0, 0.0), forward: unit(v(0.0, 0.0, 1.0)) }
    }

    fn painted(z: f32, look: Look) -> usize {
        let mut f = Frame::new(320, 170);
        let mut g = Gfx { f: &mut f, view: Projection { lens: 177.0, cx: 160, cy: 55 } };
        draw(&mut g, &body_at(z, 0.0), look);
        f.pixels().iter().filter(|&&p| p != 0).count()
    }

    #[test]
    fn a_near_car_fills_more_of_the_frame_than_a_far_one() {
        let look = Look { player: true, ..Look::default() };
        let (near, far) = (painted(7.0, look), painted(30.0, look));
        assert!(near > far * 4 && far > 0, "near {near} far {far}");
    }

    #[test]
    fn a_car_behind_the_camera_or_far_to_the_side_is_skipped() {
        let look = Look::default();
        assert_eq!(painted(1.0, look), 0);
        let mut f = Frame::new(320, 170);
        let mut g = Gfx { f: &mut f, view: Projection { lens: 177.0, cx: 160, cy: 55 } };
        draw(&mut g, &body_at(10.0, 30.0), look);
        assert!(f.pixels().iter().all(|&p| p == 0));
    }

    #[test]
    fn the_liveries_of_the_rivals_never_repeat_the_one_the_player_chose() {
        for chosen in 0..6 {
            let mut seen: Vec<usize> = (0..5).map(|i| rival_livery(i, chosen)).collect();
            seen.push(chosen);
            seen.sort_unstable();
            seen.dedup();
            assert_eq!(seen.len(), 6, "chosen {chosen}");
        }
    }

    #[test]
    fn the_liveries_look_different() {
        let colours = |livery| {
            let mut f = Frame::new(320, 170);
            let mut g = Gfx { f: &mut f, view: Projection { lens: 177.0, cx: 160, cy: 55 } };
            draw(&mut g, &body_at(7.0, 0.0), Look { player: true, livery, ..Look::default() });
            f.pixels().to_vec()
        };
        assert_ne!(colours(0), colours(1));
        assert_ne!(colours(2), colours(3));
    }
}
