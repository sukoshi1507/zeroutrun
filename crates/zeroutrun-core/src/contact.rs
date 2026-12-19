// SPDX-License-Identifier: MIT
//! Cars touching: bumper to bumper, flank to flank, and rivals steering round a slow car.
//!
//! Port of `contact.cpp` of Sunset Rush (MIT). The render model spans +2.03 to -1.93 m along the road. Side coordinates use
//! half road widths throughout.

use crate::game::Cue;
use crate::limit;
use crate::race::{Opponent, Race, RIVALS};
use crate::track::{HALF_ROAD, LENGTH};

const BUMPER: f32 = 3.96;
const FLANK: f32 = 2.20 / HALF_ROAD;
const TOLERANCE: f32 = 0.0006;
const SIDE_TOLERANCE: f32 = 0.000001;

#[derive(Clone, Copy)]
struct Car {
    old: Opponent,
    now: Opponent,
}

/// The signed distance from one car to another, along the shortest way round the lap.
fn gap(from: f32, to: f32) -> f32 {
    let d = to - from;
    if d.abs() < LENGTH * 0.5 {
        d
    } else {
        d - (d * (1.0 / LENGTH)).round() * LENGTH
    }
}

/// Let an AI driver steer around a slow or stopped car instead of sitting against its bumper. Uses the same lateral rate
/// limit as the lane controller.
fn pass_slower_car(cars: &mut [Car; RIVALS + 1], i: usize) {
    let me = cars[i].old;
    let olds: [Opponent; RIVALS + 1] = std::array::from_fn(|k| cars[k].old);
    let mut nearest = LENGTH;
    for (j, other) in olds.iter().enumerate() {
        if i == j {
            continue;
        }
        let other = *other;
        let x = me.side - other.side;
        if x.abs() > FLANK + 0.055 {
            continue;
        }
        let d = gap(me.dist, other.dist);
        if d < BUMPER - TOLERANCE || d >= nearest {
            continue;
        }
        let closing = me.speed - other.speed;
        if d > 5.0 && (closing < 0.8 || d > 6.0 + 0.45 * closing) {
            continue;
        }
        let mut sign = if x.abs() > 0.025 {
            1.0f32.copysign(x)
        } else if other.side > 0.0 {
            -1.0
        } else {
            1.0
        };
        if (other.side + sign * (FLANK + 0.055)).abs() > 0.96 {
            sign = -sign;
        }
        // kept inside the road like the other contact moves are (`separate_sides`), not left to the next step
        cars[i].now.side = limit(me.side + 0.006 * sign, -1.30, 1.30 - FLANK);
        nearest = d;
    }
}

/// Project the two proposed side positions onto the touching flanks, using only the inward travel of each car. A stationary
/// driver cannot be shoved through the rail by holding a steering key against the other car.
fn separate_sides(left: &mut Car, right: &mut Car) {
    let mid = (left.now.side + right.now.side - FLANK) * 0.5;
    let lo = left.now.side.min(left.old.side);
    let hi = right.now.side.max(right.old.side) - FLANK;
    // Subtracting the width after adding it can put hi a few ULPs below lo. Keep an already touching pair still when
    // pressure persists.
    left.now.side = if lo <= hi + SIDE_TOLERANCE { limit(mid, lo, lo.max(hi)) } else { limit(mid, -1.30, 1.30 - FLANK) };
    right.now.side = left.now.side + FLANK;
}

/// Returns true when the pair touched and was moved apart.
fn resolve_pair(cars: &mut [Car; RIVALS + 1], ia: usize, ib: usize, player: bool, race: &mut Race, cues: &mut Vec<Cue>) -> bool {
    let (mut a, mut b) = (cars[ia], cars[ib]);
    let side = b.now.side - a.now.side;
    if side.abs() >= FLANK - SIDE_TOLERANCE {
        return false;
    }
    let z = gap(a.now.dist, b.now.dist);
    if z.abs() >= BUMPER - TOLERANCE {
        return false;
    }
    // In 10 ms even maximum relative travel is under one car length or width. The later of the two slab entry times selects
    // the contact face.
    let z0 = gap(a.old.dist, b.old.dist);
    let x0 = b.old.side - a.old.side;
    let dz = z0.abs() - BUMPER;
    let dx = x0.abs() - FLANK;
    let rear = dz >= -TOLERANCE && (dx < -SIDE_TOLERANCE || dz * (side - x0).abs() >= dx * (z - z0).abs());
    if rear {
        // Keep the lead car's progress and lap count unchanged. A faster follower loses closing speed rather than taking a
        // repeated penalty.
        let (back, front) = if z0 > 0.0 { (&mut a, &b) } else { (&mut b, &a) };
        back.now.dist = back.old.dist.max(back.now.dist - (BUMPER - z.abs()));
        if player && race.hit <= 0 && back.now.speed - front.now.speed > 1.0 {
            race.hit = 360;
            cues.push(Cue::Crash);
        }
        back.now.speed = back.now.speed.min(front.now.speed);
    } else {
        if x0 < 0.0 {
            separate_sides(&mut b, &mut a);
        } else {
            separate_sides(&mut a, &mut b);
        }
        // A sustained scrape remains solid after feedback expires.
        if player && race.hit <= 0 && dx > SIDE_TOLERANCE {
            a.now.speed *= 0.96;
            race.hit = 220;
            cues.push(Cue::Crash);
        }
    }
    cars[ia] = a;
    cars[ib] = b;
    true
}

