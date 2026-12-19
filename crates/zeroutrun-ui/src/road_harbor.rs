// SPDX-License-Identifier: MIT
//! Neon Harbor beside the road: the quay, the warehouse shops on one side and the freight yard on the other, glass towers, the
//! neon beacons and the portal of the tunnels. Ported from Sunset Rush (MIT, gogoag), `harbor.cpp` and the beacon of `scene.cpp`,
//! as the original draws them at its SHADER level, without the lights and optics (lamps, flares, rain on the lens).

use crate::frame::{blend565, rgb, Color};
use crate::gfx::{cross, dot3, nearest, unit, Gfx, NEAR, SNOW, V};
use crate::pose::{RoadEdge, Roadside};
use zeroutrun_core::{limit, track::HALF_ROAD};

const CURB: f32 = 1.18;
const QUAY: f32 = 1.68;
const WALK: f32 = 0.16;
// Material colours of the harbour. They stay distinct from the tarmac's, which is how the original tells them apart.
const STEEL: Color = rgb(0x171939);
const NIGHT: Color = rgb(0x0c0f2a);
const BLUE: Color = rgb(0x39396c);
const MIST: Color = rgb(0x59558a);
const AMBER: Color = rgb(0xffb174);
const COPPER: Color = rgb(0xc86a65);
const FRAME: Color = rgb(0x161839);
const RIM: Color = rgb(0x676eb2);
const PINK_NEON: Color = rgb(0xff66ba);
const BLUE_NEON: Color = rgb(0x69f8ff);

/// A pane of lit glass with the glints of the street lamps behind it: a few slanted bright strips whose place depends on where
/// the eye is, so they slide as the car passes.
#[allow(clippy::too_many_arguments)]
fn glass(g: &mut Gfx, a: V, b: V, up: V, height: f32, station: f32, end: bool, warm: bool, apron: Option<&Roadside>) {
    let span = b - a;
    let u = unit(span - up * dot3(span, up));
    let normal = cross(u, up);
    let eye = limit(dot3(a, normal).abs(), 2.0, 48.0);
    let rise = up * height;
    let reach = dot3(span, u);
    let along = dot3(a, u);
    let at = |x: f32, y: f32| a + span * limit(x, 0.0, 1.0) + rise * y;
    g.face(a, b, b + rise, a + rise, if warm { rgb(0x774161) } else { rgb(0x245680) });
    let highlight = |g: &mut Gfx, i: usize, center: f32| {
        let delta = if i == 1 { 0.165 } else { -0.095 };
        let glow = if i == 1 { rgb(0x378db0) } else { rgb(0x92468a) };
        g.face(at(center - 0.12, 0.0), at(center + 0.12, 0.0), at(center + delta + 0.12, 1.0), at(center + delta - 0.12, 1.0), glow);
        if center > 0.0 && center < 1.0 {
            g.stroke(at(center, 0.16), at(center + delta, 0.98), if i == 1 { rgb(0x82e5ee) } else { rgb(0xfc8ec0) });
        }
        if let Some(apron) = apron {
            if center > 0.0 && center < 1.0 {
                // The glass highlight carried across the wet pavement: it narrows towards the curb.
                let tile = |side: f32, t: f32| {
                    let p = apron.a.at(side, WALK);
                    p + (apron.b.at(side, WALK) - p) * limit(t, 0.0, 1.0)
                };
                let (left, right) = (tile(-1.89, center - 0.15), tile(-1.89, center + 0.15));
                g.facet(left, right, tile(-1.22, center - 0.34), if i == 1 { rgb(0x416da0) } else { rgb(0x764580) });
                g.stroke(tile(-1.84, center), tile(-1.6, center - 0.095), if i == 1 { rgb(0x6ab6d8) } else { rgb(0xb15f9a) });
            }
        }
    };
    for i in 0..2usize {
        let ratio = limit((if i == 1 { 3.54 } else { 20.15 }) / eye, 0.0, 2.2);
        let range = reach * (1.0 + ratio);
        let spacing = if end { 11.0 } else { 20.0 };
        let start = station + along * ratio;
        let first = ((start - 0.25 * range) / spacing).ceil() as i32;
        let last = ((start + 1.25 * range) / spacing).floor() as i32;
        for j in first..=last {
            highlight(g, i, (j as f32 * spacing - start) / range);
        }
    }
    g.stroke(at(0.5, 0.0), at(0.5, 1.0), STEEL);
    g.stroke(at(0.0, 0.26), at(1.0, 0.26), BLUE);
}

