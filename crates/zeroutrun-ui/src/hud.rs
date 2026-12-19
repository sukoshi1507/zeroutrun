// SPDX-License-Identifier: MIT
//! What is drawn over the road: the title, the garage, the HUD of a race, the pause, the banners and the results.
//!
//! Positions are relative to the edges and the middle of the frame, so the same code serves the 320x170 screen and the 320x240
//! external one. The layout follows Sunset Rush (MIT, gogoag).

use crate::car::{PAINT_NAMES, PAINT_SWATCH};
use crate::frame::{rgb, Color, Frame, P};
use crate::gfx::{AQUA, GOLD, INK, PINK, SNOW};
use crate::text::{centered, clock, logo, right_aligned, slash_box, text, width, Lang, Words};
use zeroutrun_core::game::GARAGE_ROWS;
use zeroutrun_core::track::COUNT;
use zeroutrun_core::{Game, Mode, LAPS, RIVALS};

const DEEP: Color = rgb(0x100e2b);
const PANEL: Color = rgb(0x2a204a);
const MUTED: Color = rgb(0xb7b7ff);

/// What is to be said about the external screen on the built-in one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExtNote {
    #[default]
    None,
    /// The panel is starting.
    Starting,
    /// The test bands are on the external screen: do you see them? Seconds left.
    Ask(u64),
    Unavailable,
    Busy,
    Lost,
    Back,
}

/// The help is open: where its demo is, in seconds from the start of the music, and the tempo of that music.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HelpAt {
    pub t: f32,
    pub bpm: f32,
}

/// What the HUD needs besides the game: the language and the measures of the frame rate.
#[derive(Clone, Copy, Debug, Default)]
pub struct Info {
    /// The help demo takes the whole picture.
    pub help: Option<HelpAt>,
    /// The game is drawn for the external screen: the gauges are not on the road, they are on the dash of the built-in screen.
    pub external: bool,
    pub ext: ExtNote,
    pub lang: Lang,
    /// Frames drawn in the last second and the mean time to draw one, in microseconds.
    pub fps: u32,
    pub draw_us: u32,
}

/// The points of the circuit on the minimap, centred on `(cx, cy)` and fitted in a box of `bw` by `bh` pixels.
pub(crate) fn map_points(game: &Game, cx: i32, cy: i32, bw: f32, bh: f32) -> Vec<P> {
    let pts = &game.track.points;
    let (mut x0, mut x1, mut z0, mut z1) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for p in pts.iter() {
        x0 = x0.min(p.x);
        x1 = x1.max(p.x);
        z0 = z0.min(p.z);
        z1 = z1.max(p.z);
    }
    let k = (bw / (x1 - x0)).min(bh / (z1 - z0));
    pts.iter().map(|p| P { x: cx + ((p.x - (x1 + x0) / 2.0) * k) as i32, y: cy - ((p.z - (z1 + z0) / 2.0) * k) as i32 }).collect()
}

fn minimap(f: &mut Frame, game: &Game, cx: i32, cy: i32, preview: bool) {
    let (bw, bh) = if preview { (64.0, 32.0) } else { (40.0, 28.0) };
    let dots = map_points(game, cx, cy, bw, bh);
    for i in (0..COUNT).step_by(2) {
        let (a, b) = (dots[i], dots[(i + 2) % COUNT]);
        f.rect(a.x - 1, a.y - 1, 3, 3, INK);
        f.line(a, b, INK);
    }
    for i in (0..COUNT).step_by(2) {
        f.line(dots[i], dots[(i + 2) % COUNT], if preview { AQUA } else { SNOW });
    }
    if preview {
        let p = dots[0];
        f.rect(p.x - 2, p.y - 2, 5, 5, PINK);
        f.dot(p.x, p.y, SNOW);
        return;
    }
    for ai in &game.race.ai {
        let p = dots[((ai.dist / 5.0) as usize) % COUNT];
        f.rect(p.x - 1, p.y - 1, 3, 3, GOLD);
    }
    let me = dots[((game.race.dist / 5.0) as usize) % COUNT];
    f.rect(me.x - 3, me.y - 3, 7, 7, INK);
    f.rect(me.x - 2, me.y - 2, 5, 5, PINK);
    f.dot(me.x, me.y, 0xffff);
}

