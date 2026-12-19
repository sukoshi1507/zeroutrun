// SPDX-License-Identifier: MIT
//! The title as a small demoscene production: a transparent overlay over the sunset and the car.
//!
//! Everything the classic title shows is here (the slanted ZER / OUTRUN logo, the C GARAGE and ENTER RACE buttons with
//! the blinking arrow, the best time box and the external-screen hint), dressed with copper bars behind the logo, a
//! bobbing logo whose tones cycle, twinkling stars in the upper sky and a sine-wave scroller along the bottom. All of
//! it follows `game.race.clock`, draws only its own pieces (never clears the frame) and stays out of the middle band
//! where the car is.

use crate::frame::{blend565, rgb, Color, Frame};
use crate::gfx::{nearest, AQUA, GOLD, INK, PINK, SNOW};
use crate::text::{char_advance, logo, slash_box, text, width, Lang, Words};
use std::fmt::{self, Write as _};
use zeroutrun_core::Game;

const ZER_TONES: [[Color; 4]; 4] = [
    [SNOW, SNOW, rgb(0x82f0ff), rgb(0x35a5ef)],
    [SNOW, SNOW, AQUA, rgb(0x2b8fe8)],
    [SNOW, rgb(0x82f0ff), AQUA, rgb(0x35a5ef)],
    [SNOW, AQUA, rgb(0x82f0ff), rgb(0x2b8fe8)],
];

const OUT_TONES: [[Color; 4]; 4] = [
    [rgb(0xffef91), GOLD, rgb(0xff9348), PINK],
    [SNOW, GOLD, rgb(0xff9348), PINK],
    [rgb(0xffef91), GOLD, PINK, rgb(0xc020a0)],
    [rgb(0xffef91), rgb(0xff9348), PINK, GOLD],
];

const SCROLL_EN: &str = "P GAS O BRAKE A F STEER SPACE BOOST H HELP E EXTERNAL SCREEN C GARAGE - HELLO CARDPUTERZERO AND HELLO OUTRUN OF SEGA - PORT IN RUST FOR A SMALL HANDHELD - ZEROSTACK 2026 - ";
const SCROLL_FR: &str = "P GAZ O FREIN A F DIRECTION ESPACE TURBO H AIDE E ECRAN EXTERNE C GARAGE - BONJOUR CARDPUTERZERO ET BONJOUR OUTRUN DE SEGA - PORTE EN RUST POUR UN PETIT APPAREIL - ZEROSTACK 2026 - ";
const SCROLL_JA: &str = "P アクセル O ブレーキ A F ハンドル SPACE ブースト H ヘルプ E 外部スクリーン C ガレージ - こんにちは CARDPUTERZERO そしてセガの OUTRUN によろしく - RUST で小さな携帯機に移植しました - 音楽はニューラルネットワークが作曲 - ZEROSTACK 2026 - ";
const SCROLL_ZH: &str = "P 油门 O 刹车 A F 转向 SPACE 氮气加速 H 帮助 E 外接屏幕 C 车库 - 你好 CARDPUTERZERO 也向世嘉的 OUTRUN 致以问候 - 用 RUST 移植到一台小型掌机 - 音乐由神经网络创作 - 所有赛道与车库都在等待你的挑战 - ZEROSTACK 2026 - ";

/// Blends a colour into one row of the frame without allocating.
fn blend_row(f: &mut Frame, y: i32, x0: i32, x1: i32, c: Color, weight: i32) {
    if y < 0 || y >= f.h {
        return;
    }
    let (x0, x1) = (x0.max(0), x1.min(f.w));
    if x1 <= x0 {
        return;
    }
    let row = (y * f.w) as usize;
    for p in &mut f.pixels_mut()[row + x0 as usize..row + x1 as usize] {
        *p = blend565(*p, c, weight);
    }
}

fn blend_dot(f: &mut Frame, x: i32, y: i32, c: Color, weight: i32) {
    if let Some(a) = f.get(x, y) {
        f.dot(x, y, blend565(a, c, weight));
    }
}