/// A terrace of warehouse conversions. One bay is one five-metre section; long walls follow the quay, with a gable only at the
/// corner.
fn storefront(g: &mut Gfx, s: &Roadside, block: usize, bay: usize, close: bool) {
    let loft = block & 1 != 0;
    let warm = !block.is_multiple_of(3);
    let sign = if warm { AMBER } else { rgb(0x65f9fe) };
    let light = if warm { rgb(0xbd6870) } else { rgb(0x36849f) };
    let masonry = if loft { rgb(0x292454) } else { rgb(0x343062) };
    let h = (if loft { 8.4 } else { 4.6 }) + 0.35 * ((block >> 1) & 3) as f32;
    const X: f32 = -1.91;
    let station = (8 * block + bay) as f32 * 5.0;
    let a = |y: f32| s.a.at(X, y);
    let b = |y: f32| s.b.at(X, y);
    let trim = |g: &mut Gfx, y: f32, c: Color| g.stroke(a(y), b(y), c);
    s.wall(g, X, WALK, h, masonry);
    trim(g, h, rgb(0x6681c4));
    if loft {
        if close {
            glass(g, a(h - 3.96), b(h - 3.96), s.a.up, 2.83, station, false, false, None);
            trim(g, h - 4.08, NIGHT);
        } else {
            s.wall(g, X, h - 3.96, h - 1.13, if bay == 2 { STEEL } else { rgb(0x484689) });
        }
        if bay != 2 {
            trim(g, h - 1.14, light);
        }
    }
    if bay == 3 && !loft {
        s.wall(g, X, WALK, 2.9, STEEL);
        if close {
            for i in 0..4 {
                trim(g, 0.7 + i as f32 * 0.55, BLUE);
            }
        }
    } else {
        if close {
            glass(g, a(0.58), b(0.58), s.a.up, 2.05, station, false, warm && bay != 2, Some(s));
        } else {
            s.wall(g, X, 0.58, 2.63, if bay == 2 { rgb(0x335e84) } else { light });
        }
        trim(g, 2.55, sign);
    }
    g.stroke(a(WALK), a(h), STEEL);
    // Projecting glass awning with a lit lower lip.
    if close {
        s.band_at(g, X, -1.71, NIGHT, 3.08);
        g.stroke(s.a.at(-1.71, 3.08), s.b.at(-1.71, 3.08), sign);
        s.crossbar(g, X - 0.015, X + 0.044, WALK, 2.95, STEEL);
    } else {
        trim(g, 3.1, light);
    }
    if bay != 1 {
        return;
    }
    const END: f32 = -3.22;
    s.crossbar(g, END, X, WALK, h - WALK, STEEL);
    if !loft {
        let peak = s.a.at(-2.58, h + 1.85);
        g.facet(a(h), peak, s.a.at(END, h), masonry);
        g.stroke(peak, a(h), MIST);
        g.stroke(peak, s.a.at(END, h), MIST);
    } else {
        s.crossbar(g, -2.99, -2.41, h, 1.33, STEEL);
        g.stroke(s.a.at(-2.65, h + 1.3), s.a.at(-2.65, h + 2.7), STEEL);
        if close {
            glass(g, s.a.at(-3.11, h - 3.96), s.a.at(-2.0, h - 3.96), s.a.up, 2.83, -3.11 * HALF_ROAD, true, false, None);
            for i in [1, 3] {
                let pane = -3.11 + i as f32 * 0.278;
                s.crossbar(g, pane, pane + 0.031, h - 3.96, 2.83, NIGHT);
            }
        } else {
            s.crossbar(g, -3.11, -2.0, h - 3.96, 2.83, BLUE);
        }
        g.stroke(s.a.at(-3.11, h - 1.14), s.a.at(-2.0, h - 1.14), light);
    }
    if close {
        glass(g, s.a.at(-3.07, 0.5), s.a.at(-2.04, 0.5), s.a.up, 2.12, -3.07 * HALF_ROAD, true, warm, None);
    } else {
        s.crossbar(g, -3.07, -2.04, 0.5, 2.12, BLUE);
    }
    s.crossbar(g, -3.10, -2.02, 3.01, 0.42, light);
    g.stroke(s.a.at(-3.10, 3.41), s.a.at(-2.02, 3.41), sign);
    if close {
        s.crossbar(g, -2.39, -2.35, 0.52, 2.08, NIGHT);
        s.crossbar(g, -2.82, -2.78, 0.52, 2.08, NIGHT);
        // Backlit blade sign above the entrance.
        s.crossbar(g, -1.97, -1.78, 3.02, 2.13, NIGHT);
        s.crossbar(g, -1.948, -1.805, 3.17, 1.84, light);
        for i in 0..3 {
            let y = 3.54 + i as f32 * 0.53;
            g.stroke(s.a.at(-1.92, y), s.a.at(-1.83, y), sign);
        }
    }
}

