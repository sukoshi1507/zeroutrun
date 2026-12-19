// SPDX-License-Identifier: MIT
//! The help, shown as a demo: five scenes counted in bars, so the picture changes on the bar lines of the music.
//!
//! The ideas of the parts (timeline, copper bars, wavy and twist scrollers, tunnel, starfield, wipe and iris) come from the
//! family crate `zerostack-cardputer3d`; the backdrop, the road and the key caps are drawn here. The cars are the real model of
//! the game and the skies are the real backdrops, both after Sunset Rush (MIT, gogoag).

use crate::car::{self, Look, PAINT_NAMES, PAINT_SWATCH};
use crate::frame::{blend565, rgb, Color, Frame, P};
use crate::gfx::{v, Gfx, Projection, AQUA, GOLD, INK, PINK, SNOW};
use crate::pose::Body;
use crate::sky;
use crate::text::{centered, char_advance, clock, logo, slash_box, text, width, Lang};
use std::cell::RefCell;
use std::sync::OnceLock;
use zerostack_cardputer3d::demo::fx::{copper, copper_span, iris, wave_glyphs, wipe};
use zerostack_cardputer3d::demo::starfield::Starfield;
use zerostack_cardputer3d::demo::tunnel::Tunnel;
use zerostack_cardputer3d::demo::twist::twist_scroller;
use zerostack_cardputer3d::demo::Timeline;
use zerostack_cardputer3d::{hsv, mix, smooth, Surface};
use zeroutrun_core::{Course, Game, Track, COURSES};

/// Bars of each scene; they add up to 32, four phrases of eight bars.
pub const SCENE_BARS: [u32; 5] = [4, 8, 8, 8, 4];

/// The palette of the game's sunset, as 0xRRGGBB for the family crate's colour helpers.
const SKY: [u32; 5] = [0x1a1040, 0x423092, 0xb044aa, 0xff658a, 0xffc574];
const SUN_TOP: u32 = 0xffd453;
const SUN_BOTTOM: u32 = 0xff365d;
const NIGHT: u32 = 0x120a26;
/// Rows kept free at the bottom for the hint the app writes there.
const HINT: i32 = 12;

// ---- the texts ----------------------------------------------------------------------------------------------

