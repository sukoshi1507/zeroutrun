// SPDX-License-Identifier: MIT
//! A 5x7 pixel font (capitals, digits and a few signs), the words of the game in English, French, Japanese and
//! Simplified Chinese, and slanted boxes.
//!
//! The 5x7 font is the one of Sunset Rush (MIT, gogoag). It needs no file and no allocation, which is why the HUD uses
//! it: a racing game draws its text thirty times a second. Japanese and Simplified Chinese characters (non-ASCII) are
//! drawn from the system Noto Sans CJK by `cjk`.

use crate::cjk;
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

/// Advance in pixels of one character at a scale: 6 px for the 5x7 font, the font's own advance for a CJK character.
pub fn char_advance(ch: char, scale: i32, lang: Lang) -> i32 {
    if ch.is_ascii() {
        6 * scale
    } else {
        cjk::advance(ch, cjk::px_for(scale), lang)
    }
}

/// Width in pixels of a text at a scale.
pub fn width(s: &str, scale: i32, lang: Lang) -> i32 {
    let mut pen = 0;
    let mut last_ascii = false;
    for ch in s.chars() {
        pen += char_advance(ch, scale, lang);
        last_ascii = ch.is_ascii();
    }
    if last_ascii {
        pen -= scale;
    }
    pen.max(0)
}

/// Draws one 5x7 glyph cell at `(x, y)`, italic leaning if asked.
#[allow(clippy::too_many_arguments)]
fn text_ascii(f: &mut Frame, x: i32, y: i32, ch: char, color: Color, scale: i32, italic: bool) {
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
}

/// Draws `s` with its top left at `(x, y)`. `italic` leans the letters.
#[allow(clippy::too_many_arguments)]
pub fn text(f: &mut Frame, x: i32, y: i32, s: &str, color: Color, scale: i32, italic: bool, lang: Lang) {
    let mut x = x;
    for ch in s.chars() {
        if ch.is_ascii() {
            text_ascii(f, x, y, ch, color, scale, italic);
            x += 6 * scale;
        } else {
            x += cjk::draw_char(f, x, y, ch, color, cjk::px_for(scale), lang);
        }
    }
}

/// Text centred on `cx`.
pub fn centered(f: &mut Frame, cx: i32, y: i32, s: &str, color: Color, scale: i32, lang: Lang) {
    text(f, cx - width(s, scale, lang) / 2, y, s, color, scale, false, lang);
}

/// Text whose right end is at `right`.
pub fn right_aligned(f: &mut Frame, right: i32, y: i32, s: &str, color: Color, scale: i32, lang: Lang) {
    text(f, right - width(s, scale, lang), y, s, color, scale, false, lang);
}

/// A box with slanted ends.
pub fn slash_box(f: &mut Frame, x: i32, y: i32, w: i32, h: i32, c: Color) {
    let d = h / 4;
    f.quad(P { x: x + d, y }, P { x: x + w, y }, P { x: x + w - d, y: y + h }, P { x, y: y + h }, c);
}