/// Pass the pre-step positions and the newly integrated race. Distances stay cumulative so the caller can process ranks and
/// lap timing after resolution.
pub fn resolve_contacts(r: &mut Race, old_dist: f32, old_side: f32, previous: &[Opponent; RIVALS], cues: &mut Vec<Cue>) {
    let mut cars = [Car { old: Opponent::default(), now: Opponent::default() }; RIVALS + 1];
    cars[0] = Car {
        old: Opponent { dist: old_dist, side: old_side, speed: r.speed },
        now: Opponent { dist: r.dist, side: r.side, speed: r.speed },
    };
    for i in 0..RIVALS {
        cars[i + 1] = Car { old: previous[i], now: r.ai[i] };
    }
    for i in 1..=RIVALS {
        pass_slower_car(&mut cars, i);
    }
    // One pass normally suffices. A queue braking nose to tail may propagate a correction through all five opponents before
    // reaching the player.
    for _ in 0..=RIVALS {
        let mut changed = false;
        for i in 0..RIVALS {
            for j in (i + 1)..=RIVALS {
                changed |= resolve_pair(&mut cars, i, j, i == 0, r, cues);
            }
        }
        if !changed {
            break;
        }
    }
    r.side = cars[0].now.side;
    r.dist = cars[0].now.dist;
    r.speed = cars[0].now.speed;
    for i in 0..RIVALS {
        r.ai[i] = cars[i + 1].now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn race_with(rival: Opponent) -> Race {
        let mut r = Race::new();
        r.mode = crate::race::Mode::Racing;
        r.speed = 40.0;
        r.dist = 100.0;
        for a in r.ai.iter_mut() {
            *a = Opponent { dist: 600.0, side: 0.0, speed: 0.0 };
        }
        r.ai[0] = rival;
        r
    }

    #[test]
    fn the_gap_takes_the_short_way_round_the_lap() {
        assert!((gap(10.0, 30.0) - 20.0).abs() < 1e-4);
        assert!((gap(LENGTH - 5.0, 5.0) - 10.0).abs() < 1e-3);
        assert!((gap(5.0, LENGTH - 5.0) + 10.0).abs() < 1e-3);
    }

    #[test]
    fn driving_into_a_slower_car_slows_the_player_and_keeps_them_apart() {
        let rival = Opponent { dist: 104.5, side: 0.0, speed: 20.0 };
        let mut r = race_with(rival);
        let previous = r.ai;
        let (old_dist, old_side) = (r.dist, r.side);
        r.dist += 0.8; // the player moved into the rival's bumper this step
        let mut cues = Vec::new();
        resolve_contacts(&mut r, old_dist, old_side, &previous, &mut cues);
        assert!(r.ai[0].dist - r.dist >= BUMPER - 0.01, "bumpers overlap: {} vs {}", r.dist, r.ai[0].dist);
        assert!(r.speed <= 20.0 + 1e-3, "the follower keeps the leader's speed, not {}", r.speed);
        assert!(r.hit > 0 && cues.contains(&Cue::Crash));
    }

    #[test]
    fn cars_far_apart_are_left_alone() {
        let mut r = race_with(Opponent { dist: 300.0, side: 0.0, speed: 30.0 });
        let previous = r.ai;
        let before = (r.dist, r.side, r.speed);
        let mut cues = Vec::new();
        let (d, s) = (r.dist, r.side);
        resolve_contacts(&mut r, d, s, &previous, &mut cues);
        assert_eq!((r.dist, r.side, r.speed), before);
        assert!(cues.is_empty());
    }

    #[test]
    fn a_rival_steers_round_a_stopped_car_ahead() {
        let mut r = race_with(Opponent { dist: 200.0, side: 0.0, speed: 30.0 });
        r.ai[1] = Opponent { dist: 207.0, side: 0.0, speed: 0.0 };
        let previous = r.ai;
        let mut cues = Vec::new();
        let (d, s) = (r.dist, r.side);
        resolve_contacts(&mut r, d, s, &previous, &mut cues);
        assert!((r.ai[0].side - 0.0).abs() > 0.005, "the rival kept its line: {}", r.ai[0].side);
    }
}
