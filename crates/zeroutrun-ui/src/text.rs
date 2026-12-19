// SPDX-License-Identifier: MIT
//! A 5x7 pixel font (capitals, digits and a few signs), the words of the game in French and English, and slanted boxes.
//!
//! The font is the one of Sunset Rush (MIT, gogoag). It needs no file and no allocation, which is why the HUD uses it: a
//! racing game draws its text thirty times a second.

use crate::frame::{Color, Frame, P};

// Five columns per glyph, low bit at the top.
const FONT: [[u8; 5]; 42] = [
    [62, 81, 73, 69, 62],
    [0, 66, 127, 64, 0],
    [98, 81, 73, 73, 70],
    [34, 65, 73, 73, 54],
    [24, 20, 18, 127, 16],
    [39, 69, 69, 69, 57],
    [60, 74, 73, 73, 48],
    [1, 113, 9, 5, 3],
    [54, 73, 73, 73, 54],
    [6, 73, 73, 41, 30],
    [126, 9, 9, 9, 126],
    [127, 73, 73, 73, 54],
    [62, 65, 65, 65, 34],
    [127, 65, 65, 34, 28],
    [127, 73, 73, 73, 65],
    [127, 9, 9, 9, 1],
    [62, 65, 73, 73, 122],
    [127, 8, 8, 8, 127],
    [65, 65, 127, 65, 65],
    [32, 64, 65, 63, 1],
    [127, 8, 20, 34, 65],
    [127, 64, 64, 64, 64],
    [127, 2, 12, 2, 127],
    [127, 4, 8, 16, 127],
    [62, 65, 65, 65, 62],
    [127, 9, 9, 9, 6],
    [62, 65, 81, 33, 94],
    [127, 9, 25, 41, 70],
    [38, 73, 73, 73, 50],
    [1, 1, 127, 1, 1],
    [63, 64, 64, 64, 63],
    [31, 32, 64, 32, 31],
    [127, 32, 24, 32, 127],
    [99, 20, 8, 20, 99],
    [7, 8, 112, 8, 7],
    [97, 81, 73, 69, 67],
    [64, 32, 24, 4, 2],
    [0, 0, 96, 0, 0],
    [0, 0, 54, 0, 0],
    [8, 8, 8, 8, 8],
    [8, 8, 62, 8, 8],
    [0, 0, 0, 0, 0],
];

fn glyph(ch: char) -> &'static [u8; 5] {
    let ch = ch.to_ascii_uppercase();
    let i = match ch {
        '0'..='9' => ch as usize - '0' as usize,
        'A'..='Z' => ch as usize - 'A' as usize + 10,
        '/' => 36,
        '.' => 37,
        ':' => 38,
        '-' => 39,
        '+' => 40,
        _ => 41,
    };
    &FONT[i]
}

/// Width in pixels of a text at a scale.
pub fn width(s: &str, scale: i32) -> i32 {
    (6 * s.chars().count() as i32 - 1).max(0) * scale
}

/// Draws `s` with its top left at `(x, y)`. `italic` leans the letters.
pub fn text(f: &mut Frame, x: i32, y: i32, s: &str, color: Color, scale: i32, italic: bool) {
    let mut x = x;
    for ch in s.chars() {
        let g = glyph(ch);
        for j in 0..7 * scale {
            let shift = if italic { (7 * scale - 1 - j) / 4 } else { 0 };
            for (i, col) in g.iter().enumerate() {
                if (col >> (j / scale)) & 1 != 0 {
                    let i = i as i32;
                    if scale == 1 {
                        f.dot(x + i, y + j, color);
                    } else {
                        f.span(y + j, x + i * scale + shift, x + (i + 1) * scale + shift, color);
                    }
                }
            }
        }
        x += 6 * scale;
    }
}

/// Text centred on `cx`.
pub fn centered(f: &mut Frame, cx: i32, y: i32, s: &str, color: Color, scale: i32) {
    text(f, cx - width(s, scale) / 2, y, s, color, scale, false);
}

/// Text whose right end is at `right`.
pub fn right_aligned(f: &mut Frame, right: i32, y: i32, s: &str, color: Color, scale: i32) {
    text(f, right - width(s, scale), y, s, color, scale, false);
}

/// A box with slanted ends.
pub fn slash_box(f: &mut Frame, x: i32, y: i32, w: i32, h: i32, c: Color) {
    let d = h / 4;
    f.quad(P { x: x + d, y }, P { x: x + w, y }, P { x: x + w - d, y: y + h }, P { x, y: y + h }, c);
}

