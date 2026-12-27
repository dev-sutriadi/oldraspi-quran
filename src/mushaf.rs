//! A page of the Madinah mushaf, drawn with its own QCF font: every word is one glyph or
//! two, placed on the same lines as in print.

use crate::arabic::{blend, Arabic};
use crate::data::{data, PAGE_COUNT};
use crate::online::PageLayout;
use ab_glyph::{Font as _, FontVec, PxScale};
use ruztpi_ui::draw::{Canvas, Rect};

const LINES: usize = 15;

pub struct Page {
    pub number: usize,
    layout: PageLayout,
    font: FontVec,
    /// The words drawn and the verse of each, for clicks.
    seen: Vec<(Rect, usize)>,
}

/// What stands on a line that has no words.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Heading {
    Name(usize),
    Basmalah(usize),
}

/// Surah names and basmalahs take the empty lines before the first verse of a surah. A
/// heading at the foot of a page belongs to the surah that starts on the next one.
fn headings(layout: &PageLayout) -> Vec<(usize, Heading)> {
    let mut out = Vec::new();
    let mut add = |line: usize, surah: usize, basmalah: bool| {
        if (1..=LINES).contains(&line) {
            out.push((line, if basmalah { Heading::Basmalah(surah) } else { Heading::Name(surah) }));
        }
    };
    // Al-Fatihah has the basmalah as its first verse, At-Taubah has none.
    let has_basmalah = |surah: usize| surah != 1 && surah != 9;
    let taken = |line: usize| layout.lines.iter().any(|l| l.0 == line);
    let mut started = Vec::new();
    for (line, words) in &layout.lines {
        for w in words.iter().filter(|w| w.ayah == 1) {
            if started.contains(&w.surah) {
                continue;
            }
            started.push(w.surah);
            let mut above = line - 1;
            if has_basmalah(w.surah) && !taken(above) {
                add(above, w.surah, true);
                above = above.saturating_sub(1);
            }
            if !taken(above) {
                add(above, w.surah, false);
            }
        }
    }
    if let Some((line, words)) = layout.lines.last() {
        if let Some(next) = words.last().map(|w| w.surah + 1).filter(|&s| s <= 114) {
            // Pages 1 and 2 are short by design.
            let full = !matches!(layout.lines.first(), Some((_, w)) if w.first().is_some_and(|w| w.surah <= 2 && w.ayah == 1));
            if full && *line < LINES {
                add(line + 1, next, false);
                if has_basmalah(next) {
                    add(line + 2, next, true);
                }
            }
        }
    }
    out
}

impl Page {
    pub fn new(number: usize, layout: PageLayout, font: Vec<u8>) -> Result<Self, String> {
        let font = FontVec::try_from_vec(font).map_err(|_| "Huruf halaman rusak.".to_string())?;
        Ok(Page { number: number.clamp(1, PAGE_COUNT), layout, font, seen: Vec::new() })
    }

    /// Width of a word in font units.
    fn units(&self, glyphs: &str) -> f32 {
        glyphs.chars().map(|c| self.font.h_advance_unscaled(self.font.glyph_id(c))).sum()
    }

    /// Draws the page as large as the pane allows, with the verse `selected` marked.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, c: &mut Canvas, arabic: &mut Arabic, pane: Rect, selected: usize, ink: u32, mark: u32) {
        self.seen.clear();
        let upem = self.font.units_per_em().unwrap_or(2048.0);
        // The two ornamental pages at the start have fewer, shorter lines.
        let short = self.number <= 2;
        let rows = if short { 8 } else { LINES };
        let line_h = (pane.h - 8) / rows as i32;
        // Gaps between the words of a line, as a part of the letter size.
        let gap = 0.08;
        let width_in_em = |words: &[crate::online::Word]| {
            words.iter().map(|w| self.units(&w.glyphs) / upem).sum::<f32>() + gap * words.len().saturating_sub(1) as f32
        };
        let widest = self.layout.lines.iter().map(|l| width_in_em(&l.1)).fold(1.0, f32::max);
        let em = ((pane.w - 24) as f32 / widest).min(line_h as f32 / 1.6);
        let width = widest * em;
        let left = pane.x as f32 + (pane.w as f32 - width) / 2.0;
        let scale = PxScale::from(em * self.font.height_unscaled() / upem);
        let top = pane.y + 4 + (pane.h - 8 - line_h * rows as i32) / 2;
        let baseline = |line: usize| top + (line as i32 - 1) * line_h + line_h * 7 / 10;

