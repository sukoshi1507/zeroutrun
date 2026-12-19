// SPDX-License-Identifier: MIT
//! Solar Orbit, the fourth circuit of Sunset Rush (MIT, gogoag): an oval ring in space, banked in its two bends, with cyan pads that
//! give a few seconds of automatic boost. This file is the geometry and the rules of the pads; the picture is in `zeroutrun-ui`.

use crate::track::{wrap, TrackPoint, COUNT, SEGMENT};
use crate::{limit, mix};

/// The ring is an ellipse of this ratio between its long and short axes.
const RATIO: f32 = 1.85;
const PI: f32 = std::f32::consts::PI;

/// A boost pad: the section it starts at (it is `PAD_SECTIONS` long) and the lane of its middle, in half road widths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pad {
    pub start: usize,
    pub lane: f32,
}

/// The eight pads of the lap. The first is in the middle of the road about 70 m after the start line, reachable from the grid with
/// the gas alone.
pub const PADS: [Pad; 8] = [
    Pad { start: 14, lane: 0.0 },
    Pad { start: 45, lane: -0.51 },
    Pad { start: 86, lane: 0.51 },
    Pad { start: 117, lane: 0.0 },
    Pad { start: 147, lane: 0.51 },
    Pad { start: 177, lane: -0.51 },
    Pad { start: 211, lane: 0.0 },
    Pad { start: 239, lane: 0.51 },
];
pub const PAD_SECTIONS: usize = 3;
/// How long a pad pushes, in milliseconds.
pub const PAD_MS: i32 = 1250;
/// Half the width of a pad, in half road widths.
pub const PAD_HALF: f32 = 0.255;
/// The speed a pad pushes to, in m/s (about 328 km/h), and the top speed on this circuit.
pub const PAD_SPEED: f32 = 91.0;

/// ds/dt in units of the semi-minor axis of the ellipse.
fn arc(t: f32) -> f32 {
    let (x, z) = (t.sin(), RATIO * t.cos());
    (x * x + z * z).sqrt()
}

/// The centre line: one quadrant integrated by arc length, then mirrored. Equal steps in polar angle would make pads and corner
/// speeds vary by nearly a factor of two. The height is a gentle swell so that the lap is not flat.
pub fn build() -> Box<[TrackPoint; COUNT]> {
    const QUARTER: usize = COUNT / 4;
    const SAMPLES: usize = 128;
    let mut points = Box::new([TrackPoint::default(); COUNT]);
    let total: f32 = (0..SAMPLES).map(|i| arc((i as f32 + 0.5) * PI / (2.0 * SAMPLES as f32))).sum();
    let interval = total * (PI / (2.0 * (SAMPLES * QUARTER) as f32));
    let minor = SEGMENT / interval;
    let mut t = 0.0f32;
    for i in 0..=QUARTER {
        let (x, z) = if i == QUARTER { (0.0, 1.0) } else { (t.cos(), t.sin()) };
        let speed = (z * z + RATIO * RATIO * x * x).sqrt();
        for k in 0..4usize {
            let id = wrap(((k + (k & 1)) * QUARTER) as i32 + if k & 1 == 1 { -(i as i32) } else { i as i32 });
            let u = if k == 1 || k == 2 { -x } else { x };
            let v = if k >= 2 { -z } else { z };
            let a = id as f32 * (2.0 * PI / COUNT as f32);
            let h = 4.2 * (2.0 * a - 0.45).sin() + 2.4 * (3.0 * a + 0.5).sin() - 1.6 * (4.0 * a).sin();
            points[id] = TrackPoint {
                x: minor * (1.0 - u),
                y: h,
                z: minor * RATIO * v,
                dx: v / speed,
                dz: RATIO * u / speed,
                bend: interval * RATIO / (speed * speed * speed),
            };
        }
        t += interval / arc(t + 0.5 * interval / speed);
    }
    points
}

/// The cosine and the sine of the angle at which the deck is banked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tilt {
    pub c: f32,
    pub s: f32,
}