/// Everything the demo says, in one language. Capitals and only the glyphs of the 5x7 font (A-Z 0-9 / . : - + space).
struct Texts {
    labels: [&'static str; 5],
    greeting: &'static str,
    keys: [(&'static str, &'static str); 9],
    credits: [[&'static str; 2]; 5],
    ribbon: &'static str,
    best: &'static str,
}

static EN: Texts = Texts {
    labels: ["WELCOME", "THE CARS", "CONTROLS", "CIRCUITS", "CREDITS"],
    greeting: "HELP DEMO - PRESS H OR ESC TO CLOSE",
    keys: [
        ("P", "GAS"),
        ("O", "BRAKE"),
        ("A / F", "STEER"),
        ("SPACE", "BOOST"),
        ("ENTER", "PAUSE / ESC"),
        ("C", "GARAGE"),
        ("M", "SOUND"),
        ("E", "EXT SCREEN"),
        ("R", "RESTART"),
    ],
    credits: [
        ["SUNSET RUSH", "BY GOGOAG - MIT"],
        ["PORT IN RUST", "FOR THE CARDPUTERZERO"],
        ["MUSIC", "WRITTEN ON THE DEVICE BY A NEURAL NETWORK"],
        ["ZEROSTACK", ""],
        ["A WINK TO OUTRUN", ""],
    ],
    ribbon: "ZEROSTACK - SUNSET RUSH BY GOGOAG - PORT IN RUST - MUSIC BY A NEURAL NETWORK - A WINK TO OUTRUN - ",
    best: "BEST",
};

static FR: Texts = Texts {
    labels: ["BIENVENUE", "LES VOITURES", "COMMANDES", "CIRCUITS", "CREDITS"],
    greeting: "AIDE EN DEMO - H OU ECHAP POUR FERMER",
    keys: [
        ("P", "GAZ"),
        ("O", "FREIN"),
        ("A / F", "DIRECTION"),
        ("ESPACE", "TURBO"),
        ("ENTREE", "PAUSE ECHAP"),
        ("C", "GARAGE"),
        ("M", "SON"),
        ("E", "ECRAN EXT."),
        ("R", "RECOMMENCER"),
    ],
    credits: [
        ["SUNSET RUSH", "DE GOGOAG - MIT"],
        ["PORT EN RUST", "POUR LE CARDPUTERZERO"],
        ["MUSIQUE", "ECRITE SUR L APPAREIL PAR UN RESEAU DE NEURONES"],
        ["ZEROSTACK", ""],
        ["UN CLIN D OEIL A OUTRUN", ""],
    ],
    ribbon: "ZEROSTACK - SUNSET RUSH DE GOGOAG - PORT EN RUST - MUSIQUE D UN RESEAU DE NEURONES - UN CLIN D OEIL A OUTRUN - ",
    best: "RECORD",
};

static JA: Texts = Texts {
    labels: ["ようこそ", "クルマ", "操作", "コース", "クレジット"],
    greeting: "ヘルプデモ - H または ESC で閉じる",
    keys: [
        ("P", "アクセル"),
        ("O", "ブレーキ"),
        ("A / F", "ハンドル"),
        ("SPACE", "ブースト"),
        ("ENTER", "ポーズ / ESC"),
        ("C", "ガレージ"),
        ("M", "サウンド"),
        ("E", "外部画面"),
        ("R", "リスタート"),
    ],
    credits: [
        ["SUNSET RUSH", "GOGOAG 作 - MIT"],
        ["RUST 移植", "CARDPUTERZERO 向け"],
        ["音楽", "ニューラルネットが端末上で作曲"],
        ["ZEROSTACK", ""],
        ["OUTRUN へのオマージュ", ""],
    ],
    ribbon: "ZEROSTACK - GOGOAG 作 SUNSET RUSH - RUST で移植 - ニューラルネットが音楽を作曲 - OUTRUN へのオマージュ - ",
    best: "ベスト",
};

static ZH: Texts = Texts {
    labels: ["欢迎", "车辆", "操作", "赛道", "制作"],
    greeting: "帮助演示 - 按 H 或 ESC 关闭",
    keys: [
        ("P", "油门"),
        ("O", "刹车"),
        ("A / F", "转向"),
        ("SPACE", "氮气加速"),
        ("ENTER", "暂停 / ESC"),
        ("C", "车库"),
        ("M", "静音"),
        ("E", "外接屏幕"),
        ("R", "重新开始"),
    ],
    credits: [
        ["SUNSET RUSH", "GOGOAG 制作 - MIT"],
        ["RUST 移植", "面向 CARDPUTERZERO"],
        ["音乐", "由神经网络在设备上创作"],
        ["ZEROSTACK", ""],
        ["向 OUTRUN 致敬", ""],
    ],
    ribbon: "ZEROSTACK - GOGOAG 制作的 SUNSET RUSH - 用 RUST 移植 - 由神经网络创作音乐 - 向 OUTRUN 致敬 - ",
    best: "最佳",
};

fn texts(lang: Lang) -> &'static Texts {
    match lang {
        Lang::En => &EN,
        Lang::Fr => &FR,
        Lang::Ja => &JA,
        Lang::Zh => &ZH,
    }
}

// ---- the surface of the family crate -------------------------------------------------------------------------

/// The demo parts of the family crate paint 0xRRGGBB pixels through this trait; the frame is RGB565.
fn unpack(c: Color) -> u32 {
    let (r, g, b) = (u32::from(c >> 11) & 31, u32::from(c >> 5) & 63, u32::from(c) & 31);
    (((r << 3) | (r >> 2)) << 16) | (((g << 2) | (g >> 4)) << 8) | ((b << 3) | (b >> 2))
}

impl Surface for Frame {
    fn width(&self) -> i32 {
        self.w
    }
    fn height(&self) -> i32 {
        self.h
    }
    fn set(&mut self, x: i32, y: i32, c: u32) {
        self.dot(x, y, rgb(c));
    }
    fn get(&self, x: i32, y: i32) -> Option<u32> {
        Frame::get(self, x, y).map(unpack)
    }
    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        self.rect(x, y, w, h, rgb(c));
    }
}

// ---- small helpers -------------------------------------------------------------------------------------------

/// Blends `col` over a rectangle, `weight` in 0..=32. Whole rows at a time: the per-pixel version of the family crate is too slow here.
fn tint(f: &mut Frame, x: i32, y: i32, w: i32, h: i32, col: u32, weight: i32) {
    let (x0, x1, y0, y1) = (x.max(0), (x + w).min(f.w), y.max(0), (y + h).min(f.h));
    if x1 <= x0 || weight <= 0 {
        return;
    }
    let (c, fw) = (rgb(col), f.w);
    let px = f.pixels_mut();
    for yy in y0..y1 {
        let row = (yy * fw) as usize;
        for p in &mut px[row + x0 as usize..row + x1 as usize] {
            *p = blend565(*p, c, weight);
        }
    }
}

/// The whole picture toward `col`; 0 changes nothing, 1 is all `col`.
fn fade_to(f: &mut Frame, amount: f32, col: u32) {
    let (w, h) = (f.w, f.h);
    tint(f, 0, 0, w, h, col, (amount.clamp(0.0, 1.0) * 32.0).round() as i32);
}

/// A dark panel with a one-pixel border.
fn panel(f: &mut Frame, x: i32, y: i32, w: i32, h: i32, accent: Color) {
    tint(f, x, y, w, h, 0x05060c, 24);
    f.rect(x, y, w, 1, accent);
    f.rect(x, y + h - 1, w, 1, accent);
    f.rect(x, y, 1, h, accent);
    f.rect(x + w - 1, y, 1, h, accent);
}

fn shadowed(f: &mut Frame, x: i32, y: i32, s: &str, col: Color, scale: i32, lang: Lang) {
    text(f, x + 1, y + 1, s, INK, scale, false, lang);
    text(f, x, y, s, col, scale, false, lang);
}

fn shadowed_centered(f: &mut Frame, cx: i32, y: i32, s: &str, col: Color, scale: i32, lang: Lang) {
    centered(f, cx + 1, y + 1, s, INK, scale, lang);
    centered(f, cx, y, s, col, scale, lang);
}

/// The largest scale (at most `top`) at which `s` fits in `room` pixels.
fn fit(s: &str, room: i32, top: i32, lang: Lang) -> i32 {
    (1..=top).rev().find(|&k| width(s, k, lang) <= room).unwrap_or(1)
}

fn hash(i: u32) -> u32 {
    i.wrapping_add(11).wrapping_mul(2_654_435_761)
}

/// What every scene needs to know about the moment.
struct Ctx {
    w: i32,
    h: i32,
    /// Height above the rows kept for the hint.
    uh: i32,
    /// Seconds since the loop began.
    t: f32,
    /// Seconds since the scene began, and its length.
    local: f32,
    len: f32,
    /// The beat's length in seconds, and the kick (1 on the beat, dying away fast).
    beat: f32,
    kick: f32,
    tx: &'static Texts,
    lang: Lang,
}

impl Ctx {
    fn beats(&self) -> f32 {
        self.local / self.beat
    }
}

/// The classic backdrop in the colours of the game: a sunset sky with stars, a striped sun on the horizon `hz` (radius
/// `sun`, 0 for none) and a perspective grid that rushes at the viewer and brightens on the kick.
fn backdrop(f: &mut Frame, hz: i32, sun: i32, t: f32, kick: f32) {
    let (w, h) = (f.w, f.h);
    let hz = if h < 12 { h / 2 } else { hz.clamp(8, h - 4) };
    for y in 0..hz {
        let u = y as f32 / hz as f32;
        let p = u * u * 4.0;
        let i = (p as usize).min(3);
        f.span(y, 0, w, rgb(mix(SKY[i], SKY[i + 1], p - i as f32)));
    }
    for i in 0..48u32 {
        let hs = hash(i);
        let (x, y) = ((hs >> 8) as i32 % w.max(1), (hs >> 20) as i32 % (hz * 3 / 5).max(1));
        let tw = 0.55 + 0.45 * (t * 3.0 + i as f32 * 1.7).sin();
        let k = (tw * 0.5 + kick * 0.3).clamp(0.0, 1.0);
        let col = rgb(mix(0x6a5cc0, 0xffffff, k));
        f.dot(x, y, col);
        if i % 7 == 0 {
            f.dot(x + 1, y, col);
            f.dot(x, y + 1, col);
        }
    }
    if sun > 0 {
        let r = sun as f32 + kick * 1.5;
        let cy = hz as f32 - r * 0.25;
        for y in (cy - r) as i32..hz {
            let dy = y as f32 - cy;
            let half = (r * r - dy * dy).max(0.0).sqrt() as i32;
            let rel = dy / r;
            // Stripes cut the lower half of the sun; they widen toward the horizon and drift.
            if rel > 0.1 && ((hz - y) as f32 + t * 5.0) % 7.0 < rel * 4.5 {
                continue;
            }
            let col = rgb(mix(SUN_TOP, SUN_BOTTOM, ((dy + r) / (2.0 * r)).clamp(0.0, 1.0)));
            f.span(y, w / 2 - half, w / 2 + half, col);
        }
    }
    // The floor and its grid.
    let span = (h - hz).max(1) as f32;
    for y in hz..h {
        f.span(y, 0, w, rgb(mix(0x2e1560, NIGHT, (y - hz) as f32 / span)));
    }
    f.span(hz, 0, w, rgb(mix(0xff9348, 0xffffff, kick * 0.5)));
    let glow = mix(0xb044aa, 0xffffff, kick * 0.4);
    for k in 0..9 {
        let u = (k as f32 + (t * 0.7).fract()) / 9.0;
        let y = hz + 1 + (span * u * u) as i32;
        f.span(y, 0, w, rgb(mix(0x2e1560, glow, 0.3 + 0.7 * u)));
    }
    for i in -9..=9 {
        let (a, b) = (P { x: w / 2 + i * 5, y: hz + 1 }, P { x: w / 2 + i * (w / 6), y: h - 1 });
        f.line(a, b, rgb(mix(0x2e1560, glow, 0.55)));
    }
}

// ---- the scenes ----------------------------------------------------------------------------------------------

/// 1. The title: the logo over the sun and the grid, copper bars, and a wavy scroller.
fn title(f: &mut Frame, c: &Ctx) {
    let scale = if c.h >= 200 { 6 } else { 5 };
    let block = 14 * scale + 4;
    let y = ((c.uh - block - 44) / 2).max(14);
    let hz = y + block + 2;
    backdrop(f, hz, (c.h / 5).min(hz - 10), c.t, c.kick);
    let bob = (c.kick * 3.0) as i32;
    let (cx, y) = (c.w / 2, y - bob);
    let tones_a = [SNOW, SNOW, rgb(0x82f0ff), rgb(0x35a5ef)];
    let tones_b = [rgb(0xffef91), GOLD, rgb(0xff9348), PINK];
    let (a, b) = ("ZER", "OUTRUN");
    logo(f, cx - width(a, scale, c.lang) / 2 - scale * 2, y, a, scale, tones_a, INK, c.lang);
    logo(f, cx - width(b, scale, c.lang) / 2 + scale * 2, y + 7 * scale + 4, b, scale, tones_b, INK, c.lang);
    copper(f, hz + 4, 10, c.t);
    // The wavy scroller runs right to left and starts again when it has left the screen.
    let lang = c.lang;
    let adv = |s: &str| s.chars().next().map_or(0, |ch| char_advance(ch, 2, lang) - 1);
    let tw: i32 = c.tx.greeting.chars().map(|ch| char_advance(ch, 2, lang)).sum();
    let x0 = c.w - ((c.t * 70.0) as i32 % (tw + c.w));
    let (glyphs, _) = wave_glyphs(c.tx.greeting, x0, hz + 24, c.t, 5.0, 0.0, adv);
    for g in glyphs.iter().filter(|g| g.x > -12 && g.x < c.w) {
        text(f, g.x + 1, g.y + 1, &g.ch, INK, 2, false, lang);
        text(f, g.x, g.y, &g.ch, rgb(g.color), 2, false, lang);
    }
}

thread_local! {
    static TUNNEL: RefCell<Option<((i32, i32), Tunnel)>> = const { RefCell::new(None) };
}

/// A car on its turntable, seen from behind and above; `yaw` turns it about the vertical, `pitch` raises its nose.
fn car_body(pos: crate::gfx::V, yaw: f32, pitch: f32) -> Body {
    let (s, c) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let (up0, fw0) = (v(0.0, -1.0, 0.0), v(s, 0.0, c));
    Body { pos, right: v(c, 0.0, -s), up: up0 * cp - fw0 * sp, forward: fw0 * cp + up0 * sp }
}

/// 2. The cars: the six liveries one after the other on a turntable, in front of a tunnel.
fn cars(f: &mut Frame, c: &Ctx) {
    const HUES: [f32; 6] = [0.97, 0.52, 0.09, 0.80, 0.28, 0.66];
    let slot = c.len / 6.0;
    let idx = ((c.local / slot) as usize).min(5);
    let p = (c.local / slot - idx as f32).clamp(0.0, 1.0);
    TUNNEL.with(|cell| {
        let mut cell = cell.borrow_mut();
        if cell.as_ref().is_none_or(|(size, _)| *size != (c.w, c.h)) {
            *cell = Some(((c.w, c.h), Tunnel::new(c.w, c.h, 4)));
        }
        if let Some((_, tun)) = cell.as_ref() {
            tun.draw(f, c.t, HUES[idx]);
        }
    });
    // A dark band under the car makes it stand out of the tunnel.
    tint(f, 0, 0, c.w, c.h, 0x05060c, 14);

    // A taller frame gets a bigger car; the turntable spans about 80 lens-fractions below the vanishing point.
    let k = 1.0 + 0.3 * ((c.h - 170) as f32 / 70.0).clamp(0.0, 1.0);
    let (lens, z0, height) = (c.w as f32 * k, 8.0f32, 2.2f32);
    let cy = (26 + c.uh - 4) / 2 - (80.0 * k) as i32;
    let view = Projection { lens, cx: c.w / 2, cy };
    let theta = -1.1 + 2.2 * p + 0.1 * (std::f32::consts::PI * c.beats()).sin();
    let pos = v(0.0, height - c.kick * 0.04, z0);
    let swatch = PAINT_SWATCH[idx];
    let beat_in_bar = c.beats() as u32 % 4;
    let look = Look {
        player: true,
        livery: idx,
        braking: beat_in_bar == 1,
        flames: (beat_in_bar == 3).then_some((c.t * 1000.0) as u32),
        ..Look::default()
    };
    let mut g = Gfx { f, view };
    // The turntable: a ring of facets that turns with the car, in two tones, and a dark centre.
    let ground = |a: f32, r: f32| v(r * a.cos(), height, z0 + r * a.sin());
    let n = 20;
    for i in 0..n {
        let (a0, a1) = ((i as f32 / n as f32) * std::f32::consts::TAU - theta, ((i + 1) as f32 / n as f32) * std::f32::consts::TAU - theta);
        let (outer, inner) = if i % 2 == 0 { (0x6a2a9a, 0x2a1458) } else { (0x3a1c70, 0x1c0e40) };
        let boost = |col: u32| rgb(mix(col, 0xffffff, c.kick * 0.25));
        g.face(ground(a0, 2.5), ground(a1, 2.5), ground(a1, 2.0), ground(a0, 2.0), boost(outer));
        g.facet(pos, ground(a0, 2.0), ground(a1, 2.0), boost(inner));
    }
    for i in 0..n {
        let (a0, a1) = (i as f32 / n as f32 * std::f32::consts::TAU, (i + 1) as f32 / n as f32 * std::f32::consts::TAU);
        g.stroke(ground(a0, 2.52), ground(a1, 2.52), if i % 2 == 0 { swatch } else { AQUA });
    }
    car::draw(&mut g, &car_body(pos, theta, 0.0), look);
    // The name of the livery, with a swatch on each side, and one pip per livery.
    let name = PAINT_NAMES[idx];
    let nw = width(name, 2, c.lang);
    for sx in [c.w / 2 - nw / 2 - 26, c.w / 2 + nw / 2 + 10] {
        slash_box(f, sx, 17, 16, 12, PAINT_SWATCH[idx]);
    }
    shadowed_centered(f, c.w / 2, 16, name, PAINT_SWATCH[idx], 2, c.lang);
    for i in 0..6 {
        let x = c.w / 2 - 55 + i * 19;
        f.rect(x, c.uh - 8, 15, 5, INK);
        f.rect(x + 1, c.uh - 7, 13, 3, if i as usize == idx { PAINT_SWATCH[i as usize] } else { rgb(0x3a2e70) });
    }
}

/// 3. The controls: a car drives on a road in perspective while the key caps light up in turn.
fn controls(f: &mut Frame, c: &Ctx) {
    let lens = c.w as f32 * 0.62;
    let (height, zc) = (2.4f32, 6.0f32);
    let hz = (c.uh as f32 * 0.9 - height * lens / zc) as i32;
    backdrop(f, hz, c.h / 5, c.t, c.kick);
    let panel_w = 132;
    let left = c.w - panel_w - 6;
    let cx = left / 2 + 4;
    let active = ((c.beats() / (c.len / c.beat / 9.0)) as usize).min(8);

    let bend = (c.t * 0.45).sin() * 0.0025;
    let crest = (c.t * 0.4 + 1.0).sin() * 0.0007;
    let lateral = |z: f32| bend * z * z;
    let rise = |z: f32| -crest * z * z;
    let view = Projection { lens, cx, cy: hz };
    let dist = c.t * 26.0;
    let (k, off) = ((dist / 3.0).floor() as i64, dist % 3.0);
    // The camera follows most of the car's sway, so the car stays in the picture and the road swings behind it.
    let amp = if active == 2 { 1.8 } else { 1.0 };
    let sx = amp * (c.t * 1.2).sin();
    let cam = 0.75 * sx;
    {
        let mut g = Gfx { f, view };
        let n = 30;
        for i in (0..n).rev() {
            let (za, zb) = (1.0 + i as f32 * 3.0 - off, 1.0 + (i + 1) as f32 * 3.0 - off);
            let even = (i as i64 + k) & 1 == 0;
            let fog = (i as f32 / n as f32).powi(2) * 0.8;
            let shade = |col: u32| rgb(mix(col, 0xb044aa, fog));
            let edge = |z: f32, x: f32| v(lateral(z) + x - cam, height + rise(z), z);
            let strip = |g: &mut Gfx, l: f32, r: f32, col: Color| g.face(edge(zb, l), edge(zb, r), edge(za, r), edge(za, l), col);
            strip(&mut g, -5.2, 5.2, shade(if even { 0x30295a } else { 0x3d3576 }));
            strip(&mut g, -5.2, -4.6, shade(if even { 0xff365d } else { 0xfff5da }));
            strip(&mut g, 4.6, 5.2, shade(if even { 0xff365d } else { 0xfff5da }));
            strip(&mut g, -4.6, -4.45, shade(0x53fff1));
            strip(&mut g, 4.45, 4.6, shade(0x53fff1));
            if even {
                strip(&mut g, -0.12, 0.12, shade(0xffd453));
            }
        }
        // The car sways across the road, turns into it and rears a little on the beat.
        let yaw = 0.2 * amp * (c.t * 1.2).cos();
        let pitch = 0.03 + 0.05 * c.kick + if active == 0 { 0.04 } else { 0.0 };
        let pos = v(sx - cam + lateral(zc), height + rise(zc), zc);
        let look = Look {
            player: true,
            livery: (c.beats() / 8.0) as usize % 6,
            braking: active == 1,
            flames: (active == 3).then_some((c.t * 1000.0) as u32),
            ..Look::default()
        };
        car::draw(&mut g, &car_body(pos, yaw, pitch), look);
    }
    // The key caps.
    let rows = c.tx.keys.len() as i32;
    let row_h = ((c.uh - 24) / rows).clamp(10, 15);
    let (px, py) = (c.w - panel_w - 2, 16);
    panel(f, px, py, panel_w, rows * row_h + 6, rgb(0x6a5cc0));
    for (i, (legend, label)) in c.tx.keys.iter().enumerate() {
        let y = py + 3 + i as i32 * row_h;
        let on = i == active;
        let (bg, fg) = if on { (rgb(mix(0xffd453, 0xffffff, c.kick * 0.5)), INK) } else { (rgb(0x2a2250), SNOW) };
        f.rect(px + 5, y, 41, row_h - 2, INK);
        f.rect(px + 6, y + 1, 39, row_h - 4, bg);
        centered(f, px + 26, y + (row_h - 2 - 7) / 2, legend, fg, 1, c.lang);
        text(f, px + 52, y + (row_h - 2 - 7) / 2, label, if on { GOLD } else { SNOW }, 1, false, c.lang);
        if on {
            let ax = px + 49 - 3 - (c.kick * 2.0) as i32;
            f.tri(P { x: ax - 4, y: y + 1 }, P { x: ax - 4, y: y + row_h - 3 }, P { x: ax, y: y + row_h / 2 - 1 }, PINK);
        }
    }
}

/// The lines of the circuits on the map, centred, with the half size of their box, computed once.
struct MapLine {
    pts: Vec<(f32, f32)>,
    ex: f32,
    ez: f32,
}

fn map_lines() -> &'static [MapLine] {
    static LINES: OnceLock<Vec<MapLine>> = OnceLock::new();
    LINES.get_or_init(|| {
        COURSES
            .iter()
            .map(|&course| {
                let track = Track::new(course);
                let pts = &track.points;
                let range = |a: fn(&zeroutrun_core::TrackPoint) -> f32| {
                    pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(a(p)), hi.max(a(p))))
                };
                let ((x0, x1), (z0, z1)) = (range(|p| p.x), range(|p| p.z));
                let (mx, mz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
                MapLine {
                    pts: pts.iter().map(|p| (p.x - mx, p.z - mz)).collect(),
                    ex: ((x1 - x0) / 2.0).max(1.0),
                    ez: ((z1 - z0) / 2.0).max(1.0),
                }
            })
            .collect()
    })
}