        let d = data();
        for (line, heading) in headings(&self.layout) {
            let (surah, text) = match heading {
                Heading::Name(s) => (s, format!("سورة {}", d.surahs[s - 1].arabic)),
                Heading::Basmalah(s) => (s, d.basmalah(d.surahs[s - 1].start).unwrap_or_default().to_string()),
            };
            let size = em * 0.75;
            let Some(shaped) = arabic.layout(&text, size, pane.w as f32).into_iter().next() else { continue };
            if matches!(heading, Heading::Name(_)) && surah > 0 {
                let r = Rect::new(left as i32, baseline(line) - line_h * 6 / 10, width as i32, line_h * 8 / 10);
                c.fill(r, mark);
            }
            let x = pane.x as f32 + (pane.w as f32 - shaped.width) / 2.0;
            arabic.draw(c, &shaped, x, baseline(line), size, ink, pane);
        }

        for (line, words) in &self.layout.lines {
            let used: f32 = words.iter().map(|w| self.units(&w.glyphs) / upem * em).sum();
            // Lines are justified, except where print centres a short one.
            let justify = !short && words.len() > 1 && used > width * 0.8;
            let space = if justify { (width - used) / (words.len() - 1) as f32 } else { gap * em };
            let line_width = used + space * words.len().saturating_sub(1) as f32;
            let base = baseline(*line);
            let mut x = left + (width + line_width) / 2.0;
            for word in words {
                let w = self.units(&word.glyphs) / upem * em;
                let verse = d.verse(word.surah, word.ayah).unwrap_or(0);
                let r = Rect::new((x - w - space / 2.0) as i32, base - line_h * 7 / 10, (w + space).ceil() as i32, line_h);
                if verse == selected {
                    c.fill(r, mark);
                }
                self.seen.push((r, verse));
                // Right to left: the first glyph of the word is its rightmost.
                for ch in word.glyphs.chars() {
                    let id = self.font.glyph_id(ch);
                    x -= self.font.h_advance_unscaled(id) / upem * em;
                    let Some(o) = self.font.outline_glyph(id.with_scale(scale)) else { continue };
                    let b = o.px_bounds();
                    o.draw(|gx, gy, v| {
                        let px = (x + b.min.x).round() as i32 + gx as i32;
                        let py = base + b.min.y.round() as i32 + gy as i32;
                        if pane.contains(px, py) && px >= 0 && py >= 0 && px < c.w && py < c.h {
                            let p = &mut c.px[(py * c.w + px) as usize];
                            *p = blend(*p, ink, (v.clamp(0.0, 1.0) * 255.0) as u8);
                        }
                    });
                }
                x -= space;
            }
        }
    }

    /// The verse of the word at this point of the window.
    pub fn at(&self, x: i32, y: i32) -> Option<usize> {
        self.seen.iter().find(|s| s.0.contains(x, y)).map(|s| s.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::Word;

    fn layout(lines: &[(usize, usize, usize)]) -> PageLayout {
        let word = |surah, ayah| Word { glyphs: String::new(), surah, ayah };
        PageLayout { lines: lines.iter().map(|&(l, s, a)| (l, vec![word(s, a)])).collect() }
    }

    #[test]
    fn headings_take_the_empty_lines() {
        use Heading::{Basmalah, Name};
        // Page 1 and page 2.
        assert_eq!(headings(&layout(&[(2, 1, 1), (3, 1, 2)])), [(1, Name(1))]);
        assert_eq!(headings(&layout(&[(3, 2, 1), (4, 2, 2)])), [(2, Basmalah(2)), (1, Name(2))]);
        // The last three surahs, on page 604.
        let last = layout(&[(3, 112, 1), (4, 112, 3), (7, 113, 1), (9, 113, 5), (12, 114, 1), (15, 114, 6)]);
        assert_eq!(headings(&last).len(), 6);
        // A surah name at the foot of a page, its basmalah at the head of the next.
        assert_eq!(headings(&layout(&[(1, 8, 70), (14, 8, 75)])), [(15, Name(9))]);
        assert_eq!(headings(&layout(&[(1, 9, 90), (14, 9, 93)])), [(15, Name(10))]);
    }
}
