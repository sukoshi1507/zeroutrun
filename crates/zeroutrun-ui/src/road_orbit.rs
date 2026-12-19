// SPDX-License-Identifier: MIT
//! The flight deck of Solar Orbit: a continuous banked surface with its luminous boost pads, low guide lights along the edges,
//! chevron boards on the outside of the turns, and the far ribbon of the ring that closes the horizon. After the deck of Sunset
//! Rush (MIT, gogoag), without its light effects (reflections, halos, shadows).

use crate::frame::{blend565, rgb, Color};
use crate::gfx::{Gfx, SNOW};
use crate::pose::{from_row_tilted, transform_row, Camera, RoadEdge, Roadside};
use crate::road::Detail;
use zeroutrun_core::limit;
use zeroutrun_core::orbit::{self, Pad, PADS, PAD_HALF, PAD_SECTIONS};
use zeroutrun_core::track::{self, Track, SEGMENT};

const STEEL: Color = rgb(0x5b6886);
const BRIGHT: Color = rgb(0xd8f5ff);
const HULL: Color = rgb(0x232e51);
const SHADOW: Color = rgb(0x0b1129);
const ICE: Color = rgb(0x55f0ff);
const AMBER: Color = rgb(0xffac56);
const ION: Color = rgb(0x19ffe3);

/// The tarmac of the deck, nearest pair of sections to the farthest (the original's table for this circuit).
const SURFACE: [Color; 4] = [rgb(0x172943), rgb(0x253d60), rgb(0x48618a), rgb(0x506689)];

/// The deck is lit by the sun or in the shadow of the planet: the colours of the far surface fade towards dark with the daylight.
fn deck_colour(far: usize, daylight: f32) -> Color {
    let shade = (16.0 * (1.0 - daylight)).round() as i32;
    let base = SURFACE[far.min(SURFACE.len() - 1)];
    if far >= 2 {
        blend565(base, rgb(0x101631), shade)
    } else {
        base
    }
}

/// One pad, laid on the deck over its three sections: a pulse of light runs along it, one section at a time.
fn booster(g: &mut Gfx, s: &Roadside, pad: &Pad, index: usize, time_ms: u32) {
    let (x, w) = (pad.lane, PAD_HALF);
    let pulse = orbit::pulse_section(time_ms) == index;
    s.band(g, x - w - 0.035, x + w + 0.035, SHADOW);
    s.band(g, x - w, x + w, if pulse { rgb(0x25ecff) } else { rgb(0x019abf) });
    s.band(g, x - w + 0.03, x + w - 0.03, if pulse { rgb(0x027baf) } else { rgb(0x114993) });
    for j in [-1.0f32, 1.0] {
        let end = x + (w - 0.056) * j;
        let rim = x + (w - 0.018) * j;
        let at = |u: f32, t: f32| s.a.on(u) * (1.0 - t) + s.b.on(u) * t;
        g.face(at(end, 0.02), at(x, 0.39), at(x, 0.94), at(end, 0.57), ION);
        g.face(at(end, 0.22), at(x, 0.59), at(x, 0.89), at(end, 0.52), if pulse { 0xffff } else { rgb(0xb9ffff) });
        g.stroke(s.a.on(rim), s.b.on(rim), if pulse { 0xffff } else { ICE });
    }
}

/// Low, continuous guide lights keep the view above the deck unobstructed.
fn barrier(g: &mut Gfx, s: &Roadside, j: f32, id: usize) {
    let edge = j * 1.39;
    let light = if j < 0.0 { AMBER } else { ICE };
    s.wall(g, edge, -0.42, 0.14, SHADOW);
    s.wall(g, edge, 0.14, 0.31, if id & 2 != 0 { STEEL } else { HULL });
    g.stroke(s.a.at(edge, 0.33), s.b.at(edge, 0.33), light);
    if s.a.mid.z > 72.0 {
        return;
    }
    if id & 1 == 0 {
        s.crossbar(g, edge - j * 0.04, edge + j * 0.03, 0.04, 0.63, SHADOW);
        s.crossbar(g, edge - j * 0.035, edge + j * 0.025, 0.42, 0.21, BRIGHT);
    }
    let arc = id & 127;
    if j < 0.0 && (35..=87).contains(&arc) && id & 3 == 0 {
        // chevron boards climb the outside of each banked turn
        let at = |t: f32, h: f32| s.a.at(-1.45 + t, h);
        g.face(at(-0.11, 0.6), at(0.11, 0.6), at(0.11, 1.92), at(-0.11, 1.92), SHADOW);
        for k in [-1.0f32, 1.0] {
            g.face(at(0.00, 1.26), at(0.10, 1.26), at(-0.007, 1.26 + k * 0.53), at(-0.10, 1.26 + k * 0.53), AMBER);
        }
    }
}

