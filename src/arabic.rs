//! Arabic with all its marks: shaped by `rustybuzz` (a port of HarfBuzz) with the Amiri Quran
//! font and drawn glyph by glyph. DejaVu and simple letter joining cannot place the marks of
//! the mushaf, so the text of the verses always goes through here.

use ab_glyph::{Font as _, FontRef, GlyphId, PxScale};
use ruztpi_ui::draw::{Canvas, Rect};
use rustybuzz::{Direction, Face, UnicodeBuffer};
use std::collections::HashMap;

const FONT: &[u8] = include_bytes!("../assets/AmiriQuran-Regular.ttf");
const MAX_GLYPHS: usize = 1500;

#[derive(Clone, Copy)]
pub struct Placed {
    id: u16,
    x: f32,
    y: f32,
}

/// One line of a verse: glyphs from the left edge of the line.
pub struct Line {
    glyphs: Vec<Placed>,
    pub width: f32,
}

struct Bitmap {
    left: i32,
    top: i32,
    w: i32,
    data: Vec<u8>,
}

pub struct Arabic {
    face: Face<'static>,
    font: FontRef<'static>,
    cache: HashMap<(u16, u32), Bitmap>,
}

/// `ink` over `paper` with the coverage `a`.
pub fn blend(paper: u32, ink: u32, a: u8) -> u32 {
    let a = u32::from(a);
    let mix = |shift: u32| (((paper >> shift & 255) * (255 - a) + (ink >> shift & 255) * a) / 255) << shift;
    mix(16) | mix(8) | mix(0)
}

/// The end-of-verse sign with the number in Arabic digits, which the font draws inside it.
pub fn verse_end(number: usize) -> String {
    let digits: String =
        number.to_string().bytes().filter_map(|b| char::from_u32(0x660 + u32::from(b - b'0'))).collect();
    format!("\u{6dd}{digits}")
}

/// A letter that stands on the line. Many Arabic marks also count as "alphabetic" in Unicode.
fn is_letter(c: char) -> bool {
    c.is_ascii_alphabetic() || matches!(c, '\u{621}'..='\u{64a}' | '\u{671}'..='\u{6d3}' | '\u{6d5}')
}

/// Words to break lines between. A sign standing alone (a pause mark) stays with its word.
fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split(' ').filter(|w| !w.is_empty()) {
        match out.last_mut() {
            Some(last) if !word.chars().any(is_letter) && !word.starts_with('\u{6dd}') => {
                last.push(' ');
                last.push_str(word);
            }
            _ => out.push(word.to_string()),
        }
    }
    out
}

impl Arabic {
    pub fn load() -> Self {
        Arabic {
            face: Face::from_slice(FONT, 0).expect("the built-in font"),
            font: FontRef::try_from_slice(FONT).expect("the built-in font"),
            cache: HashMap::new(),
        }
    }

    /// Glyphs of one word, in the order drawn from left to right, and its width.
    fn shape(&self, word: &str, em: f32) -> (Vec<Placed>, f32) {
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(word);
        // The number inside the end-of-verse sign reads from left to right.
        let number = word.starts_with('\u{6dd}');
        buffer.set_direction(if number { Direction::LeftToRight } else { Direction::RightToLeft });
        buffer.set_script(rustybuzz::script::ARABIC);
        let out = rustybuzz::shape(&self.face, &[], buffer);
        let unit = em / self.face.units_per_em() as f32;
        let mut pen = 0.0;
        let glyphs = out
            .glyph_infos()
            .iter()
            .zip(out.glyph_positions())
            .map(|(i, p)| {
                let g = Placed {
                    id: i.glyph_id as u16,
                    x: pen + p.x_offset as f32 * unit,
                    y: -p.y_offset as f32 * unit,
                };
                pen += p.x_advance as f32 * unit;
                g
            })
            .collect();
        (glyphs, pen)
    }