/// A flat launch straight, a 35 degree sweep and a 45 degree high bank. Zero derivatives at the joins prevent a kick at the
/// transition or at the line.
pub fn tilt(section: f32) -> Tilt {
    let count = COUNT as f32;
    let mut t = section - (section / count).floor() * count;
    let high = t >= count / 2.0;
    if high {
        t -= count / 2.0;
    }
    let u = limit((40.0 - (t - 64.0).abs()) / 31.0, 0.0, 1.0);
    let slope = u * u * (3.0 - 2.0 * u) * if high { 1.0 } else { 0.70 };
    let c = 1.0 / (1.0 + slope * slope).sqrt();
    Tilt { c, s: c * slope }
}

/// The pad a car is on, if any: the section it counts from (a token that is the same all along one pad, and differs from a lap to
/// the next because it is not wrapped) and the car's side must be on the pad.
pub fn pad_under(dist: f32, side: f32) -> Option<i32> {
    let section = (dist / SEGMENT) as i32;
    let local = wrap(section) as i32;
    PADS.iter().find_map(|pad| {
        let part = local - pad.start as i32;
        ((0..PAD_SECTIONS as i32).contains(&part) && (side - pad.lane).abs() <= PAD_HALF).then_some(section - part)
    })
}

/// Where the light of the pad runs in the pulse: which of its three sections is lit at `time` milliseconds.
pub fn pulse_section(time: u32) -> usize {
    (time / 95) as usize % PAD_SECTIONS
}

/// Radius of the disc of the sun on the picture, in texels of the sky (the planet's limb is measured in the same texels).
pub const SUN_RADIUS: f32 = 7.0;

/// Signed angular clearance of the sun from the limb of the planet, in texels of the sky: the nearby globe has a small parallax
/// against the distant star, limited to a few degrees even at the extreme ends of the ellipse. Negative: the sun is behind the planet.
pub fn clearance(points: &[TrackPoint; COUNT], distance: f32) -> f32 {
    let lap = COUNT as f32 * SEGMENT;
    let section = (distance - (distance / lap).floor() * lap) / SEGMENT;
    let i = section.floor() as i32;
    let (a, b) = (&points[wrap(i)], &points[wrap(i + 1)]);
    let t = section - i as f32;
    let (z, x) = (mix(a.z, b.z, t), mix(a.x, b.x, t));
    limit(3.3 + 0.073 * z - 0.024 * x, -12.0, 9.0)
}

