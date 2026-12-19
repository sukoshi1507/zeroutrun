// SPDX-License-Identifier: MIT
//! The road and what stands beside it, one section at a time: tarmac, kerbs, rails, the viaduct, the tunnel gallery, the
//! finish gate, palm trees, cliffs and signs. The Sunset Coast at its lowest level of detail, from Sunset Rush (MIT, gogoag).

use crate::frame::{rgb, Color};
use crate::gfx::{cross, unit, Gfx, AQUA, GOLD, INK, PINK, SNOW};
use crate::pose::{RoadEdge, Roadside};
use zeroutrun_core::track::{self, Track, HALF_ROAD};
use zeroutrun_core::Course;

const SURFACES: [Color; 8] =
    [rgb(0x38375a), rgb(0x423e62), rgb(0x514966), rgb(0x4c4366), rgb(0x605275), rgb(0x695878), rgb(0x8b6685), rgb(0x826484)];
const TREADS: [Color; 2] = [rgb(0x332f50), rgb(0x393659)];
const EDGE: Color = rgb(0x302e51);
const UNLIT: [Color; 4] = [rgb(0x30294e), rgb(0x282544), rgb(0x151631), rgb(0x252343)];
const SHOULDER_A: Color = rgb(0xe7916f);
const SHOULDER_B: Color = rgb(0xffad78);

fn pavement(dark: bool, far: usize, alt: usize) -> Color {
    if dark {
        UNLIT[alt]
    } else {
        SURFACES[far * 2 + alt]
    }
}

/// How the scenery treats the camera: nothing beyond `reach` metres gets its small details.
pub struct Detail {
    /// Draw the optional extras (palms, posts) closer than this, in metres.
    pub far_detail: f32,
}

/// The tarmac, its kerbs and the grass either side.
pub fn asphalt(g: &mut Gfx, s: &Roadside, id: usize, course: Course) {
    let dark = course.tunnel(id);
    let water = course.bridge(id);
    let alt = id & 1;
    let z = s.a.mid.z;
    let far = if z > 98.0 {
        3
    } else if z > 58.0 {
        2
    } else if z > 30.0 {
        1
    } else {
        0
    };
    if !water && !dark {
        let ground = if id & 2 != 0 { rgb(0x108878) } else { rgb(0x167968) };
        s.band(g, -4.2, -1.18, ground);
        s.band(g, 1.18, if id & 64 != 0 { 3.9 } else { 1.72 }, if id & 2 != 0 { rgb(0x1c9d87) } else { rgb(0x18917f) });
    }
    let verge = if dark {
        rgb(0x27254a)
    } else if water {
        rgb(0x817d9a)
    } else if id & 2 != 0 {
        SHOULDER_A
    } else {
        SHOULDER_B
    };
    let apron = if dark {
        1.58
    } else if water {
        1.44
    } else {
        1.26
    };
    s.band(g, -apron, -1.0, verge);
    s.band(g, 1.0, apron, verge);
    s.band(g, -1.0, 1.0, pavement(dark, far, alt));
    if z < 44.0 {
        // Longitudinal lanes worn into the pavement and tapered shadow edges.
        for side in [-1.0f32, 1.0] {
            s.band(g, 0.88 * side, 0.997 * side, if dark { UNLIT[2] } else { EDGE });
            s.band(g, 0.10 * side, 0.207 * side, if dark { UNLIT[3] } else { TREADS[alt] });
        }
    }
    for side in [-1.0f32, 1.0] {
        s.band(g, 0.994 * side, 1.098 * side, if alt == 1 { SNOW } else { PINK });
        s.band(g, 0.941 * side, 0.965 * side, if dark { AQUA } else { GOLD });
        if alt == 1 {
            s.band(g, 0.316 * side, 0.348 * side, if dark { rgb(0xbecefc) } else { SNOW });
        }
    }
    if id == 0 || id == track::COUNT - 1 {
        let (edge, to) = if id == 0 { (&s.a, &s.b) } else { (&s.b, &s.a) };
        for i in 0..16 {
            let x = -1.0 + i as f32 * 0.125;
            let (l, r) = (edge.on(x), edge.on(x + 0.125));
            g.face(l, r, r + (to.on(x + 0.125) - r) * 0.145, l + (to.on(x) - l) * 0.145, if (i + id) & 1 == 1 { INK } else { SNOW });
        }
    }
}