    /// Breaks `text` into lines no wider than `max` pixels; `em` is the size of the letters.
    pub fn layout(&self, text: &str, em: f32, max: f32) -> Vec<Line> {
        let space = em * 0.25;
        let mut lines: Vec<Vec<(Vec<Placed>, f32)>> = vec![Vec::new()];
        let mut used = 0.0;
        for word in words(text) {
            let shaped = self.shape(&word, em);
            let line = lines.last_mut().expect("at least one line");
            if !line.is_empty() && used + space + shaped.1 > max {
                used = shaped.1;
                lines.push(vec![shaped]);
            } else {
                used += if line.is_empty() { shaped.1 } else { space + shaped.1 };
                line.push(shaped);
            }
        }
        lines
            .into_iter()
            .map(|words| {
                // The first word of the line is the rightmost one.
                let mut glyphs = Vec::new();
                let mut pen = 0.0;
                for (i, (word, width)) in words.iter().rev().enumerate() {
                    pen += if i > 0 { space } else { 0.0 };
                    glyphs.extend(word.iter().map(|g| Placed { x: g.x + pen, ..*g }));
                    pen += width;
                }
                Line { glyphs, width: pen }
            })
            .collect()
    }

    /// Height of one line: the marks above and below need much room.
    pub fn line_height(em: f32) -> i32 {
        (em * 2.0).round() as i32
    }

    /// Draws a line with its left end at `x` and its baseline at `base`, inside `clip`.
    pub fn draw(&mut self, c: &mut Canvas, line: &Line, x: f32, base: i32, em: f32, color: u32, clip: Rect) {
        let height = self.font.height_unscaled();
        let upem = self.font.units_per_em().unwrap_or(1000.0);
        let scale = PxScale::from(em * height / upem);
        for g in &line.glyphs {
            if self.cache.len() >= MAX_GLYPHS {
                self.cache.clear();
            }
            let font = &self.font;
            let bitmap = self.cache.entry((g.id, em.to_bits())).or_insert_with(|| {
                let mut b = Bitmap { left: 0, top: 0, w: 0, data: Vec::new() };
                if let Some(o) = font.outline_glyph(GlyphId(g.id).with_scale(scale)) {
                    let r = o.px_bounds();
                    (b.left, b.top, b.w) = (r.min.x as i32, r.min.y as i32, r.width() as i32);
                    b.data = vec![0; b.w as usize * r.height() as usize];
                    o.draw(|x, y, v| {
                        if let Some(d) = b.data.get_mut(y as usize * b.w as usize + x as usize) {
                            *d = (v.clamp(0.0, 1.0) * 255.0) as u8;
                        }
                    });
                }
                b
            });
            let left = (x + g.x).round() as i32 + bitmap.left;
            let top = base + g.y.round() as i32 + bitmap.top;
            for (i, &a) in bitmap.data.iter().enumerate() {
                let (px, py) = (left + i as i32 % bitmap.w, top + i as i32 / bitmap.w);
                if a > 0 && clip.contains(px, py) && px >= 0 && py >= 0 && px < c.w && py < c.h {
                    let p = &mut c.px[(py * c.w + px) as usize];
                    *p = blend(*p, color, a);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{data, VERSES};

    /// A character the font lacks would show as a box, or vanish.
    #[test]
    fn the_font_has_every_character_of_the_text() {
        let font = FontRef::try_from_slice(FONT).unwrap();
        for v in 0..VERSES {
            for ch in data().arabic(v).chars().chain(verse_end(286).chars()) {
                assert!(ch == ' ' || font.glyph_id(ch).0 != 0, "U+{:04X} in {}", ch as u32, data().reference(v));
            }
        }
    }

    #[test]
    fn lines_fit_and_keep_every_word() {
        let a = Arabic::load();
        let text = data().arabic(data().verse(2, 282).unwrap());
        let lines = a.layout(text, 24.0, 300.0);
        assert!(lines.len() > 10);
        assert!(lines.iter().all(|l| l.width <= 300.0 && !l.glyphs.is_empty()));
        assert_eq!(words("a b"), ["a", "b"]);
        assert_eq!(words("ab \u{6d6} cd"), ["ab \u{6d6}", "cd"]);
        assert_eq!(verse_end(12), "\u{6dd}\u{661}\u{662}");
    }
}
