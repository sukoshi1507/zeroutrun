// SPDX-License-Identifier: MIT
//! The chase camera and the road as seen from it: sections in camera space, and the helpers to put bands, walls and posts on
//! a stretch between two of them.

use crate::frame::Color;
use crate::gfx::{unit, Gfx, Projection, V};
use crate::{frame::P, gfx::nearest};
use zeroutrun_core::orbit::{self, Tilt};
use zeroutrun_core::track::SEGMENT;
use zeroutrun_core::{limit, track::TrackPoint, Mode, Race, Track, HALF_ROAD};

/// A rotation of the world into the camera: heading (`dx`, `dz`), pitch and roll, from a position.
#[derive(Clone, Copy, Debug, Default)]
pub struct Camera {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub dx: f32,
    pub dz: f32,
    pub sp: f32,
    pub cp: f32,
    pub sr: f32,
    pub cr: f32,
}

impl Camera {
    pub fn rotate(&self, x: f32, y: f32, z: f32) -> V {
        let w = self.cp * y + self.sp * z;
        V { x: self.cr * x - self.sr * w, y: self.sr * x + self.cr * w, z: self.cp * z - self.sp * y }
    }
}

/// A centre line point in camera space, and the half-width vector across the road there (x and z only).
#[derive(Clone, Copy, Debug, Default)]
pub struct ViewRow {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub right_x: f32,
    pub right_z: f32,
}

pub fn transform_row(p: &TrackPoint, cam: &Camera) -> ViewRow {
    let (x, z) = (p.x - cam.x, p.z - cam.z);
    ViewRow {
        x: x * cam.dz - z * cam.dx,
        y: cam.y - p.y,
        z: x * cam.dx + z * cam.dz,
        right_x: HALF_ROAD * (p.dz * cam.dz + p.dx * cam.dx),
        right_z: HALF_ROAD * (p.dz * cam.dx - p.dx * cam.dz),
    }
}

/// One cross section of the road: the centre, the vector to the right edge, and the way up. Side positions are in half road
/// widths, heights in metres.
#[derive(Clone, Copy, Debug, Default)]
pub struct RoadEdge {
    pub mid: V,
    pub across: V,
    pub up: V,
}

impl RoadEdge {
    pub fn at(&self, side: f32, h: f32) -> V {
        self.mid + self.across * side + self.up * h
    }

    pub fn on(&self, side: f32) -> V {
        self.at(side, 0.0)
    }
}

/// The banking of the road in a bend.
pub fn bank(bend: f32) -> f32 {
    limit(1.38 * bend, -0.075, 0.115)
}

pub fn from_row(cam: &Camera, row: &ViewRow, bend: f32) -> RoadEdge {
    RoadEdge {
        mid: cam.rotate(row.x, row.y, row.z),
        across: cam.rotate(row.right_x, HALF_ROAD * bank(bend), row.right_z),
        up: cam.rotate(0.0, -1.0, 0.0),
    }
}

/// A section of the banked ring: the deck is tilted across by `tilt`, the way up leans with it.
pub fn from_row_tilted(cam: &Camera, row: &ViewRow, tilt: Tilt) -> RoadEdge {
    RoadEdge {
        mid: cam.rotate(row.x, row.y, row.z),
        across: cam.rotate(row.right_x * tilt.c, HALF_ROAD * tilt.s, row.right_z * tilt.c),
        up: cam.rotate(row.right_x * tilt.s / HALF_ROAD, -tilt.c, row.right_z * tilt.s / HALF_ROAD),
    }
}

/// The stretch of road between two sections.
#[derive(Clone, Copy)]
pub struct Roadside {
    pub a: RoadEdge,
    pub b: RoadEdge,
}

impl Roadside {
    pub fn band(&self, g: &mut Gfx, l: f32, r: f32, color: Color) {
        self.band_at(g, l, r, color, 0.0);
    }

    pub fn band_at(&self, g: &mut Gfx, l: f32, r: f32, color: Color, h: f32) {
        g.face(self.a.at(l, h), self.a.at(r, h), self.b.at(r, h), self.b.at(l, h), color);
    }

    pub fn wall(&self, g: &mut Gfx, side: f32, h0: f32, h1: f32, color: Color) {
        g.face(self.a.at(side, h0), self.b.at(side, h0), self.b.at(side, h1), self.a.at(side, h1), color);
    }

    /// A post or a bar standing on the near edge of the stretch.
    pub fn crossbar(&self, g: &mut Gfx, l: f32, r: f32, y: f32, h: f32, color: Color) {
        g.face(self.a.at(l, y), self.a.at(r, y), self.a.at(r, y + h), self.a.at(l, y + h), color);
    }
}

/// A thing seen from behind: a car. `at` puts a point on it, in metres right, up and forward of its centre.
#[derive(Clone, Copy, Debug, Default)]
pub struct Body {
    pub pos: V,
    pub right: V,
    pub up: V,
    pub forward: V,
}

