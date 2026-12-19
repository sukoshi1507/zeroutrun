// SPDX-License-Identifier: MIT
//! Japanese and Simplified Chinese glyphs from the system Noto Sans CJK (Regular). The 19 MB font collection is
//! memory-mapped and never read whole (the device has 512 MB of RAM); glyphs are outlined on demand by ab_glyph, alpha
//! blended into the RGB565 frame, and cached per (char, size, face). When no font file is found everything still works:
//! a CJK character is then drawn as a small 5x7 box outline, without panicking or blocking.

use crate::frame::{blend565, Color, Frame};
use crate::text::Lang;
use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

/// Size of a CJK glyph at scale 1, in pixels (the em size).
pub const CJK_PX: i32 = 9;
/// Height of a line of CJK text at scale 1 (9 px glyph, 11 px line box).
pub const LINE_PX: i32 = 11;

// Debian's fonts-noto-cjk and Arch's noto-fonts-cjk ship the collection under different directories. Each path is
// tried in order; the first one that maps serves both faces.
const REGULAR: [&str; 6] = [
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Medium.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Medium.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc",
];

/// Maps the first font file found, once for the whole process, read-only and lazy.
fn map_font() -> Option<&'static [u8]> {
    static MAP: OnceLock<Option<&'static [u8]>> = OnceLock::new();
    *MAP.get_or_init(|| {
        for p in REGULAR {
            let Ok(file) = std::fs::File::open(p) else { continue };
            // SAFETY: read-only mapping of a system font file that is not modified while the app runs.
            if let Ok(map) = unsafe { memmap2::Mmap::map(&file) } {
                let data: &'static [u8] = Box::leak(Box::new(map));
                return Some(data);
            }
        }
        None
    })
}

struct Fonts {
    /// Face 0: Japanese.
    ja: Option<FontRef<'static>>,
    /// Face 2: Simplified Chinese (same Latin letters, different Han glyphs).
    zh: Option<FontRef<'static>>,
}

fn scale_for(f: &FontRef<'static>, px: i32) -> PxScale {
    PxScale::from(px.max(1) as f32 * f.height_unscaled() / f.units_per_em().unwrap_or(1000.0))
}

fn fonts() -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(|| {
        let data = map_font();
        let open = |face| data.and_then(|d| FontRef::try_from_slice_and_index(d, face).ok());
        Fonts { ja: open(0), zh: open(2) }
    })
}

fn font(lang: Lang) -> Option<&'static FontRef<'static>> {
    let f = fonts();
    match lang {
        Lang::Zh => f.zh.as_ref(),
        _ => f.ja.as_ref(),
    }
}

fn face(lang: Lang) -> u8 {
    u8::from(matches!(lang, Lang::Zh))
}

/// Pixel size of CJK text at a scale: 9 px, times the scale, capped at 24 px.
pub fn px_for(scale: i32) -> i32 {
    (CJK_PX * scale.max(1)).min(24)
}

/// Scale of the fallback box outline for a glyph size.
fn box_scale(px: i32) -> i32 {
    (px.max(1) as f32 / CJK_PX as f32).round().max(1.0) as i32
}

fn box_advance(px: i32) -> i32 {
    6 * box_scale(px)
}

/// Baseline offset from the top of the 5x7 capital box: the top of a 9 px CJK glyph sits one pixel above the
/// capital top, its bottom one pixel below, so mixed Latin and CJK lines look level.
pub fn baseline(px: i32) -> i32 {
    (px.max(1) as f32 * 0.88).round() as i32 - 1
}

struct Glyph {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    coverage: Vec<u8>,
    advance: i32,
    missing: bool,
}

thread_local! {
    static CACHE: RefCell<HashMap<(char, i32, u8), Rc<Glyph>>> = RefCell::new(HashMap::new());
}

fn rasterise(f: &FontRef<'static>, ch: char, px: i32) -> Glyph {
    let px = px.max(1);
    let scale = scale_for(f, px);
    let id = f.glyph_id(ch);
    if id.0 == 0 {
        return Glyph { x: 0, y: 0, w: 0, h: 0, coverage: Vec::new(), advance: box_advance(px), missing: true };
    }
    let advance = f.as_scaled(scale).h_advance(id).round() as i32;
    let mut g = Glyph { x: 0, y: 0, w: 0, h: 0, coverage: Vec::new(), advance: advance.max(1), missing: false };
    if let Some(og) = f.outline_glyph(id.with_scale_and_position(scale, point(0.0, 0.0))) {
        let b = og.px_bounds();
        g.x = b.min.x.floor() as i32;
        g.y = b.min.y.floor() as i32;
        g.w = (b.max.x.ceil() - b.min.x.floor()) as i32;
        g.h = (b.max.y.ceil() - b.min.y.floor()) as i32;
        if g.w > 0 && g.h > 0 {
            g.coverage = vec![0; (g.w * g.h) as usize];
            og.draw(|x, y, cov| {
                let (x, y) = (x as i32, y as i32);
                if x >= 0 && y >= 0 && x < g.w && y < g.h {
                    g.coverage[(y * g.w + x) as usize] = (cov * 255.0).round() as u8;
                }
            });
        }
    } else {
        g.missing = true;
        g.advance = box_advance(px);
    }
    g
}