/// The gate over the start line (the same as the coast's, in the colours of the ring).
fn gate(g: &mut Gfx, s: &Roadside) {
    for i in [-1.0f32, 1.0] {
        let e = 1.43 * i;
        s.crossbar(g, e - 0.054, e + 0.054, 0.0, 6.2, SHADOW);
        s.crossbar(g, e - 0.017, e + 0.017, 0.0, 6.2, ICE);
    }
    s.band_at(g, -1.46, 1.46, SHADOW, 4.85);
    s.crossbar(g, -1.48, 1.48, 4.85, 1.55, SHADOW);
    s.crossbar(g, -1.48, 1.48, 6.27, 0.13, ICE);
    for k in 0..28 {
        let x = -1.4 + k as f32 * 0.1;
        s.crossbar(g, x, x + 0.1, if k & 1 == 1 { 4.97 } else { 5.57 }, 0.60, SNOW);
    }
}

/// A section of the deck: the surface, the pads that cross it, the rails and the gate. `detail.time_ms` times the pulse of the pads.
pub fn section(g: &mut Gfx, s: &Roadside, id: usize, track: &Track, detail: &Detail) {
    let z = s.a.mid.z;
    let far = if z > 87.0 {
        3
    } else if z > 51.0 {
        2
    } else if z > 26.0 {
        1
    } else {
        0
    };
    // continuous and free of lane markings: only the rails and the energy pads interrupt the silhouette of the banked surface
    s.band(g, -1.40, -1.0, HULL);
    s.band(g, 1.0, 1.40, HULL);
    let day = orbit::daylight(&track.points, (id as f32 + 0.5) * SEGMENT);
    s.band(g, -1.0, 1.0, deck_colour(far, day));
    if let Some(pad) = PADS.iter().find(|p| id >= p.start && id < p.start + PAD_SECTIONS) {
        booster(g, s, pad, id - pad.start, detail.time_ms);
    }
    barrier(g, s, -1.0, id);
    barrier(g, s, 1.0, id);
    if id == 0 {
        gate(g, s);
    }
}

/// Past the normal draw distance there is no terrain to hide the far end of the road: follow the actual ellipse with a coarse ribbon
/// all the way to the edge of the view, even when it turns back towards the camera. `start` is the last section drawn, `first` its edge.
pub fn distant(g: &mut Gfx, cam: &Camera, track: &Track, start: i32, first: RoadEdge) {
    let mut a = first;
    let lens = g.view.lens;
    let (cx, w) = (g.view.cx as f32, g.f.w as f32);
    let void = rgb(0x0a1228);
    let mut k = 3;
    while k <= 144 {
        let id = track::wrap(start + k);
        let row = transform_row(&track.points[id], cam);
        let b = from_row_tilted(cam, &row, orbit::tilt(id as f32));
        if a.mid.z < 2.0 || b.mid.z < 2.0 {
            break;
        }
        let x = cx + lens * a.mid.x / a.mid.z;
        if x > w + lens * 10.0 / a.mid.z || x < -lens * 10.0 / a.mid.z {
            break;
        }
        let day = orbit::daylight(&track.points, id as f32 * SEGMENT);
        let panel = blend565(rgb(0x253251), rgb(0x4e6286), (32.0 * day).round() as i32);
        let fog = limit((a.mid.z - 120.0) * 0.082, 0.0, 19.0).round() as i32;
        let s = Roadside { a, b };
        s.band(g, -1.39, 1.39, blend565(panel, void, fog));
        g.stroke(a.at(-1.39, 0.33), b.at(-1.39, 0.33), blend565(rgb(0xd99550), void, fog));
        g.stroke(a.at(1.39, 0.33), b.at(1.39, 0.33), blend565(rgb(0x5ac5ee), void, fog));
        a = b;
        k += 3;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_deck_gets_darker_in_the_planets_shadow_far_away_and_not_near() {
        assert_eq!(deck_colour(0, 0.0), deck_colour(0, 1.0), "near the car the deck keeps its colour");
        assert_ne!(deck_colour(3, 0.0), deck_colour(3, 1.0));
        let lum = |c: Color| u32::from(c >> 11) + u32::from((c >> 5) & 63) / 2 + u32::from(c & 31);
        assert!(lum(deck_colour(3, 0.0)) < lum(deck_colour(3, 1.0)));
    }
}
