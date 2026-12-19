// SPDX-License-Identifier: MIT
//! Alpine Pass beside the road: snowy banks that rise and fall with the lap, rock faces with a cornice, firs, chalets, guard
//! rails and snow-marker poles, and the rocky portal of the tunnels. Ported from Sunset Rush (MIT, gogoag), `alpine.cpp` and the
//! ridge portal of `scene.cpp`, as the original draws them at its SHADER level, without the lights and optics.

use crate::frame::{rgb, Color};
use crate::gfx::{cross, dot3, Gfx, V};
use crate::pose::{RoadEdge, Roadside};
use zeroutrun_core::track::{self, Track, COUNT};

/// Elevation of each bank above the road at 40 m intervals around the lap. Negative heights give a snow shelf above the lake. The
/// ridge changes sides on the switchbacks and rises around both tunnel portals.
const HEIGHTS: [[i8; 2]; COUNT / 8] = [
    [1, 1],
    [1, -1],
    [-3, 5],
    [1, 2],
    [5, -3],
    [9, 4],
    [8, 7],
    [7, 6],
    [5, 1],
    [1, -3],
    [1, -4],
    [4, -5],
    [0, 0],
    [0, 0],
    [0, 0],
    [4, -4],
    [8, -4],
    [4, -3],
    [7, 4],
    [8, 6],
    [7, 5],
    [4, -2],
    [1, -3],
    [-2, 5],
    [0, 2],
    [1, -3],
    [5, -4],
    [8, -4],
    [2, -2],
    [1, 1],
    [2, 2],
    [2, 1],
];

const FRESH: Color = rgb(0xf6fdff);
const DRIFT: Color = rgb(0xd4edff);
const BLUE: Color = rgb(0x9fc6e9);
const ICE: Color = rgb(0x7eaace);
const GRANITE: Color = rgb(0x485f80);
const SHALE: Color = rgb(0x637fa2);
const BARK: Color = rgb(0x463747);
const PINE: Color = rgb(0x113852);
const SPRUCE: Color = rgb(0x1f706f);
const ORANGE: Color = rgb(0xff5e25);

/// One bank vertex: how far out the foot of the slope and the ridge are, and how high they stand.
#[derive(Clone, Copy)]
struct Bank {
    foot: f32,
    lip: f32,
    ridge: f32,
    high: f32,
    seed: u32,
}

/// The shared vertices of both banks of all 256 sections (the last joins the first). Computed at compile time.
static HILLS: [[Bank; COUNT]; 2] = hills();

const fn hills() -> [[Bank; COUNT]; 2] {
    let mut data = [[Bank { foot: 0.0, lip: 0.0, ridge: 0.0, high: 0.0, seed: 0 }; COUNT]; 2];
    let mut seed = 103u32;
    let mut j = 0;
    while j < 2 {
        let mut i = 0;
        while i < COUNT {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let k = i / 8;
            let h = HEIGHTS[k][j] as i32;
            let next = HEIGHTS[(k + 1) % (COUNT / 8)][j] as i32;
            let z = h as f32 + ((next - h) * (i % 8) as i32) as f32 * 0.125;
            data[j][i] = Bank {
                foot: 1.84 + 0.035 * ((seed >> 24) & 15) as f32,
                lip: 0.14 + 0.024 * ((seed >> 20) & 15) as f32,
                ridge: (if z > 2.0 { 3.10 } else { 3.83 }) + 0.039 * ((seed >> 15) & 15) as f32,
                high: z * (0.79 + 0.028 * ((seed >> 11) & 15) as f32),
                seed,
            };
            i += 1;
        }
        j += 1;
    }
    data
}

/// The three lines of a bank at one section: where the snow starts at the verge, the foot of the slope and its crest.
struct Edge {
    snowline: V,
    foot: V,
    crest: V,
}

impl Edge {
    fn new(e: &RoadEdge, sign: f32, p: &Bank) -> Edge {
        // The verge follows the road banking. Beyond it use the horizontal distance, so that banking cannot lift the lake side
        // into a wall.
        let flat = (e.across - e.up * dot3(e.up, e.across)) * sign;
        let snowline = e.at(sign * 1.18, 0.0);
        Edge { snowline, foot: snowline + flat * (p.foot - 1.18) + e.up * p.lip, crest: snowline + flat * (p.ridge - 1.18) + e.up * p.high }
    }
}