impl Body {
    pub fn at(&self, x: f32, y: f32, z: f32) -> V {
        self.pos + self.right * x + self.up * y + self.forward * z
    }
}

/// How much of the slope of the road the camera takes: 0 looks at the horizon whatever the road does, 1 is glued to it.
pub const CAMERA_FOLLOWS_SLOPE: f32 = 0.42;

/// What the camera is doing this frame.
pub struct Rig {
    pub cam: Camera,
    pub view: Projection,
    /// Where the horizon is, in pixels, and how it is tilted.
    pub sky_y: i32,
    pub roll: f32,
    /// The pitch of the camera and the heading of the sky (the ring's sky follows the tangent of the road, not the shaking camera).
    pub pitch: f32,
    pub sky_dx: f32,
    pub sky_dz: f32,
}

/// Tangential chase rig. The camera follows a short arc around the car while looking further into the corner. Body and
/// scenery use the same eye point. The numbers are those of the 240x135 original; the lens scales with the width so the field
/// of view stays the same, and the picture is anchored at the bottom so the car keeps its place on a taller frame.
pub fn follow(race: &Race, track: &Track, w: i32, h: i32) -> Rig {
    let p = track.sample(race.dist);
    let ahead = track.sample(race.dist + 14.0);
    let garage = race.mode == Mode::Garage;
    let title = race.mode == Mode::Title || garage;
    let speed = if title { 0.63 } else { limit(race.speed / 65.0, 0.0, 1.0) };
    let turn = limit(p.bend * 12.5, -0.85, 1.0);
    let steer = speed * race.steering;
    // the ring: a banked deck. The camera swings less, rolls with the bank and keeps the eye above the tilted road.
    let ring = track.course.is_orbit();
    let tilt = if ring { orbit::tilt(race.dist / SEGMENT) } else { Tilt { c: 1.0, s: 0.0 } };
    let orbit = if title {
        0.53 * (0.00062 * race.timer as f32).cos()
    } else if ring {
        -0.095 * turn * speed + 0.025 * steer
    } else {
        0.274 * turn * speed + 0.070 * steer
    };
    // Counter the swing of the bumper, keeping both tyres clear of the HUD.
    let pan = if title {
        -0.17 * orbit
    } else if ring {
        0.065 * turn * speed - race.side * 0.026
    } else {
        0.14 * orbit + ahead.bend * 0.12 - race.side * 0.032 - steer * 0.022
    };
    let back = if title { 7.12 } else { 6.82 + 0.18 * speed };
    let along = back * orbit.cos();
    let side = race.side * HALF_ROAD;
    let roll = (if ring { -0.49 * tilt.s / tilt.c } else { 0.0 }) - 0.042 * turn * speed - 0.016 * steer;
    let cr = 1.0 / (1.0 + roll * roll).sqrt();
    let eye = if title { 1.67 } else { 2.30 + 0.14 * speed };
    let swing = back * orbit.sin();
    let sr = roll * cr;
    let lateral = if ring { side * tilt.c + swing - eye * sr } else { limit(side + swing, -8.25, 8.25) };
    let yaw = pan - (if ring { swing } else { lateral - side }).atan2(along);
    let (u, vv) = (yaw.sin(), yaw.cos());
    let rise = track.grade(race.dist);
    // The camera follows only part of the slope (the original follows almost all of it, so the car stays flat on screen): on a
    // climb the car rears up against a horizon that sinks, on a descent it dives. The look-ahead term lifts the view just before a
    // crest and lowers it before a dip.
    let pitch = limit(CAMERA_FOLLOWS_SLOPE * rise + 0.12 * (ahead.y - p.y) / 14.0, -0.12, 0.11);
    let cp = 1.0 / (1.0 + pitch * pitch).sqrt();
    let cam = Camera {
        x: p.x - along * p.dx + p.dz * lateral,
        y: p.y - along * rise - side * (if ring { tilt.s } else { bank(p.bend) }) + eye * (if ring { cr } else { 1.0 }),
        z: p.z - along * p.dz - p.dx * lateral,
        dx: p.dx * vv + p.dz * u,
        dz: p.dz * vv - p.dx * u,
        sp: pitch * cp,
        cp,
        sr,
        cr,
    };
    let mut shake = 0;
    let mut bounce = 0;
    if race.hit > 0 && matches!(race.mode, Mode::Racing | Mode::Paused) {
        shake = ((race.elapsed / 33) % 5) as i32 - 2;
    }
    if race.side.abs() > 1.0 && race.speed > 14.0 {
        bounce = ((race.elapsed / 37) % 3) as i32 - 1;
    }
    let sx = w as f32 / 240.0;
    let lens = (if title { 140.0 } else { 133.0 - 6.0 * speed - limit((race.speed - 62.0) * 0.70, 0.0, 11.0) }) * sx;
    let cx = if garage { nearest(179.0 * sx) } else { w / 2 + shake };
    // the ring has its picture 9 px lower (the original does the same): the bank swings the horizon
    let cy = h - nearest((135.0 - ((if title { 61 } else { 49 + if ring { 9 } else { 0 } }) + bounce) as f32) * sx);
    let view = Projection { lens, cx, cy };
    let sky_y = view.cy + nearest(pitch * view.lens / cam.cr);
    let (sky_dx, sky_dz) = if title { (cam.dx, cam.dz) } else { (p.dx, p.dz) };
    Rig { cam, view, sky_y, roll, pitch, sky_dx, sky_dz }
}

