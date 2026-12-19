// SPDX-License-Identifier: MIT
//! The state of a race and one 10 ms step of it.

use crate::contact::resolve_contacts;
use crate::game::Cue;
use crate::keys::Keys;
use crate::orbit;
use crate::track::{self, Track, LENGTH, SEGMENT};
use crate::{limit, mix};

pub const LAPS: usize = 3;
pub const RIVALS: usize = 5;
/// One step of the simulation, in milliseconds and in seconds.
pub const STEP_MS: u32 = 10;
pub const STEP: f32 = 0.01;
/// Top speed in m/s (about 284 km/h).
pub const TOP_SPEED: f32 = 79.0;
/// How long the lights count before the start, in milliseconds.
pub const GRID_MS: u32 = 3000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Title,
    Staging,
    Racing,
    Paused,
    Results,
    Garage,
}

/// A rival (or the player, in the contact code): distance along the lap in metres, side in half road widths, speed in m/s.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Opponent {
    pub dist: f32,
    pub side: f32,
    pub speed: f32,
}

#[derive(Clone, Debug)]
pub struct Race {
    pub mode: Mode,
    /// Milliseconds since the game started (runs in every mode).
    pub clock: u32,
    /// Milliseconds in the current mode.
    pub timer: u32,
    /// Race time in milliseconds.
    pub elapsed: u32,
    pub last_line: u32,
    pub lap_time: [u32; LAPS],
    /// Best race time on this circuit, 0 for none.
    pub best: u32,
    pub dist: f32,
    pub side: f32,
    pub speed: f32,
    pub steering: f32,
    /// Boost gauge, 0 to 1.
    pub charge: f32,
    pub ai: [Opponent; RIVALS],
    /// Lap being driven, from 1.
    pub lap: usize,
    pub rank: usize,
    /// Milliseconds left of the feedback of a hit.
    pub hit: i32,
    /// Milliseconds left of a lap banner.
    pub message: i32,
    pub boost: bool,
    /// Milliseconds left of the push of a boost pad (Solar Orbit); 0 when none pushes.
    pub pad_ms: i32,
    /// The pad passed last, as `orbit::pad_under` numbers it, so that one pad pushes once per pass.
    pub last_pad: i32,
    pub brake: bool,
    pub muted: bool,
    /// The race that just ended is a new best.
    pub record: bool,
}

impl Race {
    pub fn new() -> Self {
        Self {
            mode: Mode::Title,
            clock: 0,
            timer: 0,
            elapsed: 0,
            last_line: 0,
            lap_time: [0; LAPS],
            best: 0,
            dist: 0.0,
            side: 0.0,
            speed: 0.0,
            steering: 0.0,
            charge: 0.0,
            ai: [Opponent::default(); RIVALS],
            lap: 1,
            rank: 1 + RIVALS,
            hit: 0,
            message: 0,
            boost: false,
            pad_ms: 0,
            last_pad: -1,
            brake: false,
            muted: false,
            record: false,
        }
    }

    /// The cars on the grid, the clock at zero, waiting for the lights. Keeps the mute switch, the best time and the clock.
    pub fn grid(&mut self) {
        self.grid_lane(0.42);
    }

    /// The same, the rivals standing `lane` to each side of the middle (the ring has a launch pad in the middle: they leave it clear).
    pub fn grid_lane(&mut self, lane: f32) {
        let (muted, best, clock) = (self.muted, self.best, self.clock);
        *self = Self::new();
        self.muted = muted;
        self.best = best;
        self.clock = clock;
        self.mode = Mode::Staging;
        self.charge = 1.0;
        for (i, a) in self.ai.iter_mut().enumerate() {
            *a = Opponent { dist: 11.0 + 11.0 * i as f32, side: if i & 1 == 1 { lane } else { -lane }, speed: 0.0 };
        }
    }

    /// There is a best time to show.
    pub fn best_known(&self) -> bool {
        self.best > 0
    }

    /// Driving or standing on the grid: the modes in which the race clock matters.
    pub fn in_race(&self) -> bool {
        matches!(self.mode, Mode::Staging | Mode::Racing | Mode::Paused)
    }

    /// How far a rival is ahead of the player, in `(-LENGTH/2, LENGTH/2]` metres (negative: behind).
    pub fn gap_to(&self, rival: &Opponent) -> f32 {
        let d = rival.dist - self.dist;
        d - (d / LENGTH).round() * LENGTH
    }

    fn finish_lap(&mut self, cues: &mut Vec<Cue>) -> bool {
        self.lap_time[self.lap - 1] = self.elapsed - self.last_line;
        self.last_line = self.elapsed;
        if self.lap == LAPS {
            self.mode = Mode::Results;
            self.timer = 0;
            self.record = self.best == 0 || self.elapsed < self.best;
            if self.record {
                self.best = self.elapsed;
            }
            cues.push(Cue::Finish);
            true
        } else {
            self.lap += 1;
            self.message = 1500;
            cues.push(Cue::Lap);
            false
        }
    }