/// Twinkling stars in the upper sky, placed from a fixed integer hash of their index.
fn stars(f: &mut Frame, time: u32) {
    let sky = (f.h * 45 / 100).max(4);
    let span = (sky - 3).max(1) as u32;
    let fw = f.w.max(1) as u32;
    for i in 0..16u32 {
        let h = i.wrapping_mul(2_654_435_761).wrapping_add(0x9e37_79b9);
        let x = (h % fw) as i32;
        let y = 2 + ((h >> 10) % span) as i32;
        let period = 60 + (h >> 20) % 140;
        let tick = (time / period + ((h >> 16) & 255)) & 255;
        let tri = if tick < 128 { tick } else { 255 - tick };
        let wt = (tri * 32 / 128) as i32;
        if wt <= 3 {
            continue;
        }
        blend_dot(f, x, y, SNOW, wt.min(32));
        if tri > 90 {
            let aw = (wt / 2).max(2);
            blend_dot(f, x - 1, y, AQUA, aw);
            blend_dot(f, x + 1, y, AQUA, aw);
            blend_dot(f, x, y - 1, AQUA, aw);
            blend_dot(f, x, y + 1, AQUA, aw);
        }
    }
}

/// Seven thin translucent copper bars sliding up and down behind the logo, colour changing with the clock.
fn copper(f: &mut Frame, time: u32, bottom: i32) {
    const BARS: usize = 7;
    const PALETTE: [Color; 7] = [PINK, GOLD, AQUA, rgb(0x9b5cff), rgb(0xff8b3d), SNOW, rgb(0x4dd0ff)];
    let y0 = f.h * 5 / 135;
    let y1 = bottom - 6;
    if y1 <= y0 {
        return;
    }
    let mid = (y0 + y1) as f32 / 2.0;
    let amp = ((y1 - y0) as f32 / 2.0 - 2.0).max(0.0);
    let t = time as f32 * 0.003;
    for (k, _) in PALETTE.iter().enumerate() {
        let ph = k as f32 * std::f32::consts::TAU / BARS as f32;
        let cy = mid + (t * 1.7 + ph).sin() * amp;
        let y = nearest(cy);
        let col = PALETTE[(k + (time / 120) as usize) % PALETTE.len()];
        for (dy, wt) in [(-1, 6), (0, 12), (1, 6)] {
            blend_row(f, y + dy, 0, f.w, col, wt);
        }
    }
}

/// The logo tones between two sets of the palette, blended by the clock.
fn tones_at(clock: u32, sets: &[[Color; 4]; 4]) -> [Color; 4] {
    let k = ((clock / 700) % 4) as usize;
    let w = ((clock % 700) * 32 / 700) as i32;
    let next = sets[(k + 1) % 4];
    let cur = sets[k];
    [0, 1, 2, 3].map(|i| blend565(cur[i], next[i], w))
}

/// The scroller of the bottom, one glyph at a time: each letter rides a sine and changes colour.
fn scroller(f: &mut Frame, time: u32, lang: Lang, base_y: i32) {
    const PAL: [Color; 5] = [AQUA, SNOW, GOLD, PINK, rgb(0xff9a4d)];
    let s = match lang {
        Lang::En => SCROLL_EN,
        Lang::Fr => SCROLL_FR,
        Lang::Ja => SCROLL_JA,
        Lang::Zh => SCROLL_ZH,
    };
    let total = (s.chars().map(|c| i64::from(char_advance(c, 1, lang))).sum::<i64>() + i64::from(f.w)).max(1);
    let off = (i64::from(time) * 40 / 1000) % total;
    let mut buf = [0u8; 4];
    let mut pos = 0i64;
    for (i, ch) in s.chars().enumerate() {
        let adv = i64::from(char_advance(ch, 1, lang));
        let x = f.w - off as i32 + pos as i32;
        if x >= -9 && x < f.w {
            let dy = nearest((time as f32 * 0.004 + i as f32 * 0.55).sin() * 2.0);
            let g = ch.encode_utf8(&mut buf);
            let col = PAL[((i as u32) / 3 + time / 150) as usize % PAL.len()];
            text(f, x + 1, base_y + dy + 1, g, INK, 1, false, lang);
            text(f, x, base_y + dy, g, col, 1, false, lang);
        }
        pos += adv;
    }
}