/// Colour-blocked freight stacks. Corrugations and the door handles vanish first in the distance, leaving the steel corners.
fn cargo(g: &mut Gfx, s: &Roadside, id: usize, close: bool) {
    const BODY: [Color; 3] = [rgb(0x9a435c), rgb(0x396699), rgb(0x784385)];
    const SHADE: [Color; 3] = [rgb(0x572844), rgb(0x243c72), rgb(0x45265b)];
    const EDGE: [Color; 3] = [rgb(0xff836e), rgb(0x58bddc), rgb(0xc06bbc)];
    let levels = if id % 4 == 1 || id % 4 == 2 { 2 } else { 1 };
    for k in 0..levels {
        let p = (id / 2 + k) % 3;
        let x = 2.03 + 0.04 * (id % 3) as f32;
        let y = WALK + 2.45 * k as f32;
        let (a, b) = (s.a.at(x, y), s.b.at(x, y));
        s.wall(g, x, y, y + 2.45, SHADE[p]);
        if close {
            for j in 1..=5 {
                let rib = a + (b - a) * (j as f32 / 6.0);
                g.stroke(rib + s.a.up * 0.16, rib + s.a.up * 2.29, BODY[p]);
            }
        }
        g.stroke(a + s.a.up * 2.39, b + s.b.up * 2.39, EDGE[p]);
        s.crossbar(g, x, x + 0.392, y, 2.45, BODY[p]);
        g.stroke(a, a + s.a.up * 2.45, STEEL);
        g.stroke(a + s.a.up * 2.39, s.a.at(x + 0.39, y + 2.39), EDGE[p]);
        if close {
            g.stroke(s.a.at(x + 0.19, y), s.a.at(x + 0.19, y + 2.35), SHADE[p]);
            g.stroke(s.a.at(x + 0.14, y + 0.21), s.a.at(x + 0.14, y + 2.17), MIST);
            s.crossbar(g, x + 0.26, x + 0.36, y + 1.54, 0.33, AMBER);
        }
    }
}

/// A gantry crane with a level jib, whatever the banking of the road; the span stays out over the water.
fn gantry(g: &mut Gfx, e: &RoadEdge, close: bool) {
    const GIRDER: Color = rgb(0xa34864);
    const EDGE: Color = rgb(0xff875d);
    let root = e.at(2.83, WALK);
    let across = e.across - e.up * dot3(e.up, e.across);
    let v = |x: f32, y: f32| root + across * x + e.up * y;
    let beam = |g: &mut Gfx, l: f32, r: f32, base: f32, top: f32, c: Color| g.face(v(l, base), v(r, base), v(r, top), v(l, top), c);
    for i in [-1.0f32, 1.0] {
        let (a, b) = (i * 0.43, i * 0.20);
        g.face(v(a - 0.07, 0.0), v(a + 0.07, 0.0), v(b + 0.07, 9.0), v(b - 0.07, 9.0), GIRDER);
        g.stroke(v(a - 0.07, 0.0), v(b - 0.07, 9.0), COPPER);
        g.stroke(v(a, 0.0), v(-b, 9.0), GIRDER);
        g.stroke(v(b, 10.0), v(0.0, 14.3), EDGE);
    }
    g.stroke(v(0.0, 14.3), v(-0.71, 9.9), COPPER);
    g.stroke(v(0.0, 14.3), v(2.58, 9.9), COPPER);
    g.stroke(v(0.0, 14.3), v(1.15, 9.9), GIRDER);
    beam(g, -0.75, 2.66, 9.0, 9.92, GIRDER);
    g.stroke(v(-0.75, 9.92), v(2.66, 9.92), EDGE);
    beam(g, -0.76, -0.40, 8.4, 10.55, STEEL);
    beam(g, 0.17, 0.54, 7.1, 9.0, NIGHT);
    beam(g, 0.2, 0.51, 7.7, 8.7, AMBER);
    g.stroke(v(1.91, 9.0), v(1.91, 4.45), STEEL);
    g.stroke(v(2.12, 9.0), v(2.12, 4.45), STEEL);
    beam(g, 1.86, 2.17, 4.14, 4.68, COPPER);
    if close {
        for j in 0..8 {
            let a = 0.25 * j as f32 + 0.45;
            g.stroke(v(a, 9.02), v(a + 0.22, 9.89), STEEL);
        }
    }
}