fn rail(g: &mut Gfx, s: &Roadside, side: f32, id: usize) {
    let e = 1.425 * side;
    s.wall(g, e, 0.0, 0.76, if id & 1 == 1 { rgb(0x3c3a5b) } else { rgb(0x5c5472) });
    s.wall(g, e, 0.54, 0.68, if id & 1 == 1 { rgb(0x40dce9) } else { rgb(0x7cfaf5) });
    s.band_at(g, e, 1.49 * side, rgb(0xe0c4ce), 0.76);
    s.crossbar(g, e - 0.017, e + 0.017, 0.0, 0.80, INK);
}

/// The viaduct: cables, two towers and a rail on each side.
pub fn viaduct(g: &mut Gfx, s: &Roadside, id: usize, course: Course) {
    let k = course.bridge_offset(id) - 4;
    let cable = |n: i32| -> f32 {
        if n < 0 {
            13.0 + 3.1 * n as f32
        } else if n > 16 {
            13.0 - (n - 16) as f32 * 1.125
        } else {
            let t = (n - 8) as f32;
            3.3 + 0.152 * t * t
        }
    };
    let tower = k == 0 || k == 16;
    let (sunbeam, steel, shade) = (rgb(0xff9157), rgb(0xcb3153), rgb(0x852751));
    if tower {
        // A single slanted strip of shade below each tower.
        g.face(s.a.on(-1.41), s.a.on(1.38), s.b.on(0.98), s.b.on(0.46), rgb(0x302650));
    }
    for side in [-1.0f32, 1.0] {
        let e = side * 1.47;
        let (a, b) = (cable(k), cable(k + 1));
        s.crossbar(g, e - 0.010, e + 0.010, 0.0, a, shade);
        g.wire(s.a.on(e), s.a.at(e, a), shade);
        g.face(s.a.at(e, a), s.b.at(e, b), s.b.at(e, b + 0.19), s.a.at(e, a + 0.19), steel);
        g.wire(s.a.at(e, a), s.b.at(e, b), steel);
        if tower {
            let (inner, outer) = (1.345 * side, 1.57 * side);
            let inset = (s.b.on(inner) - s.a.on(inner)) * 0.29;
            g.face(s.a.on(inner), s.a.on(inner) + inset, s.a.at(inner, 13.9) + inset, s.a.at(inner, 13.9), shade);
            s.crossbar(g, inner, outer, 0.0, 13.9, steel);
            s.crossbar(g, inner, inner + 0.035 * side, 0.0, 13.9, sunbeam);
            s.crossbar(g, inner, outer, 13.4, 0.28, SNOW);
            g.face(s.a.at(inner, 6.4), s.a.at(inner, 7.4), s.a.at(side * 0.72, 10.3), s.a.at(side * 0.51, 10.3), steel);
        }
        rail(g, s, side, id);
    }
    if tower {
        s.band_at(g, -1.35, 1.35, shade, 9.25);
        s.crossbar(g, -1.45, 1.45, 9.25, 1.1, steel);
        s.crossbar(g, -1.45, 1.45, 10.12, 0.23, sunbeam);
        s.crossbar(g, -1.43, 1.43, 12.6, 0.63, steel);
    }
}