    /// One 10 ms step of the race. Returns true when the race ended with a new best time (to be saved).
    pub fn step(&mut self, track: &Track, keys: Keys, cues: &mut Vec<Cue>) -> bool {
        let (old_dist, old_side) = (self.dist, self.side);
        let mut previous = [Opponent::default(); RIVALS];
        self.elapsed += STEP_MS;
        if self.hit > 0 {
            self.hit -= STEP_MS as i32;
        }
        if self.message > 0 {
            self.message -= STEP_MS as i32;
        }
        let gas = keys.has(Keys::GAS);
        let off = self.side.abs() > 1.0;
        self.brake = keys.has(Keys::BRAKE);
        let orbit_ring = track.course.is_orbit();
        // a pad pushes by itself; a gas-and-boost-key boost is the driver's own
        let manual = self.boost && self.pad_ms == 0;
        if self.pad_ms > 0 {
            self.pad_ms = if off || self.brake || self.hit > 0 { 0 } else { self.pad_ms - STEP_MS as i32 };
        }
        let pad = self.pad_ms > 0;
        let ignite = !pad && gas && !self.brake && !off && keys.has(Keys::BOOST) && self.charge > if manual { 0.0 } else { 0.12 };
        if ignite && !manual {
            cues.push(Cue::Boost);
        }
        self.boost = ignite || pad;
        if ignite {
            self.charge = limit(self.charge - 0.32 * STEP, 0.0, 1.0);
        } else if !off && (pad || !keys.has(Keys::BOOST)) {
            self.charge = limit(self.charge + 0.048 * STEP, 0.0, 1.0);
        }

        let target = if off {
            24.0
        } else if pad {
            orbit::PAD_SPEED
        } else if ignite {
            79.0
        } else {
            62.5
        };
        let mut acc = if self.brake {
            -36.0
        } else if pad {
            39.0
        } else if !gas {
            -10.0
        } else if ignite {
            26.0
        } else {
            17.0 - self.speed * 0.11
        };
        if self.speed > target {
            acc = if off {
                -42.0
            } else if self.brake {
                -36.0
            } else {
                -19.0
            };
        }
        self.speed = limit(self.speed + acc * STEP, 0.0, if orbit_ring { orbit::PAD_SPEED } else { TOP_SPEED });
        let steer = f32::from(u8::from(keys.has(Keys::RIGHT))) - f32::from(u8::from(keys.has(Keys::LEFT)));
        self.steering += (steer - self.steering) * 0.125;
        let turn = track.bend_at(self.dist);
        // Lateral position is in half-road widths. Centrifugal drift grows with v^2.
        let grip = limit(self.speed * 0.13, 0.0, 1.0) * (1.08 + 0.007 * self.speed);
        // the banked deck holds the car through the two fast bends
        let drift = if orbit_ring { orbit::drift_factor(self.dist / SEGMENT) } else { 1.0 };
        self.side += (self.steering * grip - turn * self.speed * self.speed * 0.0034 * drift) * STEP;
        if self.side.abs() > 1.32 {
            self.side = 1.29f32.copysign(self.side);
            if self.hit <= 0 && self.speed > 10.0 {
                self.speed *= 0.72;
                self.hit = 420;
                cues.push(Cue::Crash);
            }
        }
        self.dist += self.speed * STEP;
        for (i, a) in self.ai.iter_mut().enumerate() {
            previous[i] = *a;
            let bend = track.at((a.dist / SEGMENT) as i32 + 2).bend;
            let cruise = 51.8 + 2.8 * i as f32 - 69.0 * bend.abs();
            a.speed += limit(cruise - a.speed, -12.0 * STEP, (12.8 + 0.84 * i as f32) * STEP);
            let mut lane = (if i & 1 == 1 { 0.42 } else { -0.42 }) + 0.19 * (0.024 * a.dist + 1.7 * i as f32).sin() + bend * 2.0;
            // leave the launch pad clear on the first straight, and blend into the normal lines before the first high bank
            if orbit_ring && a.dist < 258.0 {
                lane = mix(if i & 1 == 1 { 0.70 } else { -0.70 }, lane, limit((a.dist - 180.0) / 78.0, 0.0, 1.0));
            }
            a.side += limit(lane - a.side, -0.006, 0.006);
            a.dist += a.speed * STEP;
        }
        resolve_contacts(self, old_dist, old_side, &previous, cues);
        if orbit_ring {
            if self.pad_ms > 0 && (self.hit > 0 || self.side.abs() > 1.0) {
                self.pad_ms = 0;
                self.boost = false;
            }
            self.check_pad(cues);
        }
        self.rank = 1 + self.ai.iter().filter(|a| a.dist > self.dist).count();
        if self.dist >= self.lap as f32 * LENGTH {
            return self.finish_lap(cues) && self.record;
        }
        false
    }

    /// Called after the contacts: a car on a pad that it has not used on this pass gets its push. A 10 ms step at top speed covers 91 cm,
    /// far less than a pad is long, and entering from the side counts too. Braking on the strip cannot restart a spent pad.
    fn check_pad(&mut self, cues: &mut Vec<Cue>) {
        if self.brake || self.speed < 1.0 || self.hit > 0 {
            return;
        }
        let Some(token) = orbit::pad_under(self.dist, self.side) else { return };
        if self.last_pad == token {
            return;
        }
        self.last_pad = token;
        self.pad_ms = orbit::PAD_MS;
        self.speed = orbit::PAD_SPEED.min(self.speed + 12.0);
        self.boost = true;
        cues.push(Cue::Boost);
    }

    /// The title and garage backdrop: the car drives by itself along the circuit.
    pub fn demo_drive(&mut self) {
        self.dist = SEGMENT * 5.0 + (self.timer as f32 * 0.012) % LENGTH;
        self.steering = 0.32 * (self.timer as f32 * 0.0008).sin();
        for (i, a) in self.ai.iter_mut().enumerate() {
            a.dist = self.dist + 35.0 + 17.0 * i as f32;
        }
    }

    /// Whether the section the car is on is in a tunnel.
    pub fn in_tunnel(&self, track: &Track) -> bool {
        track.course.tunnel(track::wrap((self.dist / SEGMENT).floor() as i32))
    }
}

impl Default for Race {
    fn default() -> Self {
        Self::new()
    }
}