/// The edge of the quay over the water: a low wall with a coloured stripe, little wavelets, mooring posts.
fn waterside(g: &mut Gfx, s: &Roadside, side: f32, id: usize, pier: bool, close: bool) {
    let x = QUAY * side;
    let stripe = if side < 0.0 { rgb(0x4bacce) } else { rgb(0xbe528e) };
    if !pier && close {
        // Reflections on the inlet break up in little horizontal wavelets.
        let (a, b) = (s.a.at(side * 2.58, -0.98), s.b.at(side * 2.58, -0.98));
        for j in 0..4u32 {
            let seed = (id as u32 * 4 + j).wrapping_mul(0x9e37_79b9);
            let q = a + (b - a) * (0.25 * j as f32);
            if q.z < 4.0 {
                continue;
            }
            let p = g.view.screen(q);
            let w = nearest(limit(g.view.lens / q.z, 1.0, 8.0));
            let l = p.x + (seed >> 28) as i32 - 7;
            g.f.span(p.y, l - w, l + w, if j == 1 { stripe } else { MIST });
        }
    }
    s.wall(g, x, WALK, 0.57, STEEL);
    g.stroke(s.a.at(x, 0.99), s.b.at(x, 0.99), stripe);
    g.stroke(s.a.at(x, 0.48), s.a.at(x, 1.0), MIST);
    if !close {
        return;
    }
    g.stroke(s.a.at(x, 0.57), s.b.at(x, 0.57), BLUE);
    if !pier && id & 1 == 1 {
        let p = side * 2.14;
        s.crossbar(g, p - 0.045, p + 0.045, -1.8, 3.02, NIGHT);
        s.crossbar(g, p - 0.046, p + 0.046, 0.91, 0.17, COPPER);
    }
}

/// The lit part of each bay mirrored along the wet pavement, narrowing away from the glass.
fn wet_paving(g: &mut Gfx, s: &Roadside, side: f32, id: usize, shops: bool) {
    let left = side < 0.0;
    let tint = if shops {
        rgb(0x52508a)
    } else if left {
        rgb(0x2c6282)
    } else {
        rgb(0x703e79)
    };
    let outer = side * if shops { 1.88 } else { 1.65 };
    let (mut a, mut b) = (s.a.at(outer, WALK), s.b.at(outer, WALK));
    let (mut c, mut d) = (s.a.at(1.21 * side, WALK), s.b.at(1.21 * side, WALK));
    if id & 3 == 3 {
        std::mem::swap(&mut a, &mut b);
        std::mem::swap(&mut c, &mut d);
    }
    let u = (b - a) * if shops { 0.91 } else { 0.48 };
    let v = (d - c) * if shops { 0.73 } else { 0.24 };
    g.face(a, a + u, c + v, c, tint);
    g.stroke(
        a + u * 0.24,
        c + v * 0.32,
        if shops {
            rgb(0x846091)
        } else if left {
            rgb(0x5eacbe)
        } else {
            rgb(0xb96399)
        },
    );
    g.stroke(a + u * 0.36, c + v * 0.46, tint);
}