fn visible(g: &Gfx, p: V, r: f32) -> bool {
    let (lens, cx, w) = (g.view.lens, g.view.cx as f32, g.f.w as f32);
    p.z > 2.4 && (p.x + r) * lens > -cx * p.z && (p.x - r) * lens < (w - cx) * p.z
}

fn ground(g: &mut Gfx, a: &Edge, b: &Edge, p: &Bank, q: &Bank, details: bool) {
    let cut = p.high + q.high > 4.8;
    if cut {
        // Split the rock face diagonally, with a broken snow cornice.
        let sun = q.high > p.high;
        g.facet(a.foot, b.foot, b.crest, if sun { SHALE } else { GRANITE });
        g.facet(a.foot, b.crest, a.crest, if sun { ICE } else { SHALE });
        let lip = a.crest + (a.foot - a.crest) * (0.16 + 0.025 * (p.seed >> 29) as f32);
        let end = b.crest + (b.foot - b.crest) * (0.16 + 0.025 * (q.seed >> 29) as f32);
        g.face(lip, end, b.crest, a.crest, if sun { FRESH } else { DRIFT });
        if details {
            let spur = lip + (a.foot - lip) * (0.53 + 0.018 * (p.seed >> 28) as f32) + (end - lip) * 0.2;
            g.facet(lip, end, spur, if sun { BLUE } else { ICE });
            g.facet(a.foot, b.foot, spur, BLUE);
        }
    } else {
        let shelf = p.high + q.high < -2.0;
        g.facet(a.foot, b.foot, b.crest, if shelf { BLUE } else { DRIFT });
        g.facet(a.foot, b.crest, a.crest, if shelf { ICE } else { FRESH });
    }
    g.facet(a.snowline, b.snowline, b.foot, DRIFT);
    g.facet(a.snowline, b.foot, a.foot, if cut { BLUE } else { FRESH });
    if details && a.snowline.z > 2.0 {
        let l = a.snowline + (a.foot - a.snowline) * 0.22;
        let r = b.snowline + (b.foot - b.snowline) * 0.22;
        g.stroke(l, r, rgb(0xbcd9f1));
        if p.seed & 2 != 0 && a.snowline.z < 29.0 {
            g.stroke(a.snowline + (l - a.snowline) * 0.62, b.snowline + (r - b.snowline) * 0.62, FRESH);
        }
    }
}

/// A fir: stacked pyramids with drooping boughs. Only two adjoining facets face the camera; their common ridge is a real corner.
fn fir(g: &mut Gfx, base: V, up: V, across: V, along: V, h: f32, detail: bool) {
    let x = across * if dot3(base, across) > 0.0 { -1.0 } else { 1.0 };
    let z = along * if dot3(base, along) > 0.0 { -1.0 } else { 1.0 };
    if base.z > 83.0 {
        g.facet(base - x * (h * 0.19), base + x * (h * 0.19), base + up * h, rgb(0x325478));
        return;
    }
    if detail && base.z < 35.0 {
        let w = across * 0.096;
        let top = base + up * (h * 0.27);
        g.face(base - w, base + w, top + w, top - w, BARK);
    } else {
        g.stroke(base, base + up * (h * 0.26), BARK);
    }
    let layers = if detail { 3 } else { 2 };
    for i in 0..layers {
        let t = i as f32 / (layers - 1) as f32;
        let w = h * (0.151 - 0.057 * t);
        let center = base + up * (h * (0.13 + 0.46 * t));
        let peak = base + up * (h * (0.62 + 0.38 * t));
        let a = center + (x - z) * w;
        let b = center + (z - x) * w;
        let tip = center + (x + z) * w - up * (h * 0.057);
        g.facet(a, tip, peak, PINE);
        g.facet(tip, b, peak, SPRUCE);
        if detail || i > 0 {
            let snow_tip = peak + (tip - peak) * (0.78 - 0.17 * t);
            g.facet(peak, peak + (a - peak) * 0.63, snow_tip, BLUE);
            g.facet(peak, snow_tip, peak + (b - peak) * 0.75, FRESH);
        }
    }
}