/// A stack buffer for the best time, so the overlay allocates nothing.
struct Line {
    buf: [u8; 48],
    len: usize,
}

impl fmt::Write for Line {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let b = s.as_bytes();
        let end = (self.len + b.len()).min(self.buf.len());
        self.buf[self.len..end].copy_from_slice(&b[..end - self.len]);
        self.len = end;
        Ok(())
    }
}

impl Line {
    fn as_str(&self) -> &str {
        std::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

fn title_pieces(f: &mut Frame, game: &Game, w: &Words, lang: Lang) {
    let clock_ms = game.race.clock;
    let cx = f.w / 2;

    stars(f, clock_ms);
    copper(f, clock_ms, f.h * 55 / 100);

    let scale = (f.w / 60).max(3);
    let bob = nearest((clock_ms as f32 * 0.0026).sin() * 2.0);
    let y = f.h * 6 / 135 + bob;
    let (a, b) = ("ZER", "OUTRUN");
    logo(f, cx - width(a, scale, lang) / 2 - scale * 2, y, a, scale, tones_at(clock_ms, &ZER_TONES), INK, lang);
    logo(f, cx - width(b, scale, lang) / 2 + scale * 2, y + 7 * scale + 4, b, scale, tones_at(clock_ms, &OUT_TONES), INK, lang);
    let ty = y + 14 * scale + 10;
    let dx = f.w * 72 / 320;
    for k in 0..3 {
        slash_box(f, cx - dx + 5 * k, ty + k * 6, 25 - 5 * k, 4, [SNOW, GOLD, PINK][k as usize]);
    }

    let by = f.h - 18;
    scroller(f, clock_ms, lang, by - 12);

    text(f, 8, 8, w.ext_hint, SNOW, 1, false, lang);
    text(f, 8, 18, w.help_hint, SNOW, 1, false, lang);
    let best = game.settings.best_here();
    if best > 0 {
        let mut line = Line { buf: [0; 48], len: 0 };
        let _ = write!(line, "{} {:02}:{:02}.{:02}", w.best, (best / 60_000) % 100, (best / 1000) % 60, (best / 10) % 100);
        let s = line.as_str();
        let bw = width(s, 1, lang) + 22;
        slash_box(f, f.w - bw - 6, 4, bw, 13, INK);
        text(f, f.w - bw + 6, 7, s, GOLD, 1, false, lang);
    }

    let left = width(w.c_garage, 1, lang) + 36;
    slash_box(f, 11, by, left, 15, INK);
    slash_box(f, 15, by + 2, 18, 11, AQUA);
    text(f, 21, by + 4, "C", INK, 1, false, lang);
    text(f, 39, by + 4, w.c_garage, SNOW, 1, false, lang);
    let rw = width(w.enter, 1, lang) + width(w.race, 1, lang) + 38;
    let rx = f.w - rw - 11;
    slash_box(f, rx, by, rw, 15, INK);
    slash_box(f, rx + 5, by + 2, width(w.enter, 1, lang) + 8, 11, GOLD);
    text(f, rx + 11, by + 4, w.enter, INK, 1, false, lang);
    text(f, rx + 22 + width(w.enter, 1, lang), by + 4, w.race, SNOW, 1, false, lang);
    if (clock_ms / 450) & 1 == 1 {
        let ax = rx + rw - 12;
        let up = by + 3 + (nearest((clock_ms as f32 * 0.012).sin() * 1.5));
        f.tri(crate::frame::P { x: ax, y: up }, crate::frame::P { x: ax, y: up + 10 }, crate::frame::P { x: ax + 7, y: up + 5 }, GOLD);
    }
}

/// Draws the demoscene title overlay over the road picture.
pub fn draw(f: &mut Frame, game: &Game, lang: Lang) {
    let w = lang.words();
    title_pieces(f, game, w, lang);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Lang;
    use std::time::Instant;
    use zeroutrun_core::Settings;

    fn game_at(clock: u32) -> Game {
        let mut g = Game::new(Settings { best: [83_450; 4], ..Settings::default() });
        g.race.clock = clock;
        g
    }

    fn drawn(w: i32, h: i32, lang: Lang, clock: u32) -> Frame {
        let mut f = Frame::new(w, h);
        f.clear(rgb(0x203050));
        draw(&mut f, &game_at(clock), lang);
        f
    }

    fn count(f: &Frame, bg: Color) -> usize {
        f.pixels().iter().filter(|&&p| p != bg).count()
    }

    #[test]
    fn draws_something_on_both_frames_both_languages_and_three_clocks() {
        for (w, h) in [(320, 170), (320, 240)] {
            for lang in Lang::ALL {
                for clock in [0, 5000, 123_456_789] {
                    let bg = rgb(0x203050);
                    let f = drawn(w, h, lang, clock);
                    let n = count(&f, bg);
                    assert!(n > 400, "{w}x{h} {lang:?} clock {clock} drew only {n} pixels");
                }
            }
        }
    }

    #[test]
    fn tiny_frames_do_not_panic() {
        for lang in Lang::ALL {
            for clock in [0, 5000] {
                let _ = drawn(100, 60, lang, clock);
            }
        }
    }

    #[test]
    fn the_picture_moves_and_is_deterministic() {
        let bg = rgb(0x203050);
        let a = drawn(320, 170, Lang::En, 1000);
        let b = drawn(320, 170, Lang::En, 1400);
        let c = drawn(320, 170, Lang::En, 1000);
        assert_ne!(a.pixels(), b.pixels(), "400 ms apart must differ");
        assert_eq!(a.pixels(), c.pixels(), "same clock must give the same picture");
        assert!(count(&a, bg) > 400);
    }

    #[test]
    fn the_scroller_texts_use_only_font_glyphs_and_are_long_enough() {
        for (lang, s) in [(Lang::En, SCROLL_EN), (Lang::Fr, SCROLL_FR), (Lang::Ja, SCROLL_JA), (Lang::Zh, SCROLL_ZH)] {
            assert!(s.chars().count() >= 150, "{lang:?}: {} chars", s.chars().count());
            for c in s.chars() {
                if c.is_ascii() {
                    assert!(c == ' ' || c.is_ascii_uppercase() || c.is_ascii_digit() || "/.:-+".contains(c), "{s:?}");
                } else {
                    assert!(matches!(lang, Lang::Ja | Lang::Zh), "{s:?} has non-ASCII in {lang:?}");
                    if let Some(ok) = crate::cjk::has_glyph(c, lang) {
                        assert!(ok, "{c:?} in {s:?} is not in Noto Sans CJK");
                    }
                }
            }
        }
    }

    #[test]
    fn the_middle_band_where_the_car_is_is_never_touched() {
        let bg = rgb(0x203050);
        for (w, h) in [(320, 170), (320, 240)] {
            for lang in Lang::ALL {
                for clock in [0, 450, 1000, 5000, 123_456_789] {
                    let f = drawn(w, h, lang, clock);
                    let (x0, x1) = (w * 3 / 8, w * 5 / 8);
                    let (y0, y1) = (h * 55 / 100, h * 80 / 100);
                    for y in y0..y1 {
                        for x in x0..x1 {
                            assert_eq!(f.get(x, y), Some(bg), "{w}x{h} {lang:?} clock {clock} painted ({x},{y})");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn drawing_is_fast() {
        let game = game_at(12_345);
        let mut f = Frame::new(320, 170);
        for _ in 0..20 {
            draw(&mut f, &game, Lang::En);
        }
        let iters = 500;
        let start = Instant::now();
        for i in 0..iters {
            f.clear(rgb(0x203050));
            let g = game_at(1000 + i * 37);
            draw(&mut f, &g, Lang::En);
        }
        let elapsed = start.elapsed();
        let avg_us = elapsed.as_secs_f64() * 1e6 / iters as f64;
        println!("title::draw average: {avg_us:.1} us per frame ({iters} frames in {elapsed:?})");
        assert!(avg_us < 3000.0, "title::draw took {avg_us:.1} us per frame");
    }
}