thread_local! {
    static PREVIEW: RefCell<Option<Frame>> = const { RefCell::new(None) };
}

/// 4. The circuits: the backdrop and the line of each one, a dot running along the line, and the best time.
fn circuits(f: &mut Frame, game: &Game, c: &Ctx) {
    backdrop(f, c.uh * 3 / 4, 0, c.t, c.kick);
    let slot = c.len / 3.0;
    let idx = ((c.local / slot) as usize).min(2);
    let (course, lap) = (COURSES[idx], (c.local / slot - idx as f32).clamp(0.0, 1.0));
    let accent = [PINK, AQUA, SNOW][idx];
    let pw = ((c.w - 30) / 2).max(0);
    let ph = (pw * 8 / 15).max(0);
    let y0 = ((c.uh - 130) / 2).max(14);
    let lx = (c.w - 2 * pw - 10) / 2;
    // The name on copper bars.
    copper_span(f, 0, c.w, y0 + 1, 18, c.t);
    tint(f, 0, y0 + 1, c.w, 18, 0x05060c, 14);
    shadowed_centered(f, c.w / 2, y0 + 4, Course::name(course), GOLD, 2, c.lang);
    let py = y0 + 26;
    // The real backdrop of the circuit in a small frame of its own, looking around slowly.
    PREVIEW.with(|cell| {
        let mut cell = cell.borrow_mut();
        if cell.as_ref().is_none_or(|p| (p.w, p.h) != (pw, ph)) {
            *cell = Some(Frame::new(pw, ph));
        }
        let Some(small) = cell.as_mut() else { return };
        let draw = [sky::draw, sky::draw_harbor, sky::draw_alpine][idx];
        let a = (c.t * 0.35).sin() * 0.9;
        draw(small, ph * 3 / 5, a.sin(), a.cos(), 0.0, pw as f32 * 0.55);
        f.rect(lx - 3, py - 3, pw + 6, ph + 6, INK);
        f.rect(lx - 2, py - 2, pw + 4, ph + 4, accent);
        f.rect(lx - 1, py - 1, pw + 2, ph + 2, INK);
        if pw <= 0 || ph <= 0 || f.w <= 0 || f.h <= 0 || lx < 0 || lx + pw > f.w || py >= f.h {
            return;
        }
        let fw = f.w as usize;
        let visible = (f.h - py).min(ph) as usize;
        let rows = small.pixels().chunks_exact(pw as usize).take(visible);
        for (r, src) in rows.enumerate() {
            let o = (py as usize + r) * fw + lx as usize;
            f.pixels_mut()[o..o + pw as usize].copy_from_slice(src);
        }
    });
    // The map and its runner.
    let mx = lx + pw + 10;
    panel(f, mx, py, pw, ph, accent);
    let line = &map_lines()[idx];
    let (bw, bh) = ((pw - 18) as f32 / 2.0, (ph - 14) as f32 / 2.0);
    let k = (bw / line.ex).min(bh / line.ez);
    let (cx, cy) = (mx + pw / 2, py + ph / 2);
    let at = |i: usize| {
        let (x, z) = line.pts[i % line.pts.len()];
        P { x: cx + (x * k) as i32, y: cy - (z * k) as i32 }
    };
    let n = line.pts.len();
    for i in (0..n).step_by(2) {
        f.line(P { x: at(i).x + 1, y: at(i).y + 1 }, P { x: at(i + 2).x + 1, y: at(i + 2).y + 1 }, INK);
    }
    for i in (0..n).step_by(2) {
        f.line(at(i), at(i + 2), accent);
    }
    let head = (lap * n as f32) as usize;
    for j in (0..6).rev() {
        let p = at(head + n - j * 3);
        let r = 1 + (5 - j as i32).max(0) / 3;
        f.rect(p.x - r, p.y - r, 2 * r + 1, 2 * r + 1, if j == 0 { GOLD } else { rgb(mix(0xff365d, 0x2a1458, j as f32 / 6.0)) });
    }
    let p = at(0);
    f.rect(p.x - 2, p.y - 2, 5, 5, PINK);
    f.dot(p.x, p.y, SNOW);
    // The best time.
    let best = game.settings.best[course.index()];
    let time = if best > 0 { clock(best) } else { "--:--.--".to_string() };
    let s = format!("{} {}", c.tx.best, time);
    let bw = width(&s, 1, c.lang) + 24;
    let by = py + ph + 10;
    slash_box(f, (c.w - bw) / 2, by, bw, 14, INK);
    centered(f, c.w / 2, by + 4, &s, if best > 0 { GOLD } else { SNOW }, 1, c.lang);
}