fn banner(f: &mut Frame, s: &str, fg: Color) {
    let n = width(s, 1) + 20;
    let y = f.h * 25 / 135;
    slash_box(f, f.w / 2 - n / 2, y, n, 13, INK);
    centered(f, f.w / 2, y + 3, s, fg, 1);
}

fn title(f: &mut Frame, game: &Game, w: &Words) {
    let scale = (f.w / 60).max(3);
    let (cx, y) = (f.w / 2, f.h * 6 / 135);
    let tones_a = [SNOW, SNOW, rgb(0x82f0ff), rgb(0x35a5ef)];
    let tones_b = [rgb(0xffef91), GOLD, rgb(0xff9348), PINK];
    let (a, b) = ("ZER", "OUTRUN");
    logo(f, cx - width(a, scale) / 2 - scale * 2, y, a, scale, tones_a, INK);
    logo(f, cx - width(b, scale) / 2 + scale * 2, y + 7 * scale + 4, b, scale, tones_b, INK);
    let ty = y + 14 * scale + 10;
    for k in 0..3 {
        slash_box(f, cx - 58 + 5 * k, ty + k * 6, 25 - 5 * k, 4, [SNOW, GOLD, PINK][k as usize]);
    }
    let by = f.h - 18;
    let left = width(w.c_garage, 1) + 36;
    slash_box(f, 11, by, left, 15, INK);
    slash_box(f, 15, by + 2, 18, 11, AQUA);
    text(f, 21, by + 4, "C", INK, 1, false);
    text(f, 39, by + 4, w.c_garage, SNOW, 1, false);
    let rw = width(w.enter, 1) + width(w.race, 1) + 38;
    let rx = f.w - rw - 11;
    slash_box(f, rx, by, rw, 15, INK);
    slash_box(f, rx + 5, by + 2, width(w.enter, 1) + 8, 11, GOLD);
    text(f, rx + 11, by + 4, w.enter, INK, 1, false);
    text(f, rx + 22 + width(w.enter, 1), by + 4, w.race, SNOW, 1, false);
    if (game.race.clock / 450) & 1 == 1 {
        let ax = rx + rw - 12;
        f.tri(P { x: ax, y: by + 3 }, P { x: ax, y: by + 13 }, P { x: ax + 7, y: by + 8 }, GOLD);
    }
    text(f, 8, 8, w.ext_hint, SNOW, 1, false);
    if game.settings.best_here() > 0 {
        let s = format!("{} {}", w.best, clock(game.settings.best_here()));
        let bw = width(&s, 1) + 22;
        slash_box(f, f.w - bw - 6, 4, bw, 13, INK);
        text(f, f.w - bw + 6, 7, &s, GOLD, 1, false);
    }
}