/// How much of the sun is in the light of day, 0 (eclipse) to 1: a smooth approximation of the area of a disc above a straight limb.
pub fn daylight(points: &[TrackPoint; COUNT], distance: f32) -> f32 {
    let t = limit(0.5 + clearance(points, distance) / (2.0 * SUN_RADIUS), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How the drift of the car in a bend is reduced by the banking: the deck holds the car through both fast bends, leaving enough
/// steering to change lanes even at full pad speed.
pub fn drift_factor(section: f32) -> f32 {
    0.78 - 0.56 * tilt(section).s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_closes_and_is_an_ellipse_of_the_right_shape() {
        let p = build();
        let last = p[COUNT - 1];
        let a = last.dx.atan2(last.dz) + last.bend / 2.0;
        let (ex, ez) = (last.x + SEGMENT * a.sin(), last.z + SEGMENT * a.cos());
        let gap = ((ex - p[0].x).powi(2) + (ez - p[0].z).powi(2)).sqrt();
        assert!(gap < 2.0, "open by {gap} m");
        let (x0, x1) = p.iter().fold((f32::MAX, f32::MIN), |(a, b), q| (a.min(q.x), b.max(q.x)));
        let (z0, z1) = p.iter().fold((f32::MAX, f32::MIN), |(a, b), q| (a.min(q.z), b.max(q.z)));
        let ratio = (z1 - z0) / (x1 - x0);
        assert!((ratio - RATIO).abs() < 0.1, "long over short axis {ratio}");
        assert!(p.iter().all(|q| (q.dx * q.dx + q.dz * q.dz - 1.0).abs() < 1e-3));
    }

    #[test]
    fn the_bends_are_tighter_at_the_ends_and_the_sections_are_equal() {
        let p = build();
        // equal arc length: the sections are about 5 m apart everywhere (the pads are on equal ground)
        for i in 0..COUNT {
            let d = ((p[(i + 1) % COUNT].x - p[i].x).powi(2) + (p[(i + 1) % COUNT].z - p[i].z).powi(2)).sqrt();
            assert!((d - SEGMENT).abs() < 0.25, "section {i} is {d} m");
        }
        let bends: Vec<f32> = p.iter().map(|q| q.bend.abs()).collect();
        let (lo, hi) = (bends.iter().cloned().fold(f32::MAX, f32::min), bends.iter().cloned().fold(f32::MIN, f32::max));
        assert!(hi > lo * 5.0, "the straights are straight, the ends turn: {lo} {hi}");
    }

    #[test]
    fn the_deck_is_flat_on_the_straights_and_banked_in_the_two_bends() {
        assert_eq!(tilt(0.0), Tilt { c: 1.0, s: 0.0 }, "the launch straight is flat");
        let (low, high) = (tilt(64.0), tilt(64.0 + 128.0));
        let (a_low, a_high) = (low.s.atan2(low.c).to_degrees(), high.s.atan2(high.c).to_degrees());
        assert!((a_low - 35.0).abs() < 1.0, "{a_low}");
        assert!((a_high - 45.0).abs() < 1.0, "{a_high}");
        // zero slope at the joins and periodic
        assert!(tilt(24.0).s.abs() < 1e-6 && tilt(104.0).s.abs() < 1e-6);
        assert_eq!(tilt(10.0), tilt(10.0 + COUNT as f32));
        for i in 0..COUNT * 4 {
            let (a, b) = (tilt(i as f32 / 4.0), tilt((i + 1) as f32 / 4.0));
            assert!((a.s - b.s).abs() < 0.08, "the bank jumps at {i}: {} {}", a.s, b.s);
            assert!((a.c * a.c + a.s * a.s - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn a_pad_is_found_only_on_it_and_counts_once_per_pass() {
        // the first pad: sections 14 to 16, in the middle of the road
        let on = |section: f32, side: f32| pad_under(section * SEGMENT + 1.0, side);
        assert!(on(14.0, 0.0).is_some() && on(15.0, 0.1).is_some() && on(16.0, -0.2).is_some());
        assert!(on(13.0, 0.0).is_none() && on(17.0, 0.0).is_none(), "before and after");
        assert!(on(15.0, 0.3).is_none() && on(15.0, -0.3).is_none(), "beside it");
        // the same token all along one pad, another one a lap later
        assert_eq!(on(14.0, 0.0), on(16.0, 0.0));
        assert_ne!(on(14.0, 0.0), pad_under(14.0 * SEGMENT + 1.0 + COUNT as f32 * SEGMENT, 0.0));
        // every pad can be found at its own lane
        for pad in PADS {
            assert!(pad_under((pad.start as f32 + 1.0) * SEGMENT, pad.lane).is_some(), "{pad:?}");
        }
    }

    #[test]
    fn there_is_an_eclipse_and_a_sunrise_every_lap() {
        let p = build();
        let day: Vec<f32> = (0..COUNT).map(|i| daylight(&p, i as f32 * SEGMENT)).collect();
        let (lo, hi) = (day.iter().cloned().fold(f32::MAX, f32::min), day.iter().cloned().fold(f32::MIN, f32::max));
        assert!(lo < 0.05 && hi > 0.95, "the sun is hidden by the planet somewhere and in full light elsewhere: {lo} {hi}");
        assert!(day.iter().all(|d| (0.0..=1.0).contains(d)));
        assert!((daylight(&p, 10.0) - daylight(&p, 10.0 + COUNT as f32 * SEGMENT)).abs() < 1e-6, "the lap wraps");
        // the sunrise is gradual: no jump between two sections
        for i in 0..COUNT {
            assert!((day[i] - day[(i + 1) % COUNT]).abs() < 0.4, "section {i}");
        }
        assert!(clearance(&p, 0.0) >= -12.0 && clearance(&p, 640.0) <= 9.0);
    }

    #[test]
    fn the_pads_are_apart_and_inside_the_road() {
        for (i, a) in PADS.iter().enumerate() {
            assert!(a.lane.abs() + PAD_HALF < 1.0, "{a:?} is off the road");
            let b = PADS[(i + 1) % PADS.len()];
            let gap = (b.start + COUNT - a.start) % COUNT;
            assert!(gap >= 24, "pads {i} and {} are {gap} sections apart", (i + 1) % PADS.len());
        }
        assert_eq!(pulse_section(0), 0);
        assert_eq!(pulse_section(95), 1);
        assert_eq!(pulse_section(95 * 3), 0);
        assert!(drift_factor(0.0) > drift_factor(64.0 + 128.0), "the steeper the bank the less the car drifts out");
    }
}