/// The credits ribbon, one strip for each language, drawn once: colour 0 is transparent for the twist scroller.
fn ribbon(lang: Lang) -> &'static Frame {
    static STRIPS: OnceLock<[Frame; 4]> = OnceLock::new();
    let strips = STRIPS.get_or_init(|| {
        Lang::ALL.map(|l| {
            let s = texts(l).ribbon;
            let width_px: i32 = s.chars().map(|ch| char_advance(ch, 2, l)).sum();
            let h = if matches!(l, Lang::En | Lang::Fr) { 16 } else { 20 };
            let mut strip = Frame::new(width_px, h);
            let mut pen = 0;
            for (i, ch) in s.chars().enumerate() {
                let mut buf = [0u8; 4];
                let g = ch.encode_utf8(&mut buf);
                text(&mut strip, pen, 1, g, rgb(hsv(i as f32 * 0.037, 0.45, 1.0)), 2, false, l);
                pen += char_advance(ch, 2, l);
            }
            strip
        })
    });
    let i = match lang {
        Lang::En => 0,
        Lang::Fr => 1,
        Lang::Ja => 2,
        Lang::Zh => 3,
    };
    &strips[i]
}

/// 5. The credits: stars, the lines one after the other between copper bars, a twisting ribbon.
fn credits(f: &mut Frame, c: &Ctx, lang: Lang) {
    let field = Starfield { count: 120, speed: 0.12, centre: (c.w / 2, c.uh / 2), sky: 0x07061a, star: 0xfff5da };
    field.draw(f, c.t);
    // A purple glow rises from the bottom under the ribbon.
    for i in 0..c.h / 3 {
        tint(f, 0, c.h - 1 - i, c.w, 1, 0xb044aa, 7 - i * 8 / (c.h / 3).max(1));
    }
    let slot = c.len / 5.0;
    let idx = ((c.local / slot) as usize).min(4);
    let p = (c.local / slot - idx as f32).clamp(0.0, 1.0);
    let [head, sub] = c.tx.credits[idx];
    let mid = (c.uh - 26) / 2 + 6;
    let slide = ((1.0 - smooth(0.0, 0.2, p)) * 40.0) as i32;
    copper_span(f, 0, c.w, mid - 20, 6, c.t);
    copper_span(f, 0, c.w, mid + 22, 6, c.t + 1.7);
    let col = rgb(mix(0xffd453, 0xffffff, c.kick * 0.5));
    let hs = fit(head, c.w - 16, 3, lang);
    shadowed(f, (c.w - width(head, hs, lang)) / 2 - slide, mid - 8 - hs * 3, head, col, hs, lang);
    let ss = fit(sub, c.w - 16, 1, lang);
    shadowed(f, (c.w - width(sub, ss, lang)) / 2 + slide, mid + 9, sub, SNOW, ss, lang);
    let strip = ribbon(lang);
    twist_scroller(f, strip, 0, c.uh - 26, c.w, c.t * 60.0, c.t, 0.05, 1.2);
}

