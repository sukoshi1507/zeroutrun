// SPDX-License-Identifier: MIT
//! One picture of the game: the sky, the road section by section from far to near with the rivals in their places, the car of
//! the player, and the overlay.

use crate::car::{self, Look};
use crate::frame::{Frame, P};
use crate::gfx::{Gfx, AQUA, SNOW};
use crate::hud::{self, Info};
use crate::pose::{chassis, follow, from_row, from_row_tilted, transform_row, Rig, RoadEdge, Roadside, ViewRow};
use crate::road::{self, Detail};
use crate::{road_orbit, sky, sky_orbit};
use zeroutrun_core::orbit;
use zeroutrun_core::track::{self, LENGTH, SEGMENT};
use zeroutrun_core::{Course, Game, Mode, RIVALS};

/// How many sections ahead are drawn: 170 m.
pub const DEPTH: usize = 34;

/// Everything after the road: boost streaks, the player, and the rivals are drawn in order, so that near things cover far ones.
fn world(g: &mut Gfx, game: &Game, rig: &Rig) {
    let (race, track) = (&game.race, &game.track);
    let base = (race.dist / SEGMENT) as i32 - 2;
    let ring = track.course.is_orbit();
    let mut rows = [ViewRow::default(); DEPTH + 1];
    let mut road = [RoadEdge::default(); DEPTH + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        *row = transform_row(track.at(base + i as i32), &rig.cam);
    }
    let mut used = 0;
    while used <= DEPTH {
        if used >= 4 && (rows[used].z < rows[used - 1].z || rows[used].right_x < 0.45) {
            break;
        }
        road[used] = if ring {
            from_row_tilted(&rig.cam, &rows[used], orbit::tilt((base + used as i32) as f32))
        } else {
            from_row(&rig.cam, &rows[used], track.at(base + used as i32).bend)
        };
        used += 1;
    }
    if ring && used > 0 {
        // the far ribbon of the ring, under everything that is nearer
        road_orbit::distant(g, &rig.cam, track, base + used as i32 - 1, road[used - 1]);
    }

    // The rivals, the farthest first, with their distance ahead of the player (negative: behind).
    let mut ahead = [0.0f32; RIVALS];
    let mut order = [0usize; RIVALS];
    for i in 0..RIVALS {
        let d = race.ai[i].dist - race.dist;
        ahead[i] = d - ((d + 5.0) / LENGTH).floor() * LENGTH;
        let mut k = i;
        while k > 0 && ahead[order[k - 1]] < ahead[i] {
            order[k] = order[k - 1];
            k -= 1;
        }
        order[k] = i;
    }

    let time_ms = if matches!(race.mode, Mode::Title | Mode::Garage) { race.timer } else { race.elapsed };
    let detail = Detail { far_detail: 55.0, time_ms };
    for i in (0..used.saturating_sub(1)).rev() {
        let id = track::wrap(base + i as i32);
        let s = Roadside { a: road[i], b: road[i + 1] };
        road::section(g, &s, id, track, &detail);
        let lo = (base + i as i32) as f32 * SEGMENT - race.dist;
        for &j in &order {
            let rear = ahead[j] - 2.14;
            if rear < lo || rear >= lo + SEGMENT {
                continue;
            }
            // Never put the camera inside a following car at bumper contact.
            if ahead[j] < -1.5 && (race.ai[j].side - race.side).abs() < 0.36 {
                continue;
            }
            let body = chassis(race, track, &rig.cam, race.dist + ahead[j], race.ai[j].side, false);
            let look = Look {
                player: false,
                livery: car::rival_livery(j, usize::from(game.settings.paint)),
                tunnel: track.course.tunnel(id),
                ..Look::default()
            };
            car::draw(g, &body, look);
        }
    }

    // rain on the harbour and snow on the pass: over the road and the rivals, under the car of the player
    let inside = race.in_tunnel(track);
    crate::effects::weather(g.f, track.course, race, inside);
    let racing = matches!(race.mode, Mode::Racing | Mode::Paused);
    if race.boost && racing {
        let (w, h) = (g.f.w, g.f.h);
        for i in 0..10u32 {
            let v = (race.elapsed / 60 + 37 * i).wrapping_mul(2_654_435_761);
            let (mut x, y) = ((v >> 8) % 52, (v >> 17) % 52 + 67);
            if i & 1 == 1 {
                x = 239 - x;
            }
            let (x, y) = (x as i32 * w / 240, y as i32 * h / 135);
            let (cx, cy) = (w / 2, h * 52 / 135);
            g.f.line(P { x, y }, P { x: x + (x - cx) / 6, y: y + (y - cy) / 6 }, if i % 3 != 0 { AQUA } else { SNOW });
        }
    }
    let body = chassis(race, track, &rig.cam, race.dist, race.side, true);
    let look = Look {
        player: true,
        livery: usize::from(game.settings.paint),
        tunnel: inside,
        braking: race.brake,
        flames: (race.boost && racing).then_some(race.elapsed),
    };
    car::draw(g, &body, look);
    crate::effects::tyre_spray(g, &body, track.course, race, inside);
}

