// SPDX-License-Identifier: MIT
//! Rain and snow over the picture, and the spray of flecks from the tyres: ported from Sunset Rush (MIT, gogoag),
//! `weather()` and `tyreSpray()` of `scene.cpp`.
//!
//! Both are pure functions of the race state: the phase of every particle comes from the integer hash of its index and
//! from `race.elapsed` (or `race.timer` on the title and garage), so a paused game freezes them.

use crate::frame::{blend565, rgb, Frame, P};
use crate::gfx::{nearest, Gfx, GOLD, SNOW};
use crate::pose::Body;
use zeroutrun_core::{Course, Mode, Race};

/// Rain on the harbour, snow on the alpine pass, nothing on the coast or inside a tunnel. Positions are computed in the
/// 240x135 space of the original and scaled to the frame.
pub fn weather(f: &mut Frame, course: Course, race: &Race, in_tunnel: bool) {
    if matches!(course, Course::Coast | Course::Orbit) || in_tunnel {
        return;
    }
    let flakes = course == Course::Alpine;
    let time = if matches!(race.mode, Mode::Title | Mode::Garage) { race.timer } else { race.elapsed };
    let sx = f.w as f32 / 240.0;
    let sy = f.h as f32 / 135.0;
    for i in 1..=54u32 {
        let seed = i.wrapping_mul(2_654_435_761);
        let depth = 2 + (seed >> 28) as i32;
        // The distance term moves the drops with the car, so they do not stick to the screen.
        let drift = (race.dist * depth as f32 * 0.12) as u32;
        let x = (((seed >> 8).wrapping_add(time / if flakes { 83 } else { 35 }).wrapping_add(drift)) % 251) as i32
            - 6
            - nearest(3.0 * race.steering);
        let y = (((seed >> 4).wrapping_add(time.wrapping_mul(depth as u32) / if flakes { 330 } else { 68 })) % 145) as i32 - 5;
        let (fx, fy) = (nearest(x as f32 * sx), nearest(y as f32 * sy));
        if flakes {
            f.dot(fx, fy, SNOW);
            if depth > 13 {
                f.dot(nearest((x + 1) as f32 * sx), fy, 0xffff);
                f.dot(fx, nearest((y + 1) as f32 * sy), rgb(0xbadfff));
            }
        } else {
            let a = P { x: fx, y: fy };
            let b = P { x: nearest((x - 1) as f32 * sx), y: nearest((y + depth / 4) as f32 * sy) };
            f.line(a, b, if depth > 12 { rgb(0x818ec3) } else { rgb(0x4a548e) });
        }
    }
}