// ---- the whole demo ------------------------------------------------------------------------------------------

/// The top line: the name of the scene, five pips, and a thin line showing how far the demo has gone.
fn chrome(f: &mut Frame, c: &Ctx, scene: usize, whole: f32) {
    f.rect(0, 0, (f.w as f32 * whole) as i32, 2, PINK);
    f.rect((f.w as f32 * whole) as i32 - 3, 0, 4, 2, SNOW);
    shadowed(f, 5, 5, c.tx.labels[scene], SNOW, 1, c.lang);
    for i in 0..5 {
        f.rect(f.w - 36 + i * 7, 5, 5, 3, if i as usize == scene { GOLD } else { rgb(0x4a3c90) });
    }
}

/// Covers the picture the way the boundary `kind` does, `amount` from 0 (nothing) to 1 (all).
fn cover(f: &mut Frame, kind: usize, amount: f32) {
    if amount <= 0.0 {
        return;
    }
    match kind {
        0 | 2 => wipe(f, amount, 0x170e34),
        1 | 3 => iris(f, amount, 0x170e34),
        _ => fade_to(f, amount, 0x000000),
    }
}

/// Draws the help at `t` seconds from the start of the music, whose tempo is `bpm`. `t` wraps around the length of the demo.
pub fn render(f: &mut Frame, game: &Game, lang: Lang, t: f32, bpm: f32) {
    let tl = Timeline::new(bpm, &SCENE_BARS);
    let t = t.rem_euclid(tl.length());
    let (scene, local) = tl.scene_at(t);
    let c = Ctx {
        w: f.w,
        h: f.h,
        uh: f.h - HINT,
        t,
        local,
        len: SCENE_BARS[scene] as f32 * tl.bar(),
        beat: tl.beat(),
        kick: tl.kick(t),
        tx: texts(lang),
        lang,
    };
    match scene {
        0 => title(f, &c),
        1 => cars(f, &c),
        2 => controls(f, &c),
        3 => circuits(f, game, &c),
        _ => credits(f, &c, lang),
    }
    chrome(f, &c, scene, t / tl.length());
    // Half a bar before the line the scene is covered, and half a bar after it the next one is uncovered.
    let tr = tl.bar() * 0.5;
    cover(f, scene, smooth(c.len - tr, c.len, local));
    cover(f, (scene + 4) % 5, 1.0 - smooth(0.0, tr, local));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;
    use zeroutrun_core::Settings;

    const SIZES: [(i32, i32); 3] = [(320, 170), (320, 240), (240, 135)];
    const BPMS: [f32; 3] = [90.0, 112.5, 140.0];

    fn game() -> Game {
        Game::new(Settings { best: [83_450, 0, 91_000, 70_000], ..Settings::default() })
    }

    /// Times in the start, the middle and the end of every scene.
    fn moments(bpm: f32) -> Vec<(usize, f32)> {
        let tl = Timeline::new(bpm, &SCENE_BARS);
        let starts = tl.starts();
        let mut out = Vec::new();
        for (i, s) in starts.iter().enumerate() {
            let len = SCENE_BARS[i] as f32 * tl.bar();
            for k in [0.02, 0.5, 0.98] {
                out.push((i, s + len * k));
            }
        }
        out
    }

    fn picture(size: (i32, i32), lang: Lang, t: f32, bpm: f32) -> Vec<u16> {
        let mut f = Frame::new(size.0, size.1);
        render(&mut f, &game(), lang, t, bpm);
        f.pixels().to_vec()
    }

    #[test]
    fn every_scene_paints_at_every_size_language_and_tempo() {
        for size in SIZES {
            for lang in Lang::ALL {
                for bpm in BPMS {
                    for (i, t) in moments(bpm) {
                        let px = picture(size, lang, t, bpm);
                        assert!(px.iter().any(|p| *p != px[0]), "scene {i} at {t} s is flat ({size:?}, {lang:?}, {bpm})");
                    }
                }
            }
        }
    }

    #[test]
    fn the_help_survives_any_frame_size() {
        const SIZES: [(i32, i32); 11] =
            [(0, 0), (1, 1), (4, 4), (30, 170), (31, 170), (320, 4), (320, 100), (320, 116), (320, 170), (320, 240), (500, 300)];
        let bpm = 112.5;
        let g = game();
        let tl = Timeline::new(bpm, &SCENE_BARS);
        let mut times: Vec<(usize, f32)> = moments(bpm);
        times.extend(tl.starts().iter().enumerate().map(|(i, &s)| (i, s)));
        for (w, h) in SIZES {
            for (i, t) in &times {
                let mut f = Frame::new(w, h);
                render(&mut f, &g, Lang::En, *t, bpm);
                assert_eq!(f.pixels().len(), f.w as usize * f.h as usize, "scene {i} on {w}x{h}");
            }
            if w >= 100 && h >= 60 {
                for (i, t) in moments(bpm) {
                    let mut f = Frame::new(w, h);
                    render(&mut f, &g, Lang::En, t, bpm);
                    let px = f.pixels();
                    assert!(px.iter().any(|&p| p != px[0]), "scene {i} at {t} s is flat on {w}x{h}");
                }
            }
        }
    }

    #[test]
    fn the_demo_wraps_around_its_length() {
        // At a tempo whose length is exact in floating point the picture repeats to the pixel.
        for bpm in [120.0f32, 128.0] {
            let len = Timeline::new(bpm, &SCENE_BARS).length();
            for (i, t) in moments(bpm) {
                // Round to 1/64 s so that the sum with the length is exact too.
                let t = (t * 64.0).round() / 64.0;
                assert!(picture((320, 170), Lang::En, t, bpm) == picture((320, 170), Lang::En, t + len, bpm), "scene {i}");
            }
        }
        // Elsewhere only the rounding of the sum may differ.
        let (bpm, len) = (112.5, Timeline::new(112.5, &SCENE_BARS).length());
        let (a, b) = (picture((320, 170), Lang::En, 20.0, bpm), picture((320, 170), Lang::En, 20.0 + len, bpm));
        let differ = a.iter().zip(&b).filter(|(x, y)| x != y).count();
        assert!(differ < a.len() / 50, "{differ} pixels differ");
    }

    #[test]
    fn the_scenes_look_different_and_move() {
        let bpm = 112.5;
        let tl = Timeline::new(bpm, &SCENE_BARS);
        let mids: Vec<Vec<u16>> = tl
            .starts()
            .iter()
            .enumerate()
            .map(|(i, s)| picture((320, 170), Lang::En, s + SCENE_BARS[i] as f32 * tl.bar() * 0.5, bpm))
            .collect();
        for a in 0..5 {
            for b in a + 1..5 {
                assert!(mids[a] != mids[b], "scenes {a} and {b}");
            }
        }
        for (i, s) in tl.starts().iter().enumerate() {
            let t = s + SCENE_BARS[i] as f32 * tl.bar() * 0.5;
            assert!(picture((320, 170), Lang::En, t, bpm) != picture((320, 170), Lang::En, t + 0.2, bpm), "scene {i} is still");
        }
        assert!(picture((320, 170), Lang::En, 7.0, bpm) != picture((320, 170), Lang::Fr, 7.0, bpm), "the texts follow the language");
    }

    #[test]
    fn the_scenes_change_on_bar_lines_for_any_tempo() {
        assert_eq!(SCENE_BARS.iter().sum::<u32>(), 32);
        for bpm in [90.0f32, 97.3, 112.5, 128.0, 140.0] {
            let tl = Timeline::new(bpm, &SCENE_BARS);
            let mut bars = 0;
            for (i, s) in tl.starts().iter().enumerate() {
                assert!((s / tl.bar() - bars as f32).abs() < 1e-3, "scene {i} at {bpm}");
                assert_eq!(tl.scene_at(s + 0.001).0, i);
                bars += SCENE_BARS[i];
            }
        }
    }

    #[test]
    fn the_texts_use_only_glyphs_of_the_font() {
        for (lang, tx) in [(Lang::En, &EN), (Lang::Fr, &FR), (Lang::Ja, &JA), (Lang::Zh, &ZH)] {
            let mut all: Vec<&str> = tx.labels.to_vec();
            all.extend([tx.greeting, tx.ribbon, tx.best]);
            all.extend(tx.keys.iter().flat_map(|(a, b)| [*a, *b]));
            all.extend(tx.credits.iter().flatten());
            for s in all {
                for c in s.chars() {
                    if c.is_ascii() {
                        assert!(c == ' ' || c.is_ascii_uppercase() || c.is_ascii_digit() || "/.:-+".contains(c), "{s:?} ({lang:?})");
                    } else {
                        assert!(matches!(lang, Lang::Ja | Lang::Zh), "{s:?} has non-ASCII in {lang:?}");
                        if let Some(ok) = crate::cjk::has_glyph(c, lang) {
                            assert!(ok, "{c:?} in {s:?} ({lang:?}) is not in Noto Sans CJK");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_lines_fit_the_screen() {
        for lang in Lang::ALL {
            let tx = texts(lang);
            for (a, b) in tx.keys {
                // the panel is 132 px wide, the cap 41 and its label starts 52 px in: 80 px of room, 8 px of margin
                assert!(width(a, 1, lang) <= 35 && width(b, 1, lang) <= 72, "{a} {b} ({lang:?})");
            }
            for [h, s] in tx.credits {
                assert!(width(h, 1, lang) <= 304 && width(s, 1, lang) <= 304, "{h} {s} ({lang:?})");
            }
        }
    }

    #[test]
    fn the_frame_converts_to_and_from_the_surface_colours() {
        let mut f = Frame::new(4, 4);
        Surface::set(&mut f, 1, 1, 0xff8040);
        let back = Surface::get(&f, 1, 1).unwrap();
        for s in [16, 8, 0] {
            assert!(((back >> s) & 255).abs_diff((0xff8040 >> s) & 255) < 8);
        }
        assert_eq!(Surface::get(&f, 9, 9), None);
    }

    /// Timing: the slowest scene of a 320x240 picture, in milliseconds (printed with `--nocapture`).
    #[test]
    fn a_picture_is_cheap() {
        let (g, bpm) = (game(), 120.0);
        let tl = Timeline::new(bpm, &SCENE_BARS);
        let mut f = Frame::new(320, 240);
        for (i, s) in tl.starts().iter().enumerate() {
            let t0 = s + SCENE_BARS[i] as f32 * tl.bar() * 0.4;
            let start = Instant::now();
            for k in 0..60 {
                render(&mut f, &g, Lang::En, t0 + k as f32 / 30.0, bpm);
            }
            println!("scene {i}: {:.3} ms", start.elapsed().as_secs_f64() * 1000.0 / 60.0);
        }
    }
}