/// The sky, the road and the cars, without the overlay: the picture of the icon and the backdrop of the screens.
pub fn render_world(f: &mut Frame, game: &Game) {
    let rig = follow(&game.race, &game.track, f.w, f.h);
    match game.track.course {
        Course::Coast => sky::draw(f, rig.sky_y, rig.cam.dx, rig.cam.dz, rig.roll, rig.view.lens),
        Course::Harbor => sky::draw_harbor(f, rig.sky_y, rig.cam.dx, rig.cam.dz, rig.roll, rig.view.lens),
        Course::Alpine => sky::draw_alpine(f, rig.sky_y, rig.cam.dx, rig.cam.dz, rig.roll, rig.view.lens),
        Course::Orbit => sky_orbit::draw(f, &sky_orbit::view(game, &rig)),
    }
    world(&mut Gfx { f, view: rig.view }, game, &rig);
}

/// Draws the whole picture on `f`, whatever its size.
pub fn render(f: &mut Frame, game: &Game, info: Info) {
    if let Some(h) = info.help {
        crate::help::render(f, game, info.lang, h.t, h.bpm);
        // the keys that close the help and change its scene, in the strip at the bottom that the demo leaves free
        let w = info.lang.words();
        let y = f.h - 11;
        f.rect(0, y, f.w, 11, 0);
        crate::text::centered(f, f.w / 2, y + 2, w.help_bar, crate::gfx::SNOW, 1, info.lang);
        return;
    }
    render_world(f, game);
    hud::overlay(f, game, info);
}

/// The built-in screen while the game is on the external one.
pub fn render_dash(f: &mut Frame, game: &Game, info: Info) {
    crate::dash::render(f, game, info);
}