/// The quay: kerb and wet paving, then a row of shops on the left and a freight yard or open water on the right.
pub fn roadside(g: &mut Gfx, s: &Roadside, id: usize) {
    let bay = id & 7;
    let cell = id & 31;
    let shops = (1..=3).contains(&bay);
    let yard = (8..=21).contains(&cell) || (26..=28).contains(&cell);
    let close = s.a.mid.z < 40.0;
    for side in [-1.0f32, 1.0] {
        let x = CURB * side;
        let pier = if side < 0.0 { shops } else { yard };
        let edge = (if pier { 3.35 } else { QUAY }) * side;
        // Continuous kerb and rain-slick paving below both rows of lamps.
        s.band_at(g, x, edge, if id & 2 != 0 { rgb(0x333358) } else { rgb(0x343760) }, WALK);
        if close {
            s.wall(g, x, 0.0, WALK, NIGHT);
            if s.a.mid.z >= 2.0 && ((side < 0.0 && shops) || id & 3 == 0 || id & 3 == 3) {
                wet_paving(g, s, side, id, side < 0.0 && shops);
            }
            g.stroke(s.a.at(x, WALK), s.b.at(x, WALK), if side < 0.0 { rgb(0x5e93b7) } else { rgb(0x9c5f99) });
        }
        if s.a.mid.z < 2.0 {
            continue;
        }
        if side < 0.0 && shops {
            storefront(g, s, id >> 3, bay, close);
        } else {
            if side > 0.0 && yard {
                if cell <= 11 || cell == 20 || cell == 21 || cell >= 26 {
                    cargo(g, s, id, close);
                }
                if cell == 17 {
                    gantry(g, &s.a, close);
                }
            }
            waterside(g, s, side, id, pier, close);
        }
    }
}

/// A strip of virtual skyline reflected in a glass wall. The reflected buildings slide across the floor bands as the eye passes.
struct Wall {
    a: V,
    tangent: V,
    rise: V,
    w: f32,
}

impl Wall {
    fn p(&self, u: f32, v: f32) -> V {
        self.a + self.tangent * (u * self.w) + self.rise * v
    }

    fn panel(&self, g: &mut Gfx, l: f32, r: f32, y: f32, top: f32, c: Color) {
        g.face(self.p(l, y), self.p(r, y), self.p(r, top), self.p(l, top), c);
    }

    fn bar(&self, g: &mut Gfx, l: f32, r: f32, v: f32, c: Color) {
        g.stroke(self.p(l, v), self.p(r, v), c);
    }
}