/// The tunnel: stone walls, lit ribs, a roof and the portal at its mouth.
pub fn gallery(g: &mut Gfx, s: &Roadside, id: usize, course: Course) {
    let rib = id.is_multiple_of(3);
    let (stone, lit) = (rgb(0x34315e), rgb(0x706391));
    let lamp = if id % 6 < 3 { rgb(0x38edf3) } else { rgb(0xff4379) };
    for d in [-1.0f32, 1.0] {
        let w = 1.56 * d;
        s.wall(g, w, 0.0, 3.7, if rib { lit } else { stone });
        g.face(s.a.at(w, 3.7), s.b.at(w, 3.7), s.b.at(d, 6.25), s.a.at(d, 6.25), if rib { stone } else { rgb(0x201c43) });
        s.wall(g, w, 0.25, 0.6, lamp);
        if rib {
            s.wall(g, w, 2.92, 3.28, SNOW);
            s.crossbar(g, w, w - 0.028 * d, 0.0, 3.7, INK);
            s.band(g, 0.68 * d, 0.76 * d, rgb(0x43365b));
        }
    }
    s.band_at(g, -1.0, 1.0, if rib { rgb(0x34315e) } else { rgb(0x161032) }, 6.25);
    if rib {
        s.band_at(g, -0.78, -0.28, lamp, 6.235);
        s.band_at(g, 0.28, 0.78, lamp, 6.235);
    }
    if !course.tunnel(track::wrap(id as i32 - 1)) {
        s.crossbar(g, -2.2, 2.2, 6.25, 2.2, stone);
        s.crossbar(g, -2.25, 2.25, 8.3, 0.27, lit);
        s.crossbar(g, -1.0, 1.0, 6.25, 0.22, AQUA);
        for d in [-1.0f32, 1.0] {
            s.crossbar(g, 1.56 * d, 2.2 * d, 0.0, 6.3, stone);
            g.facet(s.a.at(d, 6.25), s.a.at(1.56 * d, 6.25), s.a.at(1.56 * d, 3.7), stone);
            s.crossbar(g, 1.56 * d, 1.62 * d, 0.0, 3.72, AQUA);
            g.face(s.a.at(d, 6.25), s.a.at(1.56 * d, 3.7), s.a.at(1.62 * d, 3.7), s.a.at(1.06 * d, 6.25), AQUA);
        }
    }
}

/// The gate over the start line.
pub fn finish_gate(g: &mut Gfx, s: &Roadside) {
    for i in [-1.0f32, 1.0] {
        let e = 1.43 * i;
        s.crossbar(g, e - 0.054, e + 0.054, 0.0, 6.2, INK);
        s.crossbar(g, e - 0.017, e + 0.017, 0.0, 6.2, PINK);
    }
    s.band_at(g, -1.46, 1.46, INK, 4.85);
    s.crossbar(g, -1.48, 1.48, 4.85, 1.55, INK);
    s.crossbar(g, -1.48, 1.48, 6.27, 0.13, PINK);
    for k in 0..28 {
        let x = -1.4 + k as f32 * 0.1;
        s.crossbar(g, x, x + 0.1, if k & 1 == 1 { 4.97 } else { 5.57 }, 0.60, SNOW);
    }
}

/// A palm tree. `up` is the way up in camera space.
fn palm(g: &mut Gfx, a: &RoadEdge, side: f32, id: usize, trim: bool) {
    let h = 4.4 + (id % 4) as f32 * 0.78;
    let (base, top) = (a.on(side), a.at(side + if side > 0.0 { 0.085 } else { -0.085 }, h));
    let trunk = a.across * 0.024;
    g.face(base - trunk, base + trunk, top + trunk * 0.43, top - trunk * 0.43, rgb(0x392345));
    g.face(base, base + trunk, top + trunk * 0.43, top, rgb(0x975166));
    g.wire(base, top, rgb(0x462541));
    let depth = unit(cross(a.up, a.across));
    const DX: [f32; 8] = [1.0, 0.71, 0.0, -0.71, -1.0, -0.71, 0.0, 0.71];
    let stride = if trim { 2 } else { 1 };
    for i in (0..8).step_by(stride) {
        let k = (i + id) & 7;
        let dir = a.across * (DX[k] / HALF_ROAD) + depth * DX[(k + 2) & 7];
        let mid = top + dir * (h * 0.28) + a.up * if k & 1 == 1 { 0.05 } else { 0.85 };
        let tip = top + dir * (h * 0.50) - a.up * if k & 1 == 1 { 1.80 } else { 0.35 };
        let edge = mid + cross(dir, a.up) * 0.64 - a.up * 0.49;
        g.facet(top, mid, edge, if k & 1 == 1 { rgb(0x17425a) } else { rgb(0x158477) });
        g.facet(mid, tip, edge, if k & 1 == 1 { rgb(0x122d47) } else { rgb(0x165e63) });
    }
}

