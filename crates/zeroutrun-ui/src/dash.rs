// SPDX-License-Identifier: MIT
//! The dash: what the built-in screen shows while the game is on the external one. The circuit seen from above with the six
//! cars on it, and the instruments that would otherwise hide the road: place, lap, time, speed and the boost gauge.

use crate::car::{rival_livery, PAINT_SWATCH};
use crate::frame::{rgb, Color, Frame, P};
use crate::gfx::{AQUA, GOLD, INK, PINK, SNOW};
use crate::hud::{ext_note, map_points, Info};
use crate::text::{centered, clock, slash_box, text, width};
use zeroutrun_core::track::{self, COUNT};
use zeroutrun_core::{Game, Mode, LAPS, RIVALS};

const DEEP: Color = rgb(0x100e2b);
const PANEL: Color = rgb(0x2a204a);
const MUTED: Color = rgb(0xb7b7ff);
const EDGE: Color = rgb(0x4a3a86);

/// A line three pixels thick: the circuit is drawn as a road, with an outline.
fn thick(f: &mut Frame, a: P, b: P, c: Color) {
    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        f.line(P { x: a.x + dx, y: a.y + dy }, P { x: b.x + dx, y: b.y + dy }, c);
    }
}

fn dot_car(f: &mut Frame, p: P, size: i32, c: Color) {
    f.rect(p.x - size / 2 - 1, p.y - size / 2 - 1, size + 2, size + 2, INK);
    f.rect(p.x - size / 2, p.y - size / 2, size, size, c);
}

fn map(f: &mut Frame, game: &Game, x: i32, y: i32, w: i32, h: i32) {
    f.rect(x, y, w, h, DEEP);
    f.rect(x, y, w, 2, AQUA);
    let dots = map_points(game, x + w / 2, y + h / 2 + 1, (w - 16) as f32, (h - 16) as f32);
    let n = COUNT;
    // the outline first, then the road, then what is special about a stretch
    for i in 0..n {
        let (a, b) = (dots[i], dots[(i + 1) % n]);
        for (dx, dy) in [(-1, 0), (2, 0), (0, -1), (0, 2)] {
            f.line(P { x: a.x + dx, y: a.y + dy }, P { x: b.x + dx, y: b.y + dy }, EDGE);
        }
    }
    for i in 0..n {
        let course = game.track.course;
        let c = if course.tunnel(i) {
            AQUA
        } else if course.bridge(i) {
            GOLD
        } else {
            SNOW
        };
        thick(f, dots[i], dots[(i + 1) % n], c);
    }
    // the start line
    let s = dots[0];
    f.rect(s.x - 3, s.y - 3, 7, 7, INK);
    for k in 0..4 {
        f.rect(s.x - 2 + (k % 2) * 2, s.y - 2 + (k / 2) * 2, 2, 2, if (k + k / 2) % 2 == 0 { SNOW } else { INK });
    }
    let at = |dist: f32| dots[((dist / track::SEGMENT).floor() as i64).rem_euclid(n as i64) as usize];
    // the rivals under the player
    for (i, ai) in game.race.ai.iter().enumerate().take(RIVALS) {
        dot_car(f, at(ai.dist), 3, PAINT_SWATCH[rival_livery(i, usize::from(game.settings.paint)) % PAINT_SWATCH.len()]);
    }
    let me = at(game.race.dist);
    f.rect(me.x - 4, me.y - 4, 9, 9, INK);
    f.rect(me.x - 3, me.y - 3, 7, 7, PINK);
    f.rect(me.x - 1, me.y - 1, 3, 3, 0xffff);
}

pub fn render(f: &mut Frame, game: &Game, info: Info) {
    let w = info.lang.words();
    let lang = info.lang;
    let r = &game.race;
    f.clear(DEEP);
    // a band of the sunset colours across the top: the demoscene look of the family
    let bands = [rgb(0x423092), rgb(0xb044aa), rgb(0xff658a), rgb(0xffc574)];
    for (i, c) in bands.iter().enumerate() {
        f.rect(0, i as i32, f.w, 1, *c);
    }
    let left = 118;
    f.rect(0, 4, left, f.h - 4, PANEL);
    let racing = matches!(r.mode, Mode::Racing | Mode::Paused | Mode::Staging | Mode::Results);
    // place
    text(f, 6, 9, w.dash_rank, MUTED, 1, false, lang);
    let place = if racing { format!("{}/{}", r.rank, 1 + RIVALS) } else { "-/-".to_owned() };
    text(f, 6, 20, &place, GOLD, 3, true, lang);
    // lap and time
    text(f, 6, 50, &format!("{} {}/{}", w.lap, r.lap.min(LAPS), LAPS), SNOW, 1, false, lang);
    text(f, 6, 62, &clock(r.elapsed), SNOW, 2, false, lang);
    // the lap times
    for (i, t) in r.lap_time.iter().enumerate() {
        if *t > 0 {
            text(f, 6, 82 + i as i32 * 9, &format!("{} {}", i + 1, clock(*t)), MUTED, 1, false, lang);
        }
    }
    // speed
    slash_box(f, -7, f.h - 50, left - 4, 46, INK);
    text(f, 6, f.h - 45, &format!("{:03}", (r.speed * 3.6 + 0.5) as i32), SNOW, 3, true, lang);
    text(f, 76, f.h - 33, w.dash_speed, GOLD, 1, false, lang);
    // boost gauge
    for i in 0..12 {
        let lit = (i as f32) < r.charge * 12.0;
        slash_box(
            f,
            6 + i * 8,
            f.h - 15,
            7,
            8,
            if lit {
                if r.boost {
                    0xffff
                } else {
                    AQUA
                }
            } else {
                rgb(0x483865)
            },
        );
    }
    if r.best_known() {
        text(f, 6, f.h - 57, &format!("{} {}", w.best, clock(r.best)), GOLD, 1, false, lang);
    }
    map(f, game, left + 4, 6, f.w - left - 8, f.h - 10);
    if game.settings.telemetry {
        let s = format!("{:02}FPS {:2}.{}MS", info.fps % 100, info.draw_us / 1000, (info.draw_us / 100) % 10);
        text(f, f.w - 8 - width(&s, 1, lang), 10, &s, AQUA, 1, false, lang);
    }
    if r.muted {
        centered(f, left + (f.w - left) / 2, f.h - 16, w.mute, PINK, 1, lang);
    }
    ext_note(f, info.ext, w, lang);
}