#[allow(clippy::too_many_arguments)]
fn facade(g: &mut Gfx, a: V, tangent: V, up: V, w: f32, floors: i32, seed: i32, front: bool, rose: bool) {
    let b = a + tangent * w;
    if a.z < NEAR && b.z < NEAR {
        return;
    }
    if a.z >= NEAR && b.z >= NEAR {
        let (l, r) = (g.view.screen(a).x, g.view.screen(b).x);
        let width = g.f.w;
        if (l < -6 && r < -6) || (l >= width + 6 && r >= width + 6) || (l - r).abs() < 1 {
            return;
        }
    }
    let wall = Wall { a, tangent, rise: up * (3.15 * floors as f32), w };
    let edge = if rose { PINK_NEON } else { BLUE_NEON };
    let sky = if front { rgb(0x323465) } else { rgb(0x375482) };
    let tint = if front { rgb(0x25254c) } else { rgb(0x293866) };
    let stripe = if front { rgb(0x12152f) } else { rgb(0x191f44) };
    let depth = (a.z + b.z) * 0.5;
    let close = depth < 77.0;
    wall.panel(g, 0.0, 1.0, 0.0, 1.0, sky);
    wall.panel(g, 0.0, 1.0, 0.0, 0.67, tint);
    if close || depth < 108.0 {
        // A parallel image plane 17 m behind the facade: the ray through a wall coordinate u reaches u+(u+eyeAlong)*D/eyeNormal.
        let normal = dot3(a, cross(tangent, up)).abs();
        let ratio = limit(17.0 / limit(normal, 4.0, 160.0), 0.1, 1.55);
        let start = dot3(a, tangent) * ratio + seed as f32 * 3.27;
        let span = w * (1.0 + ratio);
        let inv = 1.0 / span;
        let first = (start / 9.0).floor() as i32;
        let last = ((start + span) / 9.0).floor() as i32;
        for i in first..=last {
            let n = ((i + seed) as u32).wrapping_mul(2_654_435_761);
            let base = (i * 9) as f32 - start;
            let base = base * inv;
            let u = |x: f32| limit(base + x * inv, 0.0, 1.0);
            let top = 0.48 + (n >> 29) as f32 * 0.059;
            let warm = (n >> 28) & 1 == 1;
            let neon = if warm { PINK_NEON } else { BLUE_NEON };
            if u(7.8) <= 0.0 || u(0.4) >= 1.0 {
                continue;
            }
            let reflected = if warm { rgb(0x673868) } else { rgb(0x245788) };
            let glow = blend565(reflected, neon, 11);
            wall.panel(g, u(0.4), u(7.8), 0.0, top, reflected);
            if close {
                wall.panel(g, u(3.7), u(6.7), 0.04, top, glow);
                wall.bar(g, u(0.4), u(7.8), top, glow);
            }
            if u(5.25) > 0.0 && u(5.25) < 1.0 {
                g.stroke(wall.p(u(5.25), 0.14), wall.p(u(5.25), top), neon);
            }
        }
    }
    if close {
        // Sky glare at a shallower virtual depth catches adjacent panes.
        let start = dot3(a, tangent);
        let phase = (start * 0.35 + seed as f32) * 0.0625;
        let glint = (phase - phase.floor()) * 1.58 - 0.47;
        let gl = |d: f32, v: f32| wall.p(limit(glint + d, 0.0, 1.0), v);
        g.face(gl(0.0, 0.0), gl(0.09, 0.0), gl(0.48, 1.0), gl(0.39, 1.0), if rose { rgb(0xae66a0) } else { rgb(0x5daac5) });
        for i in 1..5 {
            g.stroke(wall.p(i as f32 * 0.2, 0.0), wall.p(i as f32 * 0.2, 1.0), tint);
        }
    }
    // Opaque spandrels and warm interiors stay anchored to the building.
    for j in 1..floors {
        let y = j as f32 / floors as f32;
        if close {
            wall.panel(g, 0.0, 1.0, y - 0.22 / floors as f32, y, stripe);
        }
        wall.bar(g, 0.0, 1.0, y, stripe);
        let n = ((seed * 17 + j * 3 + i32::from(front)) as u32).wrapping_mul(0x9e37_79b9);
        if n & 4 != 0 {
            let x = (n >> 30) as f32 * 0.2 + 0.024;
            let v = y + 0.32 / floors as f32;
            wall.bar(g, x, x + if n & 8 != 0 { 0.34 } else { 0.15 }, v, if n & 16 != 0 { rgb(0xffbf86) } else { rgb(0x9daafa) });
        }
    }
    g.stroke(a, a + wall.rise, FRAME);
    g.stroke(b, b + wall.rise, FRAME);
    wall.bar(g, 0.0, 1.0, 0.96, FRAME);
    wall.bar(g, 0.0, 1.0, 1.0, if front { edge } else { RIM });
    if close {
        wall.bar(g, 0.0, 1.0, 0.93, if front { RIM } else { edge });
        g.stroke(wall.p(0.028, 0.05), wall.p(0.028, 0.97), if front { RIM } else { edge });
    }
}

/// The glass towers across the water; the two banks are staggered to leave sight lines.
pub fn glass_towers(g: &mut Gfx, s: &Roadside, id: usize) {
    let k = id & 31;
    if !matches!(k, 0 | 8 | 13 | 20 | 26) {
        return;
    }
    let block = id >> 5;
    let right = k == 13 || k == 26 || (k == 0 && block & 1 == 1);
    let sign = if right { 1.0f32 } else { -1.0 };
    let up = s.a.up;
    let lateral = unit(s.a.across - up * dot3(s.a.across, up));
    let along = cross(up, lateral);
    let foot = s.a.mid + lateral * (sign * if right { 24.0 } else { 20.6 }) - up * 1.35;
    if foot.z < 4.0 || foot.z > 136.0 || foot.x.abs() > foot.z * 1.34 + 15.0 {
        return;
    }
    let seed = ((id * 7 + block * 3) % 19) as i32;
    let floors = 5 + seed % 4;
    let rose = right != (block & 2 != 0);
    let depth = 11.0 + (seed % 3) as f32 * 2.0;
    let w = 10.0 + (seed & 3) as f32;
    let near_corner = foot - along * depth;
    let out = lateral * sign;
    if dot3(foot, out) > 0.0 {
        facade(g, near_corner, along, up, depth, floors, seed, false, rose);
    }
    if dot3(near_corner, along) > 0.0 {
        facade(g, near_corner, out, up, w, floors, seed, true, rose);
    }
    if seed & 1 == 1 {
        let top = near_corner + up * (3.15 * floors as f32);
        let mast = top + out * (w * 0.72);
        let (l, r) = (top + out * (w * 0.25), mast);
        g.face(l, r, r + up * 1.7, l + up * 1.7, FRAME);
        g.stroke(mast, mast + up * 3.8, RIM);
        g.stroke(mast + up * 3.8, mast + up * 4.17, PINK_NEON);
    }
}