/// Slanted block capitals with a keyline: three passes, the outline first.
pub fn logo(f: &mut Frame, x: i32, y: i32, s: &str, scale: i32, tones: [Color; 4], outline: Color) {
    for pass in 0..3 {
        for (i, ch) in s.chars().enumerate() {
            let g = glyph(ch);
            for r in 0..7 * scale {
                let shift = (7 * scale - r) / 3;
                for (u, col) in g.iter().enumerate() {
                    if (col >> (r / scale)) & 1 == 0 {
                        continue;
                    }
                    let l = x + (6 * i as i32 + u as i32) * scale + shift;
                    match pass {
                        0 => f.rect(l - 2, y + r, scale + 5, 6, outline),
                        1 => f.rect(l - 1, y + r - 1, scale + 4, 3, outline),
                        _ => {
                            let tone = tones[((r / scale) / 2).min(3) as usize];
                            f.span(y + r, l, l + scale + 1, tone);
                        }
                    }
                }
            }
        }
    }
}

/// The languages of the HUD. The font has no accents and no Asian scripts: Japanese and Chinese are not offered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    Fr,
}

impl Lang {
    /// `fr`, `fr_FR.UTF-8`... gives French; anything else English.
    pub fn from_code(code: &str) -> Self {
        if code.trim().to_ascii_lowercase().starts_with("fr") {
            Self::Fr
        } else {
            Self::En
        }
    }
}

/// Every word on screen. The strings are capitals without accents.
pub struct Words {
    pub garage: &'static str,
    pub c_garage: &'static str,
    pub enter: &'static str,
    pub race: &'static str,
    pub best: &'static str,
    pub track: &'static str,
    pub paint: &'static str,
    pub stats: &'static str,
    pub on: &'static str,
    pub off: &'static str,
    pub row_hint: &'static str,
    pub select_hint: &'static str,
    pub c_back: &'static str,
    pub three_laps: &'static str,
    pub resume: &'static str,
    pub new_race: &'static str,
    pub lap: &'static str,
    pub paused: &'static str,
    pub help_gas: &'static str,
    pub help_steer: &'static str,
    pub help_boost: &'static str,
    pub help_reset: &'static str,
    pub help_garage: &'static str,
    pub help_resume: &'static str,
    pub help_quit: &'static str,
    pub grid_hint: &'static str,
    pub impact: &'static str,
    pub off_road: &'static str,
    pub go: &'static str,
    pub final_lap: &'static str,
    pub boost: &'static str,
    pub boost_hint: &'static str,
    pub finish: &'static str,
    pub total: &'static str,
    pub new_best: &'static str,
    pub results_hint: &'static str,
    pub mute: &'static str,
    pub ext_ask1: &'static str,
    pub ext_ask2: &'static str,
    pub ext_answer: &'static str,
    pub ext_starting: &'static str,
    pub ext_unavailable: &'static str,
    pub ext_busy: &'static str,
    pub ext_lost: &'static str,
    pub ext_back: &'static str,
    pub ext_hint: &'static str,
    pub help_hint: &'static str,
    pub dash_rank: &'static str,
    pub dash_speed: &'static str,
    pub dash_boost: &'static str,
    pub help_bar: &'static str,
}

static EN: Words = Words {
    garage: "GARAGE",
    c_garage: "GARAGE",
    enter: "ENTER",
    race: "RACE",
    best: "BEST",
    track: "TRACK",
    paint: "PAINT",
    stats: "STATS",
    on: "ON",
    off: "OFF",
    row_hint: "O/P ROW",
    select_hint: "A/F SELECT",
    c_back: "C BACK",
    three_laps: "3 LAPS",
    resume: "ENTER  RESUME",
    new_race: "ENTER  NEW RACE",
    lap: "LAP",
    paused: "PAUSED",
    help_gas: "P GAS   O BRAKE",
    help_steer: "A F   STEER",
    help_boost: "SPACE   BOOST",
    help_reset: "R RESET   M MUTE",
    help_garage: "C GARAGE   ESC QUIT",
    help_resume: "ENTER OR ESC TO RESUME",
    help_quit: "ESC QUIT",
    grid_hint: "P GAS  O BRAKE  A/F TURN  ESC PAUSE",
    impact: "IMPACT",
    off_road: "OFF ROAD",
    go: "GO",
    final_lap: "FINAL LAP",
    boost: "BOOST",
    boost_hint: "SPACE TO BOOST",
    finish: "FINISH",
    total: "TOTAL",
    new_best: "NEW BEST",
    results_hint: "C GARAGE  ENTER RETRY",
    mute: "MUTE",
    ext_ask1: "DO YOU SEE THE COLOUR BANDS",
    ext_ask2: "ON THE EXTERNAL SCREEN?",
    ext_answer: "ENTER YES   ESC NO",
    ext_starting: "STARTING THE EXTERNAL SCREEN",
    ext_unavailable: "EXTERNAL SCREEN UNAVAILABLE",
    ext_busy: "EXTERNAL PORT IN USE",
    ext_lost: "EXTERNAL SCREEN LOST",
    ext_back: "BUILT-IN SCREEN",
    ext_hint: "E EXTERNAL SCREEN",
    help_hint: "H HELP",
    dash_rank: "RANK",
    dash_speed: "KM/H",
    dash_boost: "BOOST",
    help_bar: "ESC H CLOSE   A F SCENE",
};