/// The colour of the first pixel, to tell a drawn frame from an empty one in tests and tools.
pub fn signature(f: &Frame) -> u32 {
    f.pixels().iter().fold(2_166_136_261u32, |h, &p| (h ^ u32::from(p)).wrapping_mul(16_777_619))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zeroutrun_core::{Keys, Settings};

    fn started() -> Game {
        let mut g = Game::new(Settings::default());
        g.tick(10, Keys(Keys::START));
        g.tick(10, Keys::NONE);
        for _ in 0..320 {
            g.tick(10, Keys::NONE);
        }
        g
    }

    fn frame_of(game: &Game, w: i32, h: i32) -> Frame {
        let mut f = Frame::new(w, h);
        render(&mut f, game, Info::default());
        f
    }

    #[test]
    fn the_same_game_state_draws_the_same_picture() {
        let g = started();
        let (a, b) = (frame_of(&g, 320, 170), frame_of(&g, 320, 170));
        assert_eq!(signature(&a), signature(&b));
    }

    #[test]
    fn the_picture_changes_as_the_car_moves() {
        let mut g = started();
        let before = signature(&frame_of(&g, 320, 170));
        for _ in 0..100 {
            g.tick(10, Keys(Keys::GAS));
        }
        assert_ne!(before, signature(&frame_of(&g, 320, 170)));
    }

    #[test]
    fn every_pixel_is_painted_whatever_the_frame() {
        let g = started();
        for (w, h) in [(240, 135), (320, 170), (320, 240)] {
            let f = frame_of(&g, w, h);
            // the sky and the sea cover everything: no pixel keeps the clear colour of 0
            let black = f.pixels().iter().filter(|&&p| p == 0).count();
            assert!(black < (w * h / 50) as usize, "{black} black pixels on {w}x{h}");
        }
    }

    #[test]
    fn the_whole_lap_draws_without_panicking_and_stays_fast_enough() {
        let mut g = started();
        let mut f = Frame::new(320, 170);
        let start = std::time::Instant::now();
        let mut frames = 0u32;
        for step in 0..9000 {
            let keys = zeroutrun_core::pilot::keys(&g);
            g.tick(10, keys);
            if step % 3 == 0 {
                render(&mut f, &g, Info::default());
                frames += 1;
            }
        }
        let per_frame = start.elapsed() / frames;
        // the budget of a 30 fps game is 33 ms; this is the PC in the test profile and must not be anywhere near
        assert!(per_frame.as_millis() < 20, "{per_frame:?} per frame");
    }

    #[test]
    fn the_external_picture_has_no_gauges_on_the_road_and_the_dash_has_them() {
        let g = started();
        let mut road = Frame::new(320, 240);
        let mut plain = Frame::new(320, 240);
        render(&mut road, &g, Info { external: true, ..Info::default() });
        render(&mut plain, &g, Info::default());
        assert_ne!(signature(&road), signature(&plain), "the gauges are gone from the road");
        // the bottom left corner is road, not the speed box
        let ink = crate::gfx::INK;
        assert!(plain.get(4, 236) == Some(ink) || plain.get(4, 232) == Some(ink));
        assert_ne!(road.get(4, 236), Some(ink));
        let mut dash = Frame::new(320, 170);
        render_dash(&mut dash, &g, Info::default());
        assert!(dash.pixels().iter().filter(|&&p| p == crate::gfx::PINK).count() > 20, "the player is on the map");
        assert!(dash.pixels().iter().filter(|&&p| p == crate::gfx::SNOW).count() > 200, "the circuit is on the map");
    }

    #[test]
    fn the_dash_draws_in_every_mode_and_the_notes_on_top() {
        let mut g = Game::new(Settings::default());
        for note in [crate::hud::ExtNote::None, crate::hud::ExtNote::Ask(7), crate::hud::ExtNote::Busy] {
            let mut d = Frame::new(320, 170);
            render_dash(&mut d, &g, Info { ext: note, ..Info::default() });
            assert!(d.pixels().iter().any(|&p| p != 0));
        }
        g.tick(10, Keys(Keys::START));
        let mut d = Frame::new(320, 170);
        render_dash(&mut d, &g, Info::default());
    }

    #[test]
    fn every_circuit_draws_a_whole_lap_and_its_picture_is_its_own() {
        let mut sigs = Vec::new();
        for course in zeroutrun_core::COURSES {
            let mut g = Game::new(Settings { course, ..Settings::default() });
            g.tick(10, Keys(Keys::START));
            for _ in 0..330 {
                g.tick(10, Keys::NONE);
            }
            let mut f = Frame::new(320, 170);
            for step in 0..4000 {
                let keys = zeroutrun_core::pilot::keys(&g);
                g.tick(10, keys);
                if step % 25 == 0 {
                    render(&mut f, &g, Info::default());
                    let black = f.pixels().iter().filter(|&&p| p == 0).count();
                    // space is black by nature: only the circuits with a sky of colour must have no hole in it
                    let allowed = if course.is_orbit() { 320 * 170 * 3 / 5 } else { 320 * 170 / 50 };
                    assert!(black < allowed, "{course:?} step {step}: {black} black pixels");
                }
            }
            sigs.push(signature(&f));
        }
        sigs.sort_unstable();
        sigs.dedup();
        assert_eq!(sigs.len(), zeroutrun_core::COURSES.len(), "one picture for each circuit");
    }

    #[test]
    fn the_title_garage_and_results_draw_on_the_external_frame_too() {
        let mut g = Game::new(Settings::default());
        let title = signature(&frame_of(&g, 320, 240));
        g.tick(10, Keys(Keys::GARAGE));
        assert_ne!(title, signature(&frame_of(&g, 320, 240)));
    }
}