fn garage(f: &mut Frame, game: &Game, w: &Words) {
    let labels = [w.track, w.paint, w.stats];
    let paint = usize::from(game.settings.paint) % PAINT_NAMES.len();
    let values = [game.settings.course.name(), PAINT_NAMES[paint], if game.settings.telemetry { w.on } else { w.off }];
    // wide enough for the longest circuit name between its two arrows
    let value_x = 10 + width("PEINTURE", 1) + 8;
    let widest_name = zeroutrun_core::COURSES.iter().map(|c| width(c.name(), 1)).max().unwrap_or(0);
    let (px, py, pw) = (4, 4, 133.max(value_x + widest_name + 16).min(f.w * 3 / 5));
    f.rect(px, py, pw, 107, DEEP);
    f.rect(px, py, pw, 2, PINK);
    text(f, 11, 10, w.garage, SNOW, 2, true);
    for i in 0..3 {
        slash_box(f, pw - 30 + i * 9, 10, 8, 13, [PINK, GOLD, AQUA][i as usize]);
    }
    for i in 0..GARAGE_ROWS {
        let y = 29 + i as i32 * 16;
        let hot = i == game.selection;
        let fg = if hot { DEEP } else { SNOW };
        f.rect(7, y, pw - 6, 14, if hot { AQUA } else { PANEL });
        text(f, 10, y + 4, labels[i], if hot { DEEP } else { MUTED }, 1, false);
        let vx = 10 + width("PEINTURE", 1) + 8;
        if hot {
            f.tri(P { x: vx - 4, y: y + 3 }, P { x: vx - 4, y: y + 11 }, P { x: vx - 8, y: y + 7 }, DEEP);
            f.tri(P { x: 7 + pw - 12, y: y + 3 }, P { x: 7 + pw - 12, y: y + 11 }, P { x: 7 + pw - 8, y: y + 7 }, DEEP);
        }
        text(f, vx, y + 4, values[i], fg, 1, false);
        if i == 1 {
            slash_box(f, pw - 32, y + 2, 21, 10, DEEP);
            slash_box(f, pw - 30, y + 3, 17, 8, PAINT_SWATCH[paint]);
        }
    }
    text(f, 11, 98, w.row_hint, MUTED, 1, false);
    text(f, 11 + width(w.row_hint, 1) + 12, 98, w.select_hint, GOLD, 1, false);
    let (mx, mw) = (pw + 11, f.w - pw - 15);
    f.rect(mx, 4, mw, 53, DEEP);
    f.rect(mx, 4, mw, 2, AQUA);
    minimap(f, game, mx + mw / 2, 28, true);
    text(f, mx + 6, 46, w.best, GOLD, 1, false);
    let best = if game.settings.best_here() > 0 { clock(game.settings.best_here()) } else { "--:--.--".to_owned() };
    right_aligned(f, mx + mw - 6, 46, &best, SNOW, 1);
    let by = f.h - 18;
    f.rect(0, by, f.w, 18, DEEP);
    text(f, 8, by + 6, w.c_back, MUTED, 1, false);
    text(f, 12 + width(w.c_back, 1) + 6, by + 6, w.three_laps, AQUA, 1, false);
    let label = if game.can_resume() { w.resume } else { w.new_race };
    let bw = width(label, 1) + 28;
    slash_box(f, f.w - bw - 4, by + 2, bw, 14, GOLD);
    text(f, f.w - bw + 8, by + 6, label, DEEP, 1, false);
}