/// The cliff over the tunnel and the headland before it.
fn cliff(g: &mut Gfx, s: &Roadside, id: usize) {
    let ridge = |i: usize| if i == 100 { 9.0 } else { 4.4 + ((i * i * 7 + 3 * i) % 13) as f32 * 0.54 };
    let k = id & 127;
    let (a, b) = (s.a.on(-1.49), s.b.on(-1.49));
    let (c, d) = (s.b.at(-2.35, ridge(k + 1)), s.a.at(-2.35, ridge(k)));
    g.facet(a, b, d, if id & 2 != 0 { rgb(0x81456a) } else { rgb(0x6b3d69) });
    g.facet(d, b, c, if id & 2 != 0 { rgb(0xb25a6e) } else { rgb(0x96526e) });
    if id % 3 == 1 {
        g.facet(a, d, s.a.at(-1.62, 3.4), rgb(0xde7768));
    }
}

/// The scenery of a section: cliffs, signs before the bends, posts and palm trees.
pub fn verge(g: &mut Gfx, s: &Roadside, id: usize, track: &Track, detail: &Detail) {
    let k = id & 127;
    if (75..100).contains(&k) {
        cliff(g, s, id);
    }
    if s.a.mid.z < 1.9 {
        return;
    }
    let turn = track.at(id as i32 + 1).bend;
    if id.is_multiple_of(3) && turn.abs() > if turn > 0.0 { 0.05 } else { 0.024 } {
        // a chevron on the outside of the bend
        let side = if turn > 0.0 { -1.0f32 } else { 1.0 };
        let e = side * 1.34;
        s.crossbar(g, e - 0.018, e + 0.018, 0.0, 0.62, INK);
        s.crossbar(g, e - 0.153, e + 0.153, 0.60, 1.49, INK);
        s.crossbar(g, e - 0.14, e + 0.14, 0.68, 1.33, GOLD);
        let vv = |x: f32, h: f32| s.a.at(e - x * side, h);
        g.face(vv(-0.10, 0.74), vv(-0.006, 0.74), vv(0.10, 1.34), vv(0.006, 1.34), INK);
        g.face(vv(0.006, 1.34), vv(0.10, 1.34), vv(-0.006, 1.96), vv(-0.10, 1.96), INK);
    }
    if id % 4 == 1 {
        for i in [-1.0f32, 1.0] {
            let e = i * 1.18;
            s.crossbar(g, e - 0.017, e + 0.017, 0.0, 0.8, SNOW);
            s.crossbar(g, e - 0.017, e + 0.017, 0.54, 0.26, PINK);
        }
    }
    let trim = s.a.mid.z > detail.far_detail;
    if id % 5 == 3 && !(75..100).contains(&k) {
        palm(g, &s.a, -1.68, id, trim);
    }
    if id % 6 == 4 {
        palm(g, &s.a, 1.63, id + 1, trim);
    }
}

/// The scenery of a section whose edges are `s`: dispatches to what the section is.
pub fn section(g: &mut Gfx, s: &Roadside, id: usize, track: &Track, detail: &Detail) {
    let course = track.course;
    asphalt(g, s, id, course);
    if course.bridge(id) {
        viaduct(g, s, id, course);
    } else if course.tunnel(id) {
        gallery(g, s, id, course);
    } else if id == 0 {
        verge(g, s, id, track, detail);
        finish_gate(g, s);
    } else {
        verge(g, s, id, track, detail);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tarmac_gets_lighter_with_distance() {
        let lum = |c: Color| u32::from(c >> 11) + u32::from((c >> 5) & 63) / 2 + u32::from(c & 31);
        assert!(lum(pavement(false, 3, 0)) > lum(pavement(false, 0, 0)));
    }
}