/// A chalet: timber walls, an overhanging pitched roof under snow and a deep foundation.
fn chalet(g: &mut Gfx, base: V, up: V, out: V, along: V, detail: bool) {
    let v = |x: f32, y: f32, z: f32| base + out * x + up * y + along * z;
    let (a, b, c) = (v(-1.0, -0.38, -2.0), v(4.0, -0.38, -2.0), v(-1.0, -0.38, 2.0));
    let (left, right, corner) = (v(-1.0, 2.95, -2.0), v(4.0, 2.95, -2.0), v(-1.0, 2.95, 2.0));
    g.face(a, b, right, left, rgb(0x85443d));
    g.face(a, c, corner, left, rgb(0x59313a));
    let (top, rear) = (v(1.5, 5.1, -2.3), v(1.5, 5.1, 2.3));
    let (front, end) = (v(-1.54, 2.78, -2.3), v(4.54, 2.78, -2.3));
    g.facet(front, end, top, rgb(0xa55c41));
    g.face(front, v(-1.54, 2.78, 2.3), rear, top, DRIFT);
    g.stroke(front, top, FRESH);
    g.stroke(end, top, FRESH);
    if !detail {
        return;
    }
    g.face(v(-1.0, 2.42, -2.0), v(4.0, 2.42, -2.0), right, left, BARK);
    for k in [-1.0f32, 1.0] {
        g.face(v(-1.0, 0.71, k - 0.52), v(-1.0, 0.71, k + 0.52), v(-1.0, 1.76, k + 0.52), v(-1.0, 1.76, k - 0.52), rgb(0xffb655));
        g.stroke(v(-1.0, 0.71, k), v(-1.0, 1.76, k), BARK);
    }
    g.stroke(v(-1.0, 0.23, -2.0), v(-1.0, 0.23, 2.0), GRANITE);
    g.stroke(v(-1.0, 0.23, -2.0), v(4.0, 0.23, -2.0), GRANITE);
    for k in 0..3 {
        let x = -0.5 + k as f32 * 1.55;
        g.face(v(x, 0.65, -2.0), v(x + 0.9, 0.65, -2.0), v(x + 0.9, 1.76, -2.0), v(x, 1.76, -2.0), rgb(0xffce77));
    }
    g.face(v(0.8, 3.05, -2.31), v(2.2, 3.05, -2.31), v(2.2, 3.78, -2.31), v(0.8, 3.78, -2.31), BARK);
    g.face(v(2.4, 4.0, 1.0), v(2.94, 4.0, 1.0), v(2.94, 5.7, 1.0), v(2.4, 5.7, 1.0), BARK);
}

/// A guard rail where the road runs on the edge of the lake, snow-marker poles elsewhere.
fn markers(g: &mut Gfx, s: &Roadside, id: usize, sign: f32, rail: bool, detail: bool) {
    let d = 1.37 * sign;
    if rail {
        s.wall(g, d, 0.39, 0.75, rgb(0x516782));
        g.stroke(s.a.at(d, 0.74), s.b.at(d, 0.74), FRESH);
        if detail {
            s.crossbar(g, d - 0.021, d + 0.021, 0.0, 0.73, GRANITE);
            if id & 1 == 0 {
                s.crossbar(g, d - 0.023, d + 0.023, 0.54, 0.17, ORANGE);
            }
        }
    } else if detail && id & 3 == 0 {
        s.crossbar(g, d - 0.017, d + 0.017, 0.0, 1.54, GRANITE);
        s.crossbar(g, d - 0.021, d + 0.021, 0.66, 1.08, ORANGE);
        s.crossbar(g, d - 0.023, d + 0.023, 1.27, 0.24, FRESH);
    }
}