/// The mouth of a tunnel on the waterfront: two towers and a glazed skywalk between them.
pub fn portal(g: &mut Gfx, e: &RoadEdge) {
    if e.mid.z < 1.0 {
        return;
    }
    let right = unit(e.across - e.up * dot3(e.across, e.up));
    let origin = e.mid - e.up * 1.6;
    for d in [-1i32, 1] {
        let out = right * d as f32;
        facade(g, origin + out * 12.7, out, e.up, 12.0, if d < 0 { 6 } else { 5 }, d + 7, true, d > 0);
    }
    let at = |x: f32, y: f32| e.at(x, y);
    g.face(at(-2.22, 8.5), at(2.22, 8.5), at(2.22, 11.0), at(-2.22, 11.0), FRAME);
    for i in -6..6i32 {
        let x = i as f32 * 0.355;
        let c = if i < 0 {
            if i & 1 != 0 {
                rgb(0x4285b1)
            } else {
                rgb(0x30547c)
            }
        } else if i & 1 != 0 {
            rgb(0x854678)
        } else {
            rgb(0xb5538d)
        };
        g.face(at(x, 8.76), at(x + 0.32, 8.76), at(x + 0.32, 10.57), at(x, 10.57), c);
    }
    g.stroke(at(-2.22, 11.0), at(0.0, 11.0), BLUE_NEON);
    g.stroke(at(0.0, 11.0), at(2.22, 11.0), PINK_NEON);
}

/// A neon street lamp on a post at the edge of the road, cyan on the left and pink on the right, with a small glow.
pub fn beacon(g: &mut Gfx, s: &Roadside, side: f32) {
    let e = 1.34 * side;
    let height = 5.4;
    let lit = if side < 0.0 { rgb(0x58fdff) } else { rgb(0xff58b2) };
    let post = rgb(0x191836);
    s.crossbar(g, e - 0.021, e + 0.021, 0.0, height, post);
    s.crossbar(g, e, e - 0.012 * side, 0.63, height - 0.72, lit);
    let a = s.a.at(e, height - 0.81);
    let b = s.a.at(0.99 * side, height);
    g.face(a, b, b + s.a.up * 0.15, a + s.a.up * 0.15, post);
    g.wire(a, b, post);
    s.crossbar(g, side * 0.65, side * 1.01, height - 0.14, 0.36, post);
    s.crossbar(g, side * 0.67, side * 0.99, height - 0.14, 0.18, lit);
    let light = s.a.at(0.83 * side, height - 0.04);
    g.wire(light - s.a.across * 0.075, light + s.a.across * 0.075, SNOW);
    if light.z > 4.0 {
        // A soft glow of a few pixels around the lamp, then its white core.
        let p = g.view.screen(light);
        let r = nearest(limit(72.0 / light.z, 1.0, 7.0));
        let (w, h) = (g.f.w, g.f.h);
        for k in -r..=r {
            let y = p.y + k;
            if y < 0 || y >= h {
                continue;
            }
            for x in -2 * r..=2 * r {
                let px = p.x + x;
                if px < 0 || px >= w {
                    continue;
                }
                let d = x.abs() + k.abs() * 2;
                if d >= 2 * r {
                    continue;
                }
                let at = (y * w + px) as usize;
                let px = g.f.pixels_mut();
                px[at] = blend565(px[at], lit, 15 - 7 * d / r);
            }
        }
        g.f.dot(p.x, p.y, 0xffff);
    }
}
