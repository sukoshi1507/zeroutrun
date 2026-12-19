// SPDX-License-Identifier: MIT
//! The Sunset Coast circuit: 256 sections of 5 m, closed, with its own hills.

use crate::course::Course;
use crate::mix;

/// Number of sections. A power of two, so that wrapping is a mask.
pub const COUNT: usize = 256;
/// Length of a section in metres.
pub const SEGMENT: f32 = 5.0;
/// Length of a lap in metres.
pub const LENGTH: f32 = COUNT as f32 * SEGMENT;
/// Half the width of the road in metres.
pub const HALF_ROAD: f32 = 6.2;

const TWO_PI: f32 = std::f32::consts::TAU;

/// The centre line at one section: where it is, which way it points, and how much it turns before the next one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TrackPoint {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub dx: f32,
    pub dz: f32,
    pub bend: f32,
}

/// The section a distance falls in, wrapping around the lap (negative distances too).
#[inline]
pub fn wrap(n: i32) -> usize {
    (n as u32 & (COUNT as u32 - 1)) as usize
}

/// The first section and the position inside it, for a distance in metres.
#[inline]
pub fn locate(distance: f32) -> (i32, f32) {
    let t = distance / SEGMENT;
    let i = t.floor();
    (i as i32, t - i)
}

// Opposite tangents half a lap apart make the integral close exactly. The elevation is independently periodic so the second
// half drives differently.
fn heading(course: Course, t: f32) -> f32 {
    match course {
        Course::Coast => {
            t - 0.21 * (2.0 * t).sin() + 0.21 * (4.0 * t - 0.45).sin() - 0.32 * (6.0 * t + 0.65).sin() + 0.05 * (8.0 * t - 1.4).sin()
        }
        Course::Harbor => {
            t + 0.37 * (2.0 * t - 0.41).sin() - 0.14 * (4.0 * t).sin() + 0.135 * (8.0 * t - 1.0).sin() + 0.044 * (12.0 * t).sin()
        }
        Course::Alpine => t - 0.36 * (3.0 * t - 0.4).sin() + 0.24 * (6.0 * t + 0.45).sin() - 0.081 * (12.0 * t + 2.0).sin(),
        // the ring is an ellipse built by arc length in `orbit.rs`, not by a heading
        Course::Orbit => t,
    }
}

/// The hills of the Sunset Coast: seven crests and as many dips over 24 m of height, never steeper than 19 %. Found by searching
/// sums of three sines for the ones that hide most road behind a crest (as seen from 25 m before it) without a wall of a slope.
/// The original circuit is much flatter (12 % at most, and gentle crests): here the car is seen to climb, and a crest hides the
/// road. The harbour (10 % at most) and the pass (17 %, in two long climbs) keep the hills of the original.
fn elevation(course: Course, t: f32) -> f32 {
    match course {
        Course::Coast => 6.84 * (2.0 * t + 4.16).sin() + 2.20 * (3.0 * t + 5.20).sin() + 3.81 * (7.0 * t + 3.66).sin(),
        Course::Harbor => 2.7 * (2.0 * t - 0.35).sin() + 1.9 * (5.0 * t).sin() + 0.85 * (8.0 * t).cos(),
        Course::Alpine => 10.5 * (2.0 * t + 0.9).sin() + 2.3 * (4.0 * t - 1.7).sin() + 0.85 * (8.0 * t).cos(),
        Course::Orbit => 0.0,
    }
}

/// The whole circuit.
pub struct Track {
    pub course: Course,
    pub points: Box<[TrackPoint; COUNT]>,
}

impl Track {
    pub fn coast() -> Self {
        Self::new(Course::Coast)
    }

    pub fn new(course: Course) -> Self {
        if course.is_orbit() {
            return Self { course, points: crate::orbit::build() };
        }
        let mut points = Box::new([TrackPoint::default(); COUNT]);
        let (mut x, mut z) = (0.0f32, 0.0f32);
        for (i, p) in points.iter_mut().enumerate() {
            let t = TWO_PI * i as f32 / COUNT as f32;
            let a = heading(course, t);
            *p = TrackPoint {
                x,
                y: elevation(course, t),
                z,
                dx: a.sin(),
                dz: a.cos(),
                bend: heading(course, t + TWO_PI / COUNT as f32) - a,
            };
            let middle = heading(course, t + TWO_PI / (COUNT as f32 * 2.0));
            x += SEGMENT * middle.sin();
            z += SEGMENT * middle.cos();
        }
        Self { course, points }
    }

    #[inline]
    pub fn at(&self, section: i32) -> &TrackPoint {
        &self.points[wrap(section)]
    }