/// The banks, trees, chalets and markers of a section, on both sides.
pub fn roadside(g: &mut Gfx, s: &Roadside, id: usize, track: &Track) {
    for (j, bank) in HILLS.iter().enumerate() {
        let sign = if j == 1 { 1.0f32 } else { -1.0 };
        let p = &bank[id];
        let q = &bank[track::wrap(id as i32 + 1)];
        let (a, b) = (Edge::new(&s.a, sign, p), Edge::new(&s.b, sign, q));
        let near = s.a.mid.z < 50.0;
        ground(g, &a, &b, p, q, near);
        let rail = if j == 1 {
            (69..88).contains(&id) || (120..134).contains(&id) || (203..222).contains(&id)
        } else {
            (13..20).contains(&id) || (181..188).contains(&id)
        };
        let lodge = if j == 1 { matches!(id, 6 | 175 | 245) } else { matches!(id, 10 | 77 | 199 | 231) };
        // Clumps alternate with open lake views. Keep the inside of hairpins low so the next stretch of road and the turn
        // markers stay readable.
        let group = (id + 5 * j) % 13;
        let tree = (group == 2 || group == 4 || group == 6 || (p.seed >> 28) == 1)
            && (p.high > -1.3 || group == 4)
            && track.at(id as i32).bend * sign < 0.064;
        let foot = (a.foot + b.foot) * 0.5;
        if (tree || lodge) && visible(g, foot, if lodge { 6.0 } else { 2.8 }) {
            let up = s.a.up;
            let side = (s.a.across - up * dot3(s.a.across, up)) * (1.0 / track::HALF_ROAD);
            let along = cross(up, side);
            let shadow = a.snowline + (a.foot - a.snowline) * 0.18;
            if lodge {
                g.facet(shadow, b.foot, a.foot, ICE);
                chalet(g, foot, up, side * sign, along, foot.z < 74.0);
            } else {
                let h = 3.6 + 0.25 * ((p.seed >> 5) & 15) as f32;
                if foot.z < 65.0 {
                    g.facet(shadow, foot + (b.foot - foot) * 0.76, foot + (a.foot - foot) * 0.63, BLUE);
                    if near {
                        g.facet(foot + (shadow - foot) * 0.55, foot + (b.foot - foot) * 0.45, foot + (a.foot - foot) * 0.21, ICE);
                    }
                }
                fir(g, foot, up, side, along, h, near);
            }
        }
        markers(g, s, id, sign, rail, s.a.mid.z > 2.0 && s.a.mid.z < 56.0);
    }
}

/// The rocky mouth of a tunnel: two buttresses and a snowy ridge over the portal.
pub fn ridge_portal(g: &mut Gfx, e: &RoadEdge) {
    let (sunlit, shade, side, cap) = (rgb(0x98c6ef), rgb(0x5879a7), rgb(0x425d8b), rgb(0xe3f7ff));
    let peak = e.at(-0.71, 19.8);
    let notch = e.at(0.67, 10.77);
    for d in [-1.0f32, 1.0] {
        let foot = e.at(5.2 * d, -2.85);
        let corner = e.at(2.15 * d, -0.9);
        let high = e.at(2.18 * d, 8.42);
        let ridge = e.at(2.65 * d, if d > 0.0 { 13.4 } else { 11.2 });
        let tip = e.at(3.35 * d, 8.69);
        g.facet(foot, tip, corner, side);
        g.facet(tip, high, corner, shade);
        g.facet(tip, ridge, high, sunlit);
        g.facet(high, ridge, notch, if d > 0.0 { shade } else { sunlit });
        if d < 0.0 {
            g.facet(ridge, peak, notch, shade);
            g.facet(peak, ridge + (peak - ridge) * 0.46, notch + (peak - notch) * 0.55, cap);
        }
        g.facet(ridge, tip + (ridge - tip) * 0.61, high + (ridge - high) * 0.39, cap);
    }
    g.facet(e.at(-2.18, 8.42), notch, e.at(2.18, 8.42), shade);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hills_are_the_original_ones() {
        // the first vertex of the left bank: seed after one step of the generator, height 1 at 40 m
        let b = HILLS[0][0];
        assert_eq!(b.seed, 103u32.wrapping_mul(1_664_525).wrapping_add(1_013_904_223));
        assert!(b.high >= 0.78 && b.high < 1.25, "{}", b.high);
        // both tunnel portals have a ridge on at least one side
        assert!(HILLS[0][41].high.abs() + HILLS[1][41].high.abs() > 0.0);
        assert!(HILLS.iter().flatten().all(|b| b.foot >= 1.84 && b.ridge >= 3.1));
    }
}