/// Where a car at `d` metres along the lap and `side` across the road is, as a body in camera space.
pub fn chassis(race: &Race, track: &Track, cam: &Camera, d: f32, side: f32, player: bool) -> Body {
    let p = track.sample(d);
    let r = transform_row(&p, cam);
    let ring = track.course.is_orbit();
    let section = d / SEGMENT;
    let s = if ring { from_row_tilted(cam, &r, orbit::tilt(section)) } else { from_row(cam, &r, p.bend) };
    let right = unit(s.across);
    let mut pitch = track.grade(d);
    if ring {
        // the car on the side of a banked deck leans along the climb of the bank
        pitch -= side * HALF_ROAD * (orbit::tilt(section + 1.0).s - orbit::tilt(section - 1.0).s) / (2.0 * SEGMENT);
    }
    let forward = cam.rotate(-r.right_z / HALF_ROAD, -pitch, r.right_x / HALF_ROAD);
    let up = unit(crate::gfx::cross(right, forward));
    let forward = crate::gfx::cross(up, right);
    let yaw = if player { race.steering * limit(race.speed * 0.004, 0.0, 0.17) } else { 0.0 };
    let (sn, cs) = yaw.sin_cos();
    Body { pos: s.at(side, 0.0), right: right * cs - forward * sn, up, forward: forward * cs + right * sn }
}

/// The frame position of a point in space (for the HUD to hang things on the car).
pub fn project(view: &Projection, p: V) -> Option<P> {
    (p.z > 0.0).then(|| view.screen(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zeroutrun_core::{Game, Settings};

    #[test]
    fn the_camera_sits_behind_and_above_the_car() {
        let game = Game::new(Settings::default());
        let race = &game.race;
        let rig = follow(race, &game.track, 320, 170);
        let car = chassis(race, &game.track, &rig.cam, race.dist, race.side, true);
        assert!(car.pos.z > 4.0 && car.pos.z < 12.0, "the car is {} m ahead of the eye", car.pos.z);
        assert!(car.pos.y > 0.5, "the car is below the eye ({})", car.pos.y);
        assert!(car.pos.x.abs() < 3.0, "{}", car.pos.x);
        let screen = rig.view.screen(car.pos);
        assert!(screen.x > 60 && screen.x < 260 && screen.y > 60 && screen.y < 170, "{screen:?}");
    }

    #[test]
    fn the_car_stays_in_the_same_place_on_a_taller_frame() {
        let mut game = Game::new(Settings::default());
        game.race.grid();
        let race = &game.race;
        let place = |w, h| {
            let rig = follow(race, &game.track, w, h);
            let car = chassis(race, &game.track, &rig.cam, race.dist, race.side, true);
            let s = rig.view.screen(car.pos);
            (s.x, h - s.y)
        };
        let (a, b) = (place(320, 170), place(320, 240));
        assert_eq!(a.0, b.0);
        assert_eq!(a.1, b.1, "the car keeps its distance from the bottom edge");
    }

    #[test]
    fn the_camera_survives_tiny_and_empty_frames() {
        let mut game = Game::new(Settings::default());
        game.race.grid();
        for mode in [zeroutrun_core::Mode::Title, zeroutrun_core::Mode::Racing, zeroutrun_core::Mode::Garage] {
            game.race.mode = mode;
            for (w, h) in [(0, 0), (0, 10), (10, 0), (1, 1), (4, 4), (30, 170), (320, 4), (320, 170)] {
                let rig = follow(&game.race, &game.track, w, h);
                let car = chassis(&game.race, &game.track, &rig.cam, game.race.dist, game.race.side, true);
                let _ = project(&rig.view, car.pos);
                let _ = project(&rig.view, V { x: 0.0, y: 0.0, z: 5.0 });
                assert!(rig.sky_y.abs() < i32::MAX, "sky_y wraps on {w}x{h}");
            }
        }
    }

    #[test]
    fn a_road_ahead_is_in_front_of_the_camera() {
        let game = Game::new(Settings::default());
        let rig = follow(&game.race, &game.track, 240, 135);
        let base = (game.race.dist / 5.0) as i32 - 2;
        let rows: Vec<_> = (0..10).map(|i| transform_row(game.track.at(base + i), &rig.cam)).collect();
        assert!(
            rows[6].z > rows[4].z && rows[9].z > rows[6].z,
            "sections get further away: {:?}",
            rows.iter().map(|r| r.z).collect::<Vec<_>>()
        );
        assert!(rows[9].right_x > 0.45, "the road is facing us");
    }
}