fn glyph(ch: char, px: i32, lang: Lang) -> Option<Rc<Glyph>> {
    let f = font(lang)?;
    let px = px.max(1);
    let key = (ch, px, face(lang));
    CACHE.with(|cache| Some(Rc::clone(cache.borrow_mut().entry(key).or_insert_with(|| Rc::new(rasterise(f, ch, px))))))
}

/// True when a Noto Sans CJK face could be mapped.
pub fn has_font() -> bool {
    font(Lang::Ja).is_some()
}

/// Whether `lang`'s face has a glyph for a non-ASCII `ch`; `None` when no font file is found.
pub fn has_glyph(ch: char, lang: Lang) -> Option<bool> {
    let f = font(lang)?;
    let id = f.glyph_id(ch);
    if id.0 == 0 {
        return Some(false);
    }
    let scale = scale_for(f, CJK_PX);
    Some(f.outline_glyph(id.with_scale_and_position(scale, point(0.0, 0.0))).is_some())
}

/// Horizontal advance of a non-ASCII character at `px` pixels, in pixels.
pub fn advance(ch: char, px: i32, lang: Lang) -> i32 {
    glyph(ch, px, lang).map_or_else(|| box_advance(px), |g| g.advance)
}

fn draw_box(f: &mut Frame, x: i32, y: i32, colour: Color, px: i32) -> i32 {
    let s = box_scale(px);
    let (w, h) = (5 * s, 7 * s);
    f.rect(x, y, w, s, colour);
    f.rect(x, y + h - s, w, s, colour);
    f.rect(x, y, s, h, colour);
    f.rect(x + w - s, y, s, h, colour);
    6 * s
}

/// Draws one non-ASCII character with its top-left in the 5x7 convention at `(x, y)`; returns the advance in pixels.
pub fn draw_char(f: &mut Frame, x: i32, y: i32, ch: char, colour: Color, px: i32, lang: Lang) -> i32 {
    let Some(g) = glyph(ch, px, lang).filter(|g| !g.missing) else {
        return draw_box(f, x, y, colour, px);
    };
    let gx = x + g.x;
    let gy = y + baseline(px) + g.y;
    let (x0, x1) = (gx.max(0), (gx + g.w).min(f.w));
    let (y0, y1) = (gy.max(0), (gy + g.h).min(f.h));
    if x1 > x0 && y1 > y0 {
        let fw = f.w;
        let px_buf = f.pixels_mut();
        for row in y0..y1 {
            let cov_row = ((row - gy) * g.w) as usize;
            let base = (row * fw) as usize;
            for col in x0..x1 {
                let cov = g.coverage[cov_row + (col - gx) as usize];
                if cov == 0 {
                    continue;
                }
                let weight = (i32::from(cov) * 32 + 127) / 255;
                let p = &mut px_buf[base + col as usize];
                *p = blend565(*p, colour, weight);
            }
        }
    }
    g.advance
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_fallback_are_sane() {
        assert_eq!(px_for(1), 9);
        assert_eq!(px_for(2), 18);
        assert_eq!(px_for(3), 24);
        assert_eq!(px_for(4), 24);
        assert!(advance('日', 9, Lang::Ja) > 0);
        assert!(advance('日', 18, Lang::Zh) > 0);
    }

    #[test]
    fn drawing_is_clipped_and_never_panics() {
        let mut f = Frame::new(40, 20);
        for lang in [Lang::Ja, Lang::Zh, Lang::En] {
            for (x, y) in [(-20, -20), (0, 0), (35, 15), (100, 100)] {
                let a = draw_char(&mut f, x, y, '日', 0xffff, 9, lang);
                assert!(a > 0);
            }
        }
    }

    #[test]
    fn a_glyph_draws_pixels_when_the_font_is_there() {
        if !has_font() {
            return;
        }
        assert_eq!(has_glyph('日', Lang::Ja), Some(true));
        let mut f = Frame::new(32, 24);
        f.clear(0);
        let a = draw_char(&mut f, 4, 4, '日', 0xffff, 9, Lang::Ja);
        assert!(a >= 6);
        assert!(f.pixels().iter().any(|&p| p != 0), "a glyph drew nothing");
    }
}