    /// The centre line at a distance in metres, between two sections.
    pub fn sample(&self, distance: f32) -> TrackPoint {
        let (i, t) = locate(distance);
        let (a, b) = (self.at(i), self.at(i + 1));
        TrackPoint {
            x: mix(a.x, b.x, t),
            y: mix(a.y, b.y, t),
            z: mix(a.z, b.z, t),
            dx: mix(a.dx, b.dx, t),
            dz: mix(a.dz, b.dz, t),
            bend: mix(a.bend, b.bend, t),
        }
    }

    /// Rise over run at a distance.
    pub fn grade(&self, d: f32) -> f32 {
        (self.sample(d + SEGMENT).y - self.sample(d - SEGMENT).y) / (2.0 * SEGMENT)
    }

    /// How much the road turns at a distance (interpolated between sections).
    pub fn bend_at(&self, distance: f32) -> f32 {
        let (i, t) = locate(distance);
        mix(self.at(i).bend, self.at(i + 1).bend, t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::course::COURSES;

    #[test]
    fn every_circuit_closes() {
        for course in COURSES {
            let t = Track::new(course);
            let last = t.points[COUNT - 1];
            // one more section from the last point must land on the first
            let a = last.dx.atan2(last.dz) + last.bend / 2.0;
            let (ex, ez) = (last.x + SEGMENT * a.sin(), last.z + SEGMENT * a.cos());
            let gap = ((ex - t.points[0].x).powi(2) + (ez - t.points[0].z).powi(2)).sqrt();
            assert!(gap < 2.0, "{course:?} is open by {gap} m");
        }
    }

    #[test]
    fn directions_are_unit_vectors_and_every_circuit_is_a_lap_of_the_same_length() {
        for course in COURSES {
            let t = Track::new(course);
            for p in t.points.iter() {
                assert!((p.dx * p.dx + p.dz * p.dz - 1.0).abs() < 1e-4, "{course:?}");
            }
            // the length of the line of the road is that of the lap, within the curvature
            let len: f32 = (0..COUNT)
                .map(|i| ((t.at(i as i32 + 1).x - t.points[i].x).powi(2) + (t.at(i as i32 + 1).z - t.points[i].z).powi(2)).sqrt())
                .sum();
            assert!((len - LENGTH).abs() < 30.0, "{course:?}: {len} m for {LENGTH}");
            assert_eq!(t.course, course);
        }
    }

    #[test]
    fn the_coast_has_hills_you_can_see_and_never_a_wall() {
        let t = Track::coast();
        assert!((elevation(Course::Coast, 0.0) - elevation(Course::Coast, TWO_PI)).abs() < 1e-3);
        let (lo, hi) = t.points.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
        assert!(hi - lo > 22.0, "the hills are {} m high", hi - lo);
        let grades: Vec<f32> = (0..COUNT).map(|i| (t.at(i as i32 + 1).y - t.at(i as i32).y) / SEGMENT).collect();
        let (up, down) = (grades.iter().cloned().fold(f32::MIN, f32::max), grades.iter().cloned().fold(f32::MAX, f32::min));
        assert!((0.12..0.20).contains(&up) && (-0.21..-0.12).contains(&down), "up {up} down {down}");
        let crests = (0..COUNT).filter(|&i| t.points[i].y >= t.at(i as i32 - 1).y && t.points[i].y > t.at(i as i32 + 1).y).count();
        assert!(crests >= 5, "{crests} crests");
    }

    #[test]
    fn the_other_circuits_keep_the_slopes_of_the_original() {
        let steepest = |c| {
            let t = Track::new(c);
            (0..COUNT).map(|i| ((t.at(i as i32 + 1).y - t.points[i].y) / SEGMENT).abs()).fold(0.0f32, f32::max)
        };
        let (harbor, alpine) = (steepest(Course::Harbor), steepest(Course::Alpine));
        assert!((0.05..0.12).contains(&harbor), "the harbour rolls gently: {harbor}");
        assert!((0.12..0.20).contains(&alpine), "the pass is as steep as the new coast: {alpine}");
    }

    #[test]
    fn distances_wrap_both_ways() {
        let t = Track::coast();
        let a = t.sample(12.5);
        let b = t.sample(12.5 + LENGTH);
        let c = t.sample(12.5 - LENGTH);
        assert!((a.x - b.x).abs() < 1e-3 && (a.x - c.x).abs() < 1e-3);
        assert_eq!(wrap(-1), COUNT - 1);
        assert_eq!(wrap(COUNT as i32), 0);
    }
}