/// Flecks from the two tyre contact patches: dirt when off the road, water on the wet harbour road, smoke while braking
/// hard, and sparks after a hit. Nothing in the modes other than racing and paused, or below 12 m/s.
pub fn tyre_spray(g: &mut Gfx, body: &Body, course: Course, race: &Race, in_tunnel: bool) {
    if !matches!(race.mode, Mode::Racing | Mode::Paused) || race.speed < 12.0 {
        return;
    }
    let dirt = race.side.abs() > 1.0;
    let skid = race.brake && race.speed > 37.0;
    let wet = course == Course::Harbor && !in_tunnel;
    if !dirt && !skid && !wet && race.hit <= 0 {
        return;
    }
    // on the ring the deck throws sparks when a wheel leaves it, not dirt
    let spark = race.hit > 80 || (dirt && course.is_orbit());
    let n: i32 = if spark {
        11
    } else if dirt {
        8
    } else if skid {
        6
    } else {
        4
    };
    let (w, h) = (g.f.w, g.f.h);
    for sign in [-1i32, 1] {
        for i in 0..n {
            let seed = (i as u32 + 13 * (sign + 1) as u32).wrapping_mul(0x9e37_79b9);
            let t = ((race.elapsed.wrapping_add(seed >> 18)) % 270) as f32 * 0.0037;
            let a = ((seed >> 8) & 15) as f32 * 0.0667;
            let v = body.at(
                sign as f32 * (0.94 + (0.36 + a) * t),
                0.08 + t * (1.0 - t) * if spark { 2.9 } else { 0.82 },
                -1.39 - t * (1.4 + 1.7 * a),
            );
            if v.z < 1.5 {
                continue;
            }
            let p = g.view.screen(v);
            if p.x < 0 || p.y < 0 || p.x >= w || p.y >= h {
                continue;
            }
            if spark {
                let c = if i % 2 != 0 { GOLD } else { rgb(0xff8240) };
                g.f.line(p, P { x: p.x + sign * (i % 3), y: p.y + i % 4 }, c);
                g.f.dot(p.x, p.y, SNOW);
            } else {
                let idx = (p.y * w + p.x) as usize;
                let bg = g.f.pixels()[idx];
                let c = if dirt && course != Course::Alpine { rgb(0xffb26e) } else { rgb(0xc9efff) };
                g.f.pixels_mut()[idx] = blend565(bg, c, if wet { 11 } else { 19 });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pose::{chassis, follow};
    use zeroutrun_core::{Game, Settings, Track};

    fn racing(elapsed: u32) -> Race {
        Race { mode: Mode::Racing, elapsed, timer: elapsed, dist: 40.0, speed: 40.0, steering: 0.1, ..Race::new() }
    }

    fn weather_frame(course: Course, race: &Race, w: i32, h: i32, in_tunnel: bool) -> Frame {
        let mut f = Frame::new(w, h);
        f.clear(rgb(0x87ceeb));
        weather(&mut f, course, race, in_tunnel);
        f
    }

    fn spray_frame(course: Course, race: &Race, in_tunnel: bool) -> Frame {
        let mut f = Frame::new(240, 135);
        f.clear(rgb(0x203040));
        let track = Track::new(course);
        let rig = follow(race, &track, f.w, f.h);
        let body = chassis(race, &track, &rig.cam, race.dist, race.side, true);
        let mut g = Gfx { f: &mut f, view: rig.view };
        tyre_spray(&mut g, &body, course, race, in_tunnel);
        f
    }

    #[test]
    fn the_coast_has_no_weather() {
        let race = racing(1234);
        let f = weather_frame(Course::Coast, &race, 320, 170, false);
        assert!(f.pixels().iter().all(|&p| p == rgb(0x87ceeb)));
    }

    #[test]
    fn the_harbour_has_rain_and_the_pass_has_snow() {
        for course in [Course::Harbor, Course::Alpine] {
            let race = racing(1234);
            let f = weather_frame(course, &race, 320, 170, false);
            let changed = f.pixels().iter().filter(|&&p| p != rgb(0x87ceeb)).count();
            assert!(changed > 30, "{course:?}: only {changed} pixels changed");
        }
    }

    #[test]
    fn a_tunnel_has_no_weather() {
        for course in [Course::Harbor, Course::Alpine] {
            let race = racing(1234);
            let f = weather_frame(course, &race, 240, 135, true);
            assert!(f.pixels().iter().all(|&p| p == rgb(0x87ceeb)), "{course:?}");
        }
    }

    #[test]
    fn the_same_state_gives_the_same_picture_and_time_moves_it() {
        let race = racing(1000);
        let a = weather_frame(Course::Harbor, &race, 320, 170, false);
        let b = weather_frame(Course::Harbor, &race, 320, 170, false);
        assert_eq!(a.pixels(), b.pixels());
        let later = racing(1400);
        let c = weather_frame(Course::Harbor, &later, 320, 170, false);
        assert_ne!(a.pixels(), c.pixels());
    }

    #[test]
    fn the_title_uses_the_mode_timer() {
        let mut a = racing(500);
        a.mode = Mode::Title;
        let mut b = a.clone();
        b.elapsed = 9999;
        assert_eq!(
            weather_frame(Course::Alpine, &a, 240, 135, false).pixels(),
            weather_frame(Course::Alpine, &b, 240, 135, false).pixels(),
            "elapsed does not drive the weather on the title"
        );
        b.timer = 900;
        assert_ne!(
            weather_frame(Course::Alpine, &a, 240, 135, false).pixels(),
            weather_frame(Course::Alpine, &b, 240, 135, false).pixels(),
            "timer does"
        );
    }

    #[test]
    fn every_frame_size_draws_weather_without_panicking() {
        for (w, h) in [(240, 135), (320, 170), (320, 240), (60, 40)] {
            for course in [Course::Harbor, Course::Alpine] {
                for elapsed in [0, 1, 777, 100_000] {
                    let race = racing(elapsed);
                    let f = weather_frame(course, &race, w, h, false);
                    assert_eq!(f.pixels().len(), (w * h) as usize);
                }
            }
        }
    }

    #[test]
    fn weather_is_fast_enough() {
        let race = racing(1234);
        let mut f = Frame::new(320, 240);
        let n = 20_000u32;
        // warm up
        for _ in 0..100 {
            weather(&mut f, Course::Alpine, &race, false);
        }
        let start = std::time::Instant::now();
        for _ in 0..n {
            weather(&mut f, Course::Alpine, &race, false);
        }
        let per = start.elapsed().as_nanos() as f64 / f64::from(n);
        println!("weather: {:.3} us per call ({:.5} ms)", per / 1000.0, per / 1_000_000.0);
        assert!(per < 1_000_000.0, "{per} ns per call");
    }

    #[test]
    fn driving_on_the_coast_road_raises_no_spray() {
        let race = racing(1000);
        let f = spray_frame(Course::Coast, &race, false);
        assert!(f.pixels().iter().all(|&p| p == rgb(0x203040)));
    }

    #[test]
    fn off_the_road_raises_dirt() {
        let mut race = racing(1000);
        race.side = 1.05;
        let f = spray_frame(Course::Coast, &race, false);
        let changed = f.pixels().iter().filter(|&&p| p != rgb(0x203040)).count();
        assert!(changed > 0, "no flecks off the road");
    }

    #[test]
    fn hard_braking_raises_spray() {
        let mut race = racing(1000);
        race.brake = true;
        race.speed = 40.0;
        let f = spray_frame(Course::Coast, &race, false);
        let changed = f.pixels().iter().filter(|&&p| p != rgb(0x203040)).count();
        assert!(changed > 0, "no flecks while braking");
        race.speed = 35.0;
        let slow = spray_frame(Course::Coast, &race, false);
        assert!(slow.pixels().iter().all(|&p| p == rgb(0x203040)), "gentle braking stays dry");
    }

    #[test]
    fn the_wet_harbour_road_raises_spray_but_not_in_a_tunnel() {
        let race = racing(1000);
        let wet = spray_frame(Course::Harbor, &race, false);
        assert!(wet.pixels().iter().any(|&p| p != rgb(0x203040)));
        let dry = spray_frame(Course::Harbor, &race, true);
        assert!(dry.pixels().iter().all(|&p| p == rgb(0x203040)));
    }

    #[test]
    fn a_hit_raises_sparks_and_no_spray_in_the_title() {
        let mut hit = racing(1000);
        hit.hit = 200;
        let sparks = spray_frame(Course::Coast, &hit, false);
        let mut dirt = racing(1000);
        dirt.side = 1.05;
        let flecks = spray_frame(Course::Coast, &dirt, false);
        assert!(sparks.pixels().iter().any(|&p| p != rgb(0x203040)));
        assert_ne!(sparks.pixels(), flecks.pixels(), "sparks look different from flecks");
        // gold and orange sparks are on screen
        assert!(sparks.pixels().contains(&GOLD) || sparks.pixels().contains(&rgb(0xff8240)) || sparks.pixels().contains(&SNOW));

        hit.mode = Mode::Title;
        let title = spray_frame(Course::Coast, &hit, false);
        assert!(title.pixels().iter().all(|&p| p == rgb(0x203040)), "nothing on the title");
        dirt.mode = Mode::Paused;
        assert!(spray_frame(Course::Coast, &dirt, false).pixels().iter().any(|&p| p != rgb(0x203040)));
    }

    #[test]
    fn a_started_game_draws_weather_on_the_harbour() {
        let mut game = Game::new(Settings { course: Course::Harbor, ..Settings::default() });
        game.tick(10, zeroutrun_core::Keys(zeroutrun_core::Keys::START));
        let mut f = Frame::new(320, 170);
        f.clear(rgb(0x87ceeb));
        weather(&mut f, game.track.course, &game.race, game.race.in_tunnel(&game.track));
        assert!(f.pixels().iter().any(|&p| p != rgb(0x87ceeb)));
    }
}
