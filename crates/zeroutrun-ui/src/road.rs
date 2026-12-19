// SPDX-License-Identifier: MIT
//! The road and what stands beside it, one section at a time: tarmac, kerbs, rails, the viaduct, the tunnel gallery, the
//! finish gate, palm trees, cliffs and signs. The Sunset Coast at its lowest level of detail, from Sunset Rush (MIT, gogoag);
//! Neon Harbor and Alpine Pass are the original's SHADER geometry (see `road_harbor` and `road_alpine`) without its light effects.

use crate::frame::{rgb, Color};
use crate::gfx::{cross, unit, Gfx, AQUA, GOLD, INK, PINK, SNOW};
use crate::pose::{RoadEdge, Roadside};
use crate::{road_alpine, road_harbor};
use zeroutrun_core::track::{self, Track, HALF_ROAD};
use zeroutrun_core::Course;

/// The tarmac of each circuit (coast, harbour, pass) from the nearest pair of sections to the farthest, light and dark stripe.
const SURFACES: [[Color; 8]; 4] = [
    [rgb(0x38375a), rgb(0x423e62), rgb(0x514966), rgb(0x4c4366), rgb(0x605275), rgb(0x695878), rgb(0x8b6685), rgb(0x826484)],
    [rgb(0x1d1b43), rgb(0x24214b), rgb(0x30295b), rgb(0x332b62), rgb(0x403669), rgb(0x483773), rgb(0x624783), rgb(0x624680)],
    [rgb(0x415474), rgb(0x4b5f7a), rgb(0x587292), rgb(0x5b7190), rgb(0x6984a2), rgb(0x6682a2), rgb(0x849fba), rgb(0x819db7)],
    // the ring: its deck is drawn by `road_orbit`, which has its own table; this one keeps the lookups total
    [rgb(0x172943), rgb(0x1e324e), rgb(0x253d60), rgb(0x2a4164), rgb(0x48618a), rgb(0x39597f), rgb(0x506689), rgb(0x59739b)],
];
const TREADS: [[Color; 2]; 4] =
    [[rgb(0x332f50), rgb(0x393659)], [rgb(0x161638), rgb(0x211e48)], [rgb(0x364863), rgb(0x405472)], [rgb(0x16213e), rgb(0x142c47)]];
const EDGES: [Color; 4] = [rgb(0x302e51), rgb(0x11112f), rgb(0x35405a), rgb(0x0c1933)];
const UNLIT: [Color; 4] = [rgb(0x30294e), rgb(0x282544), rgb(0x151631), rgb(0x252343)];
const SHOULDER_A: Color = rgb(0xe7916f);
const SHOULDER_B: Color = rgb(0xffad78);

fn pavement(course: Course, dark: bool, far: usize, alt: usize) -> Color {
    if dark {
        UNLIT[alt]
    } else {
        SURFACES[course.index()][far * 2 + alt]
    }
}