fn race_hud(f: &mut Frame, game: &Game, w: &Words, info: Info) {
    let r = &game.race;
    let h = f.h;
    if info.external {
        blind_spots(f, game);
        return;
    }
    slash_box(f, -5, 0, 53, 20, INK);
    text(f, 4, 3, &format!("{}/{}", r.rank, 1 + RIVALS), GOLD, 2, true);
    let lap = format!("{} {}/{}", w.lap, r.lap, LAPS);
    let lw = width(&lap, 1) + 14;
    slash_box(f, 44, 0, lw, 13, INK);
    text(f, 48, 3, &lap, SNOW, 1, false);
    slash_box(f, f.w - 58, 0, 64, 13, INK);
    text(f, f.w - 51, 3, &clock(r.elapsed), SNOW, 1, false);
    slash_box(f, -7, h - 32, 80, 32, INK);
    text(f, 4, h - 28, &format!("{:03}", (r.speed * 3.6 + 0.5) as i32), SNOW, 2, true);
    text(f, 42, h - 21, "KM/H", GOLD, 1, false);
    for i in 0..12 {
        let lit = (i as f32) < r.charge * 12.0;
        slash_box(
            f,
            4 + i * 5,
            h - 10,
            5,
            6,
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
    minimap(f, game, f.w - 25, h - 23, false);
    blind_spots(f, game);
    if game.settings.telemetry {
        let s = format!("{:02}FPS {:2}.{}MS", info.fps % 100, info.draw_us / 1000, (info.draw_us / 100) % 10);
        let bw = width(&s, 1) + 16;
        slash_box(f, f.w / 2 - bw / 2, 0, bw, 13, INK);
        text(f, f.w / 2 - bw / 2 + 6, 3, &s, AQUA, 1, false);
    }
    if r.muted {
        text(f, 5, 23, w.mute, INK, 1, false);
    }
}

/// Arrows on the edge for cars at the rear quarter.
fn blind_spots(f: &mut Frame, game: &Game) {
    let (r, h) = (&game.race, f.h);
    if r.mode == Mode::Racing {
        // Cars at the rear quarter leave the chase camera before their front wheels have cleared us. Mark that side until it
        // is free.
        for ai in &r.ai {
            let gap = r.gap_to(ai);
            let side = ai.side - r.side;
            if gap > 1.2 || gap < -4.5 || side.abs() > 0.73 || side.abs() < 0.31 {
                continue;
            }
            let (x, dir) = if side < 0.0 { (3, 1) } else { (f.w - 4, -1) };
            let y = h / 2 - 8;
            f.tri(P { x, y }, P { x: x + dir * 8, y: y - 8 }, P { x: x + dir * 8, y: y + 8 }, INK);
            f.tri(
                P { x: x + dir * 2, y },
                P { x: x + dir * 7, y: y - 5 },
                P { x: x + dir * 7, y: y + 5 },
                if side.abs() < 0.40 { PINK } else { GOLD },
            );
        }
    }
}

fn results(f: &mut Frame, game: &Game, w: &Words) {
    let r = &game.race;
    let (bw, bh) = (182.min(f.w - 20), 118.min(f.h - 10));
    let (x, y) = ((f.w - bw) / 2, (f.h - bh) / 2);
    slash_box(f, x, y, bw, bh, INK);
    slash_box(f, x + 21, y, bw - 29, 4, PINK);
    centered(f, f.w / 2, y + 10, &format!("{} {}/{}", w.finish, r.rank, 1 + RIVALS), GOLD, 2);
    let (lx, vx) = (x + 31, x + 104);
    for (i, time) in r.lap_time.iter().enumerate() {
        text(f, lx, y + 32 + i as i32 * 11, &format!("{} {}", w.lap, i + 1), rgb(0xb39cd7), 1, false);
        text(f, vx, y + 32 + i as i32 * 11, &clock(*time), SNOW, 1, false);
    }
    f.rect(lx - 1, y + 65, 121, 1, rgb(0x524576));
    text(f, lx, y + 71, w.total, GOLD, 1, false);
    text(f, vx, y + 71, &clock(r.elapsed), GOLD, 1, false);
    text(f, lx, y + 83, if r.record { w.new_best } else { w.best }, AQUA, 1, false);
    text(f, vx, y + 83, &clock(r.best), AQUA, 1, false);
    centered(f, f.w / 2, y + 101, w.results_hint, SNOW, 1);
}

fn pause(f: &mut Frame, w: &Words) {
    let lines = [
        (w.help_gas, SNOW),
        (w.help_steer, SNOW),
        (w.help_boost, AQUA),
        (w.help_reset, SNOW),
        (w.help_garage, AQUA),
        (w.help_resume, GOLD),
    ];
    // wide enough for the longest line, whatever the language
    let widest = lines.iter().map(|(s, _)| width(s, 1)).max().unwrap_or(0);
    let (bw, bh) = ((widest + 30).max(170).min(f.w - 6), 105);
    let (x, y) = ((f.w - bw) / 2, ((f.h - bh) / 2).max(8));
    slash_box(f, x, y, bw, bh, INK);
    let cx = f.w / 2;
    centered(f, cx, y + 7, w.paused, GOLD, 2);
    for (i, (s, c)) in lines.into_iter().enumerate() {
        centered(f, cx, y + 29 + i as i32 * 12, s, c, 1);
    }
}

/// The banner of the moment, if any.
fn banners(f: &mut Frame, game: &Game, w: &Words) {
    let r = &game.race;
    let lap = format!("{} {}", w.lap, r.lap);
    if r.hit > 0 {
        banner(f, w.impact, PINK);
    } else if r.side.abs() > 1.0 {
        banner(f, w.off_road, GOLD);
    } else if r.elapsed < 900 {
        banner(f, w.go, AQUA);
    } else if r.message > 0 {
        banner(f, if r.lap == LAPS { w.final_lap } else { &lap }, GOLD);
    } else if r.boost {
        banner(f, w.boost, AQUA);
    } else if r.elapsed < 3800 {
        banner(f, w.boost_hint, SNOW);
    }
}

fn staging(f: &mut Frame, game: &Game, w: &Words) {
    let n = (3 - game.race.timer / 1000).min(3);
    let cx = f.w / 2;
    let y = f.h * 22 / 135;
    slash_box(f, cx - 19, y, 38, 36, INK);
    centered(f, cx, y + 4, &n.to_string(), GOLD, 4);
    let bw = (width(w.grid_hint, 1) + 24).min(f.w);
    slash_box(f, cx - bw / 2, f.h * 69 / 135, bw, 13, INK);
    centered(f, cx, f.h * 69 / 135 + 3, w.grid_hint, SNOW, 1);
}

/// The question and the messages about the external screen, on the built-in one.
pub(crate) fn ext_note(f: &mut Frame, note: ExtNote, w: &Words) {
    let (lines, colour): (Vec<String>, Color) = match note {
        ExtNote::None => return,
        ExtNote::Starting => (vec![w.ext_starting.into()], AQUA),
        ExtNote::Ask(left) => (vec![w.ext_ask1.into(), w.ext_ask2.into(), w.ext_answer.into(), format!("{left}")], GOLD),
        ExtNote::Unavailable => (vec![w.ext_unavailable.into()], PINK),
        ExtNote::Busy => (vec![w.ext_busy.into()], PINK),
        ExtNote::Lost => (vec![w.ext_lost.into()], PINK),
        ExtNote::Back => (vec![w.ext_back.into()], SNOW),
    };
    let widest = lines.iter().map(|l| width(l, 1)).max().unwrap_or(0);
    let (bw, bh) = (widest + 30, 13 * lines.len() as i32 + 8);
    let (x, y) = ((f.w - bw) / 2, (f.h - bh) / 2);
    slash_box(f, x, y, bw, bh, INK);
    for (i, l) in lines.iter().enumerate() {
        centered(f, f.w / 2, y + 6 + i as i32 * 13, l, if i == 0 { colour } else { SNOW }, 1);
    }
}

/// Draws the overlay of the current mode.
pub fn overlay(f: &mut Frame, game: &Game, info: Info) {
    let w = info.lang.words();
    match game.race.mode {
        Mode::Title => title(f, game, w),
        Mode::Garage => garage(f, game, w),
        Mode::Results => results(f, game, w),
        Mode::Staging => {
            race_hud(f, game, w, info);
            staging(f, game, w);
        }
        Mode::Paused => {
            race_hud(f, game, w, info);
            pause(f, w);
        }
        Mode::Racing => {
            race_hud(f, game, w, info);
            banners(f, game, w);
        }
    }
    ext_note(f, info.ext, w);
}

#[cfg(test)]
mod tests {
    use super::*;
    use zeroutrun_core::{Keys, Settings};

    fn drawn(game: &Game, w: i32, h: i32, lang: Lang) -> Frame {
        let mut f = Frame::new(w, h);
        overlay(&mut f, game, Info { lang, fps: 30, draw_us: 4200, ..Info::default() });
        f
    }

    fn count(f: &Frame) -> usize {
        f.pixels().iter().filter(|&&p| p != 0).count()
    }

    #[test]
    fn every_mode_draws_something_on_both_frames_and_both_languages() {
        let mut game = Game::new(Settings { best: [83_450; 3], telemetry: true, ..Settings::default() });
        let mut shots = vec![("title", count(&drawn(&game, 320, 170, Lang::En)))];
        game.tick(10, Keys(Keys::GARAGE));
        game.tick(10, Keys::NONE);
        shots.push(("garage", count(&drawn(&game, 320, 170, Lang::Fr))));
        game.tick(10, Keys(Keys::START));
        game.tick(10, Keys::NONE);
        shots.push(("staging", count(&drawn(&game, 320, 240, Lang::En))));
        for _ in 0..400 {
            game.tick(10, Keys(Keys::GAS));
        }
        shots.push(("racing", count(&drawn(&game, 320, 170, Lang::Fr))));
        game.tick(10, Keys(Keys::PAUSE));
        shots.push(("paused", count(&drawn(&game, 320, 170, Lang::En))));
        for (name, n) in shots {
            assert!(n > 300, "{name} drew only {n} pixels");
        }
    }

    #[test]
    fn nothing_is_drawn_outside_the_frame_even_on_a_small_one() {
        // clipped drawing must not panic, whatever the size
        let game = Game::new(Settings::default());
        for (w, h) in [(240, 135), (200, 100), (320, 240)] {
            let _ = drawn(&game, w, h, Lang::En);
        }
    }

    #[test]
    fn the_minimap_fits_in_its_box() {
        let game = Game::new(Settings::default());
        let dots = map_points(&game, 100, 50, 40.0, 28.0);
        assert_eq!(dots.len(), COUNT);
        assert!(dots.iter().all(|p| (p.x - 100).abs() <= 21 && (p.y - 50).abs() <= 15), "{:?}", dots.iter().map(|p| (p.x, p.y)).max());
    }
}