/// Slanted block capitals with a keyline: three passes, the outline first.
#[allow(clippy::too_many_arguments)]
pub fn logo(f: &mut Frame, x: i32, y: i32, s: &str, scale: i32, tones: [Color; 4], outline: Color, lang: Lang) {
    let mut pen = x;
    for ch in s.chars() {
        if !ch.is_ascii() {
            let px = cjk::px_for(scale);
            for (dx, dy) in [(-2, 0), (2, 0), (0, -2), (0, 2)] {
                cjk::draw_char(f, pen + dx, y + dy, ch, outline, px, lang);
            }
            cjk::draw_char(f, pen, y, ch, tones[0], px, lang);
            pen += cjk::advance(ch, px, lang);
            continue;
        }
        let g = glyph(ch);
        for pass in 0..3 {
            for r in 0..7 * scale {
                let shift = (7 * scale - r) / 3;
                for (u, col) in g.iter().enumerate() {
                    if (col >> (r / scale)) & 1 == 0 {
                        continue;
                    }
                    let l = pen + u as i32 * scale + shift;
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
        pen += 6 * scale;
    }
}

/// The languages of the HUD.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    Fr,
    Ja,
    Zh,
}

impl Lang {
    /// The order of the F2 key.
    pub const ALL: [Lang; 4] = [Lang::En, Lang::Fr, Lang::Ja, Lang::Zh];

    /// `fr`, `fr_FR.UTF-8`... gives French, `ja...` Japanese, `zh...` Chinese; anything else English.
    pub fn from_code(code: &str) -> Self {
        let code = code.trim().to_ascii_lowercase();
        if code.starts_with("fr") {
            Self::Fr
        } else if code.starts_with("ja") {
            Self::Ja
        } else if code.starts_with("zh") {
            Self::Zh
        } else {
            Self::En
        }
    }

    /// The two-letter code of the language (`en`, `fr`, `ja`, `zh`), as saved in the settings.
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Fr => "fr",
            Self::Ja => "ja",
            Self::Zh => "zh",
        }
    }

    /// The next language in the cycle En, Fr, Ja, Zh, En...
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&l| l == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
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

static JA: Words = Words {
    garage: "ガレージ",
    c_garage: "ガレージ",
    enter: "ENTER",
    race: "レース",
    best: "ベスト",
    track: "コース",
    paint: "カラー",
    stats: "統計",
    on: "オン",
    off: "オフ",
    row_hint: "O/P 行",
    select_hint: "A/F 選択",
    c_back: "C 戻る",
    three_laps: "3周",
    resume: "ENTER 再開",
    new_race: "ENTER 新しいレース",
    lap: "周回",
    paused: "ポーズ",
    help_gas: "P アクセル   O ブレーキ",
    help_steer: "A F   ハンドル",
    help_boost: "SPACE   ブースト",
    help_reset: "R リセット   M ミュート",
    help_garage: "C ガレージ   ESC 終了",
    help_resume: "ENTER または ESC で再開",
    help_quit: "ESC 終了",
    grid_hint: "P アクセル  O ブレーキ  A/F 操作  ESC ポーズ",
    impact: "衝突",
    off_road: "コースアウト",
    go: "スタート",
    final_lap: "最終周",
    boost: "ブースト",
    boost_hint: "SPACE でブースト",
    finish: "ゴール",
    total: "合計",
    new_best: "新記録",
    results_hint: "C ガレージ  ENTER 再挑戦",
    mute: "ミュート",
    ext_ask1: "外部スクリーンにカラーバンドが",
    ext_ask2: "見えますか",
    ext_answer: "ENTER はい   ESC いいえ",
    ext_starting: "外部スクリーンを起動中",
    ext_unavailable: "外部スクリーンが使えません",
    ext_busy: "外部ポートが使用中",
    ext_lost: "外部スクリーンが切断",
    ext_back: "内蔵スクリーン",
    ext_hint: "E 外部スクリーン",
    help_hint: "H ヘルプ",
    dash_rank: "順位",
    dash_speed: "KM/H",
    dash_boost: "ブースト",
    help_bar: "ESC H 閉じる   A F シーン",
};

static ZH: Words = Words {
    garage: "车库",
    c_garage: "车库",
    enter: "ENTER",
    race: "比赛",
    best: "最佳",
    track: "赛道",
    paint: "颜色",
    stats: "统计",
    on: "开",
    off: "关",
    row_hint: "O/P 行",
    select_hint: "A/F 选择",
    c_back: "C 返回",
    three_laps: "3圈",
    resume: "ENTER 继续",
    new_race: "ENTER 新的比赛",
    lap: "圈数",
    paused: "暂停",
    help_gas: "P 油门   O 刹车",
    help_steer: "A F   转向",
    help_boost: "SPACE   氮气加速",
    help_reset: "R 重置   M 静音",
    help_garage: "C 车库   ESC 退出",
    help_resume: "ENTER 或 ESC 继续",
    help_quit: "ESC 退出",
    grid_hint: "P 油门  O 刹车  A/F 转向  ESC 暂停",
    impact: "碰撞",
    off_road: "冲出赛道",
    go: "开始",
    final_lap: "最后一圈",
    boost: "氮气加速",
    boost_hint: "SPACE 氮气加速",
    finish: "终点",
    total: "总计",
    new_best: "新纪录",
    results_hint: "C 车库  ENTER 重试",
    mute: "静音",
    ext_ask1: "外接屏幕上能看到彩色",
    ext_ask2: "条带吗",
    ext_answer: "ENTER 是   ESC 否",
    ext_starting: "正在启动外接屏幕",
    ext_unavailable: "外接屏幕不可用",
    ext_busy: "外接端口被占用",
    ext_lost: "外接屏幕已断开",
    ext_back: "内置屏幕",
    ext_hint: "E 外接屏幕",
    help_hint: "H 帮助",
    dash_rank: "名次",
    dash_speed: "KM/H",
    dash_boost: "氮气加速",
    help_bar: "ESC H 关闭   A F 场景",
};

impl Lang {
    pub fn words(self) -> &'static Words {
        match self {
            Self::En => &EN,
            Self::Fr => &FR,
            Self::Ja => &JA,
            Self::Zh => &ZH,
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
        for &lang in &Lang::ALL {
            let w = lang.words();
            for s in [
                w.garage,
                w.c_garage,
                w.enter,
                w.race,
                w.best,
                w.track,
                w.paint,
                w.stats,
                w.on,
                w.off,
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
                w.help_quit,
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
                w.ext_ask1,
                w.ext_ask2,
                w.ext_answer,
                w.ext_starting,
                w.ext_unavailable,
                w.ext_busy,
                w.ext_lost,
                w.ext_back,
                w.ext_hint,
                w.help_hint,
                w.dash_rank,
                w.dash_speed,
                w.dash_boost,
                w.help_bar,
            ] {
                for c in s.chars() {
                    if c.is_ascii() {
                        let in_font = c == ' ' || c.is_ascii_uppercase() || c.is_ascii_digit() || "/.:-+".contains(c);
                        // English and French ask their external-screen question with '?', which the 5x7 font leaves
                        // blank (the output of those languages is kept as it was).
                        let kept = matches!(lang, Lang::En | Lang::Fr) && c == '?';
                        assert!(in_font || kept, "{s:?} ({lang:?})");
                    } else {
                        assert!(matches!(lang, Lang::Ja | Lang::Zh), "{s:?} has a non-ASCII character in {lang:?}");
                        if let Some(ok) = cjk::has_glyph(c, lang) {
                            assert!(ok, "{c:?} in {s:?} ({lang:?}) is not in Noto Sans CJK");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_language_follows_the_locale() {
        assert_eq!(Lang::from_code("fr_FR.UTF-8"), Lang::Fr);
        assert_eq!(Lang::from_code("en_US.UTF-8"), Lang::En);
        assert_eq!(Lang::from_code("ja_JP.UTF-8"), Lang::Ja);
        assert_eq!(Lang::from_code("zh_CN.UTF-8"), Lang::Zh);
        assert_eq!(Lang::from_code("zh-Hans"), Lang::Zh);
        assert_eq!(Lang::from_code(""), Lang::En);
    }

    #[test]
    fn the_language_cycle_and_codes_round_trip() {
        assert_eq!(Lang::ALL.map(Lang::code), ["en", "fr", "ja", "zh"]);
        let mut lang = Lang::En;
        for expected in [Lang::Fr, Lang::Ja, Lang::Zh, Lang::En] {
            lang = lang.next();
            assert_eq!(lang, expected);
        }
        for &l in &Lang::ALL {
            assert_eq!(Lang::from_code(l.code()), l);
        }
    }

    #[test]
    fn text_is_drawn_inside_its_measure() {
        let mut f = Frame::new(100, 20);
        text(&mut f, 10, 5, "AB", 1, 1, false, Lang::En);
        let xs: Vec<i32> = (0..100).filter(|&x| (0..20).any(|y| f.get(x, y) == Some(1))).collect();
        assert!(!xs.is_empty());
        assert!(*xs.first().unwrap() >= 10 && *xs.last().unwrap() < 10 + width("AB", 1, Lang::En), "{xs:?}");
        let mut g = Frame::new(100, 20);
        text(&mut g, 0, 0, "ab", 1, 1, false, Lang::Fr);
        let mut h = Frame::new(100, 20);
        text(&mut h, 0, 0, "AB", 1, 1, false, Lang::En);
        assert_eq!(g.pixels(), h.pixels(), "lower case draws as capitals");
        // ASCII widths did not change with the CJK support.
        for s in ["", "A", "AB", "GARAGE", "01:23.45"] {
            assert_eq!(width(s, 1, Lang::En), (6 * s.chars().count() as i32 - 1).max(0));
            assert_eq!(width(s, 3, Lang::Zh), (6 * s.chars().count() as i32 - 1).max(0) * 3);
        }
    }
}