/// How the scenery treats the camera: nothing beyond `reach` metres gets its small details.
pub struct Detail {
    /// Draw the optional extras (palms, posts) closer than this, in metres.
    pub far_detail: f32,
    /// The time of the animated scenery (the pulse of the pads of the ring), in milliseconds.
    pub time_ms: u32,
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
    let ci = course.index();
    if !water && !dark {
        match course {
            Course::Coast | Course::Orbit => {
                let ground = if id & 2 != 0 { rgb(0x108878) } else { rgb(0x167968) };
                s.band(g, -4.2, -1.18, ground);
                s.band(g, 1.18, if id & 64 != 0 { 3.9 } else { 1.72 }, if id & 2 != 0 { rgb(0x1c9d87) } else { rgb(0x18917f) });
            }
            // The quay and the water are drawn with the roadside: nothing to lay under them.
            Course::Harbor => {}
            Course::Alpine => {
                let snow = if id & 2 != 0 { rgb(0xceeaff) } else { rgb(0xbbdbf7) };
                s.band(g, -4.2, -1.18, snow);
                s.band(g, 1.18, if id & 64 != 0 { 3.9 } else { 1.72 }, snow);
            }
        }
    }
    let verge = if dark {
        rgb(0x27254a)
    } else if course == Course::Harbor {
        rgb(0x363269)
    } else if course == Course::Alpine {
        rgb(0xf5fcff)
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
    s.band(g, -1.0, 1.0, pavement(course, dark, far, alt));
    if z < 44.0 {
        // Longitudinal lanes worn into the pavement and tapered shadow edges.
        for side in [-1.0f32, 1.0] {
            s.band(g, 0.88 * side, 0.997 * side, if dark { UNLIT[2] } else { EDGES[ci] });
            s.band(g, 0.10 * side, 0.207 * side, if dark { UNLIT[3] } else { TREADS[ci][alt] });
        }
    }
    let city = course == Course::Harbor;
    for side in [-1.0f32, 1.0] {
        let kerb = match course {
            Course::Coast | Course::Orbit => {
                if alt == 1 {
                    SNOW
                } else {
                    PINK
                }
            }
            Course::Harbor => {
                if alt == 1 {
                    rgb(0xbb2d87)
                } else {
                    rgb(0x512864)
                }
            }
            Course::Alpine => {
                if alt == 1 {
                    rgb(0x2c87d9)
                } else {
                    SNOW
                }
            }
        };
        s.band(g, 0.994 * side, 1.098 * side, kerb);
        s.band(g, 0.941 * side, 0.965 * side, if dark || city { AQUA } else { GOLD });
        if alt == 1 {
            s.band(g, 0.316 * side, 0.348 * side, if dark || city { rgb(0xbecefc) } else { SNOW });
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

fn rail(g: &mut Gfx, s: &Roadside, side: f32, id: usize, course: Course) {
    let e = 1.425 * side;
    if course != Course::Coast {
        // The shader-level rail: a kerb strip, a dark wall, a lit stripe at the top and one at the foot.
        let night = course == Course::Harbor;
        let shine = if night {
            if side < 0.0 {
                AQUA
            } else {
                rgb(0xff539f)
            }
        } else {
            rgb(0xe0fbff)
        };
        s.band(g, 1.09 * side, e, if night { rgb(0x302656) } else { rgb(0xbacdec) });
        s.wall(g, e, 0.0, 0.27, if night { rgb(0x180f36) } else { rgb(0x586994) });
        s.wall(g, e, 0.66, 0.77, INK);
        g.stroke(s.a.at(e, 0.79), s.b.at(e, 0.79), shine);
        g.stroke(s.a.at(e, 0.28), s.b.at(e, 0.28), shine);
        s.crossbar(g, e - 0.019, e + 0.019, 0.0, 0.88, INK);
        if s.a.mid.z < 50.0 {
            let k = s.a.at(e, 0.83);
            g.stroke(k, k + s.a.up * 0.14, shine);
            g.stroke(s.a.at(e, 0.66), s.b.at(e, 0.27), if night { rgb(0x383272) } else { rgb(0x744565) });
        }
        return;
    }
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
    let (sunbeam, steel, shade) = match course {
        Course::Coast | Course::Orbit => (rgb(0xff9157), rgb(0xcb3153), rgb(0x852751)),
        Course::Harbor => (AQUA, rgb(0xbb399a), rgb(0x462372)),
        Course::Alpine => (SNOW, rgb(0x4270a1), rgb(0x263e65)),
    };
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
        rail(g, s, side, id, course);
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
        match course {
            Course::Coast | Course::Orbit => {}
            Course::Harbor => road_harbor::portal(g, &s.a),
            Course::Alpine => road_alpine::ridge_portal(g, &s.a),
        }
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

/// A chevron on the outside of a bend that is coming, every third section.
fn chevron(g: &mut Gfx, s: &Roadside, id: usize, track: &Track) {
    let turn = track.at(id as i32 + 1).bend;
    if id.is_multiple_of(3) && turn.abs() > if turn > 0.0 { 0.05 } else { 0.024 } {
        let side = if turn > 0.0 { -1.0f32 } else { 1.0 };
        let e = side * 1.34;
        s.crossbar(g, e - 0.018, e + 0.018, 0.0, 0.62, INK);
        s.crossbar(g, e - 0.153, e + 0.153, 0.60, 1.49, INK);
        s.crossbar(g, e - 0.14, e + 0.14, 0.68, 1.33, GOLD);
        let vv = |x: f32, h: f32| s.a.at(e - x * side, h);
        g.face(vv(-0.10, 0.74), vv(-0.006, 0.74), vv(0.10, 1.34), vv(0.006, 1.34), INK);
        g.face(vv(0.006, 1.34), vv(0.10, 1.34), vv(-0.006, 1.96), vv(-0.10, 1.96), INK);
    }
}

/// The scenery of a section on the night harbour or the snowy pass: the original's roadside, then the chevron.
fn verge_other(g: &mut Gfx, s: &Roadside, id: usize, track: &Track) {
    match track.course {
        Course::Harbor => {
            road_harbor::glass_towers(g, s, id);
            road_harbor::roadside(g, s, id);
        }
        _ => road_alpine::roadside(g, s, id, track),
    }
    if s.a.mid.z < 1.9 {
        return;
    }
    chevron(g, s, id, track);
    if track.course == Course::Harbor && id.is_multiple_of(4) {
        road_harbor::beacon(g, s, -1.0);
        road_harbor::beacon(g, s, 1.0);
    }
}

/// The scenery of a section: cliffs, signs before the bends, posts and palm trees.
pub fn verge(g: &mut Gfx, s: &Roadside, id: usize, track: &Track, detail: &Detail) {
    if track.course != Course::Coast {
        return verge_other(g, s, id, track);
    }
    let k = id & 127;
    if (75..100).contains(&k) {
        cliff(g, s, id);
    }
    if s.a.mid.z < 1.9 {
        return;
    }
    chevron(g, s, id, track);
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
    if course.is_orbit() {
        return crate::road_orbit::section(g, s, id, track, detail);
    }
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
    use crate::frame::Frame;
    use zeroutrun_core::{Game, Settings, COURSES};

    fn lum(c: Color) -> u32 {
        u32::from(c >> 11) + u32::from((c >> 5) & 63) / 2 + u32::from(c & 31)
    }

    #[test]
    fn the_tarmac_gets_lighter_with_distance() {
        assert!(lum(pavement(Course::Coast, false, 3, 0)) > lum(pavement(Course::Coast, false, 0, 0)));
        for course in COURSES {
            assert!(lum(pavement(course, false, 3, 1)) > lum(pavement(course, false, 0, 1)), "{course:?}");
        }
    }

    #[test]
    fn each_circuit_has_its_own_tarmac_and_kerbs() {
        for far in 0..4 {
            for alt in 0..2 {
                let (coast, harbor, alpine) = (
                    pavement(Course::Coast, false, far, alt),
                    pavement(Course::Harbor, false, far, alt),
                    pavement(Course::Alpine, false, far, alt),
                );
                assert!(coast != harbor && coast != alpine && harbor != alpine);
                // the harbour is the darkest at night, the pass the lightest
                assert!(lum(harbor) < lum(coast) && lum(coast) < lum(alpine), "{far} {alt}");
            }
        }
        // inside a tunnel the three are the same unlit pavement
        assert_eq!(pavement(Course::Harbor, true, 0, 0), pavement(Course::Alpine, true, 3, 0));
        assert_ne!(TREADS[0], TREADS[1]);
        assert_ne!(EDGES[0], EDGES[1]);
        assert_ne!(EDGES[1], EDGES[2]);
    }

    #[test]
    fn every_circuit_draws_its_whole_lap_on_both_frames() {
        for course in COURSES {
            let mut game = Game::new(Settings { course, ..Settings::default() });
            for (w, h) in [(320, 170), (320, 240)] {
                let mut f = Frame::new(w, h);
                for step in 0..track::COUNT {
                    game.race.dist = step as f32 * track::SEGMENT + 1.7;
                    crate::scene::render_world(&mut f, &game);
                }
            }
        }
    }

    #[test]
    fn the_circuits_draw_in_their_own_colours_beside_the_road() {
        // plain stretches of road: no viaduct and no tunnel in view
        let paint = |course: Course, dist: f32| {
            let mut game = Game::new(Settings { course, ..Settings::default() });
            game.race.dist = dist;
            let mut f = Frame::new(320, 170);
            crate::scene::render_world(&mut f, &game);
            f
        };
        let grass = [rgb(0x108878), rgb(0x167968), rgb(0x1c9d87), rgb(0x18917f)];
        let green = |c: Color| grass.contains(&c);
        let coast = paint(Course::Coast, 100.0);
        let harbor = paint(Course::Harbor, 250.0);
        let alpine = paint(Course::Alpine, 150.0);
        let n = |f: &Frame| f.pixels().iter().filter(|&&c| green(c)).count();
        assert!(n(&coast) > 1000, "the coast is green: {}", n(&coast));
        assert!(n(&harbor) == 0 && n(&alpine) == 0, "no grass at the harbour or the pass: {} {}", n(&harbor), n(&alpine));
    }
}