static FR: Words = Words {
    garage: "GARAGE",
    c_garage: "GARAGE",
    enter: "ENTREE",
    race: "COURSE",
    best: "RECORD",
    track: "CIRCUIT",
    paint: "PEINTURE",
    stats: "STATS",
    on: "OUI",
    off: "NON",
    row_hint: "O/P LIGNE",
    select_hint: "A/F CHOIX",
    c_back: "C RETOUR",
    three_laps: "3 TOURS",
    resume: "ENTREE  REPRENDRE",
    new_race: "ENTREE  NOUVELLE COURSE",
    lap: "TOUR",
    paused: "PAUSE",
    help_gas: "P GAZ   O FREIN",
    help_steer: "A F   DIRECTION",
    help_boost: "ESPACE   TURBO",
    help_reset: "R RECOMMENCER   M SON",
    help_garage: "C GARAGE   ESC QUITTER",
    help_resume: "ENTREE OU ECHAP POUR REPRENDRE",
    help_quit: "ESC QUITTER",
    grid_hint: "P GAZ  O FREIN  A/F DIRECTION  ECHAP PAUSE",
    impact: "CHOC",
    off_road: "HORS PISTE",
    go: "GO",
    final_lap: "DERNIER TOUR",
    boost: "TURBO",
    boost_hint: "ESPACE POUR LE TURBO",
    finish: "ARRIVEE",
    total: "TOTAL",
    new_best: "NOUVEAU RECORD",
    results_hint: "C GARAGE  ENTREE REJOUER",
    mute: "SON OFF",
    ext_ask1: "VOYEZ VOUS LES BANDES DE COULEUR",
    ext_ask2: "SUR L ECRAN EXTERNE?",
    ext_answer: "ENTREE OUI   ECHAP NON",
    ext_starting: "DEMARRAGE DE L ECRAN EXTERNE",
    ext_unavailable: "ECRAN EXTERNE INDISPONIBLE",
    ext_busy: "PORT EXTERNE OCCUPE",
    ext_lost: "ECRAN EXTERNE PERDU",
    ext_back: "ECRAN INTEGRE",
    ext_hint: "E ECRAN EXTERNE",
    help_hint: "H AIDE",
    dash_rank: "PLACE",
    dash_speed: "KM/H",
    dash_boost: "TURBO",
    help_bar: "ECHAP H FERMER   A F SCENE",
};

impl Lang {
    pub fn words(self) -> &'static Words {
        match self {
            Self::En => &EN,
            Self::Fr => &FR,
        }
    }
}

/// `MM:SS.CC`
pub fn clock(ms: u32) -> String {
    format!("{:02}:{:02}.{:02}", (ms / 60_000) % 100, ms / 1000 % 60, ms / 10 % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_reads_minutes_seconds_and_hundredths() {
        assert_eq!(clock(0), "00:00.00");
        assert_eq!(clock(83_450), "01:23.45");
        assert_eq!(clock(61_230), "01:01.23");
    }

    #[test]
    fn every_word_is_drawn_with_glyphs_the_font_has() {
        for w in [&EN, &FR] {
            for s in [
                w.garage,
                w.enter,
                w.race,
                w.best,
                w.paint,
                w.row_hint,
                w.select_hint,
                w.c_back,
                w.three_laps,
                w.resume,
                w.new_race,
                w.lap,
                w.paused,
                w.help_gas,
                w.help_steer,
                w.help_boost,
                w.help_reset,
                w.help_garage,
                w.help_resume,
                w.grid_hint,
                w.impact,
                w.off_road,
                w.go,
                w.final_lap,
                w.boost,
                w.boost_hint,
                w.finish,
                w.total,
                w.new_best,
                w.results_hint,
                w.mute,
                w.on,
                w.off,
            ] {
                assert!(s.chars().all(|c| c == ' ' || c.is_ascii_uppercase() || c.is_ascii_digit() || "/.:-+".contains(c)), "{s:?}");
            }
        }
    }

    #[test]
    fn the_language_follows_the_locale() {
        assert_eq!(Lang::from_code("fr_FR.UTF-8"), Lang::Fr);
        assert_eq!(Lang::from_code("en_US.UTF-8"), Lang::En);
        assert_eq!(Lang::from_code("ja_JP.UTF-8"), Lang::En);
        assert_eq!(Lang::from_code(""), Lang::En);
    }

    #[test]
    fn text_is_drawn_inside_its_measure() {
        let mut f = Frame::new(100, 20);
        text(&mut f, 10, 5, "AB", 1, 1, false);
        let xs: Vec<i32> = (0..100).filter(|&x| (0..20).any(|y| f.get(x, y) == Some(1))).collect();
        assert!(!xs.is_empty());
        assert!(*xs.first().unwrap() >= 10 && *xs.last().unwrap() < 10 + width("AB", 1), "{xs:?}");
        let mut g = Frame::new(100, 20);
        text(&mut g, 0, 0, "ab", 1, 1, false);
        let mut h = Frame::new(100, 20);
        text(&mut h, 0, 0, "AB", 1, 1, false);
        assert_eq!(g.pixels(), h.pixels(), "lower case draws as capitals");
    }
}
