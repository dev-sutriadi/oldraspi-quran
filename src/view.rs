//! The page: the verses of one surah, scrolled without laying out what is out of sight.

use crate::arabic::{verse_end, Arabic, Line};
use crate::data::{data, Language};
use crate::store::State;
use ruztpi_ui::draw::{Canvas, Fonts, Rect};
use std::collections::HashMap;

const PAD: i32 = 12;
const TEXT_H: i32 = 17;
const NAME_H: i32 = 46;
const NOTE_GAP: i32 = 6;
/// Verses kept laid out before the cache is emptied.
const MAX_BLOCKS: usize = 80;

struct Colors {
    paper: u32,
    selected: u32,
    ink: u32,
    soft: u32,
    note: u32,
    rule: u32,
    name: u32,
    mark: u32,
}

const DAY: Colors = Colors {
    paper: 0xfffdf4, selected: 0xeef3da, ink: 0x101010, soft: 0x3f4a3c, note: 0x6f7a68, rule: 0xd8d5c4, name: 0xdfe6d0, mark: 0x296931,
};
const NIGHT: Colors = Colors {
    paper: 0x14181a, selected: 0x222c28, ink: 0xe8e4d4, soft: 0xa9b3a4, note: 0x7d877a, rule: 0x30383a, name: 0x233126, mark: 0x8fcf8a,
};

/// One verse laid out. The first verse of a surah carries the surah's heading.
struct Block {
    bismillah: Vec<Line>,
    lines: Vec<Line>,
    translation: Vec<String>,
    notes: Vec<String>,
    heading: i32,
    height: i32,
}

#[derive(PartialEq, Clone, Copy)]
struct Shape {
    width: i32,
    size: u32,
    language: Language,
}

pub struct Reader {
    arabic: Arabic,
    cache: HashMap<usize, Block>,
    shape: Option<Shape>,
    /// The verse at the top of the page and how many of its pixels are above the edge.
    pub top: usize,
    offset: i32,
    /// Verses drawn, with where their top and bottom are on the window.
    seen: Vec<(usize, i32, i32)>,
}

impl Reader {
    pub fn new() -> Self {
        Reader { arabic: Arabic::load(), cache: HashMap::new(), shape: None, top: 0, offset: 0, seen: Vec::new() }
    }

    /// The shaper of Arabic text, which the pages of the mushaf use for their headings.
    pub fn arabic(&mut self) -> &mut Arabic {
        &mut self.arabic
    }

    pub fn go(&mut self, verse: usize) {
        self.top = verse;
        self.offset = 0;
        self.seen.clear();
    }

    fn shape(&mut self, page: Rect, state: &State) {
        let shape = Shape { width: page.w, size: state.size, language: state.language };
        if self.shape != Some(shape) {
            self.shape = Some(shape);
            self.cache.clear();
        }
    }

    fn block(&mut self, verse: usize, fonts: &mut Fonts) -> &Block {
        if self.cache.len() >= MAX_BLOCKS && !self.cache.contains_key(&verse) {
            self.cache.clear();
        }
        let shape = self.shape.expect("shaped before blocks are asked for");
        let arabic = &self.arabic;
        self.cache.entry(verse).or_insert_with(|| {
            let d = data();
            let (_, number) = d.place(verse);
            let em = shape.size as f32;
            let width = (shape.width - 2 * PAD).max(40);
            let text = format!("{} {}", d.arabic(verse), verse_end(number));
            let lines = arabic.layout(&text, em, width as f32);
            let (translation, notes) = match d.translation(verse, shape.language) {
                Some(t) => (
                    fonts.wrap(&format!("{number}. {}", t.text), width),
                    fonts.wrap(&t.notes, width - 14),
                ),
                None => (Vec::new(), Vec::new()),
            };
            let bismillah = d.basmalah(verse).map(|b| arabic.layout(b, em, width as f32)).unwrap_or_default();
            let lh = Arabic::line_height(em);
            let heading = if number == 1 { NAME_H + bismillah.len() as i32 * lh } else { 0 };
            let height = heading + lines.len() as i32 * lh + translation.len() as i32 * TEXT_H + notes_height(&notes) + 2 * PAD;
            Block { bismillah, lines, translation, notes, heading, height }
        })
    }

    /// Moves the page down by `by` pixels, staying inside the surah.
    pub fn scroll(&mut self, by: i32, page: Rect, state: &State, fonts: &mut Fonts) {
        self.shape(page, state);
        let s = &data().surahs[data().place(self.top).0];
        let (first, last) = (s.start, s.start + s.len - 1);
        self.offset += by;
        while self.offset < 0 && self.top > first {
            self.top -= 1;
            self.offset += self.block(self.top, fonts).height;
        }
        self.offset = self.offset.max(0);
        while self.top < last {
            let h = self.block(self.top, fonts).height;
            if self.offset < h {
                break;
            }
            self.offset -= h;
            self.top += 1;
        }
        // No empty space below the last verse while there is text above to show.
        let mut below = -self.offset;
        let mut v = self.top;
        while v <= last && below < page.h {
            below += self.block(v, fonts).height;
            v += 1;
        }
        let mut missing = page.h - below;
        while missing > 0 && (self.offset > 0 || self.top > first) {
            if self.offset == 0 {
                self.top -= 1;
                self.offset = self.block(self.top, fonts).height;
            }
            let step = missing.min(self.offset);
            self.offset -= step;
            missing -= step;
        }
    }

    pub fn draw(&mut self, c: &mut Canvas, fonts: &mut Fonts, page: Rect, state: &State, selected: usize) {
        // A page of another width starts again at the top of the verse.
        self.scroll(0, page, state, fonts);
        let colors = if state.night { NIGHT } else { DAY };
        let em = state.size as f32;
        let lh = Arabic::line_height(em);
        c.fill(page, colors.paper);
        let (surah, _) = data().place(self.top);
        let s = &data().surahs[surah];
        let mut seen = Vec::new();
        let mut y = page.y - self.offset;
        let mut verse = self.top;
        while verse < s.start + s.len && y < page.y + page.h {
            self.block(verse, fonts);
            let block = &self.cache[&verse];
            let h = block.height;
            let body = y + block.heading;
            if verse == selected {
                fill(c, page, Rect::new(page.x, body, page.w, h - block.heading), colors.selected);
            }
            if block.heading > 0 {
                fill(c, page, Rect::new(page.x + PAD, y + 8, page.w - 2 * PAD, NAME_H - 14), colors.name);
                let meaning = match state.language {
                    Language::English => s.meaning_en,
                    _ => s.meaning_id,
                };
                let title = format!("{}. {} ({meaning})", surah + 1, s.name);
                let aw = fonts.width(s.arabic);
                let title = fonts.fit(&title, page.w - 2 * PAD - aw - 30);
                text(c, fonts, page, page.x + PAD + 8, y + 17, &title, colors.ink);
                text(c, fonts, page, page.x + page.w - PAD - 8 - aw, y + 17, s.arabic, colors.ink);
                let mut base = y + NAME_H + (em * 1.3) as i32;
                for line in &block.bismillah {
                    let x = page.x as f32 + (page.w as f32 - line.width) / 2.0;
                    self.arabic.draw(c, line, x, base, em, colors.ink, page);
                    base += lh;
                }
            }
            let mut base = body + PAD + (em * 1.3) as i32;
            for line in &block.lines {
                if base + lh > page.y && base - lh * 2 < page.y + page.h {
                    let x = (page.x + page.w - PAD) as f32 - line.width;
                    self.arabic.draw(c, line, x, base, em, colors.ink, page);
                }
                base += lh;
            }
            let mut ty = body + PAD + block.lines.len() as i32 * lh;
            for line in &block.translation {
                text(c, fonts, page, page.x + PAD, ty, line, colors.soft);
                ty += TEXT_H;
            }
            ty += NOTE_GAP;
            for line in &block.notes {
                text(c, fonts, page, page.x + PAD + 14, ty, line, colors.note);
                ty += TEXT_H;
            }
            if state.bookmarks.binary_search(&verse).is_ok() {
                fill(c, page, Rect::new(page.x + 3, body + 4, 4, h - block.heading - 8), colors.mark);
            }
            fill(c, page, Rect::new(page.x + PAD, y + h - 1, page.w - 2 * PAD, 1), colors.rule);
            seen.push((verse, y, y + h));
            y += h;
            verse += 1;
        }
        self.seen = seen;
    }

    /// The verse drawn at this height of the window.
    pub fn at(&self, y: i32, page: Rect) -> Option<usize> {
        self.seen.iter().find(|s| y >= s.1 && y < s.2 && page.contains(page.x, y)).map(|s| s.0)
    }

    /// The first verse of which a good part is on the page.
    pub fn first_in_sight(&self, page: Rect) -> usize {
        self.seen.iter().find(|s| s.2 > page.y + 40).map_or(self.top, |s| s.0)
    }

    pub fn in_sight(&self, verse: usize, page: Rect) -> bool {
        self.seen.iter().any(|s| s.0 == verse && s.2 > page.y + 40 && s.1 < page.y + page.h - 40)
    }

    pub fn in_sight_count(&self, page: Rect) -> usize {
        self.seen.iter().filter(|s| s.2 > page.y && s.1 < page.y + page.h).count().max(1)
    }
}

/// Footnotes are set apart from the translation by a small gap.
fn notes_height(notes: &[String]) -> i32 {
    if notes.is_empty() { 0 } else { NOTE_GAP + notes.len() as i32 * TEXT_H }
}

/// A rectangle, clipped to the page.
fn fill(c: &mut Canvas, page: Rect, r: Rect, color: u32) {
    let y0 = r.y.max(page.y);
    let y1 = (r.y + r.h).min(page.y + page.h);
    if y1 > y0 {
        c.fill(Rect::new(r.x, y0, r.w, y1 - y0), color);
    }
}

/// A line of interface text, left out where it would cross the edge of the page.
fn text(c: &mut Canvas, fonts: &mut Fonts, page: Rect, x: i32, y: i32, s: &str, color: u32) {
    if y >= page.y && y + TEXT_H <= page.y + page.h {
        fonts.text(c, x, y, s, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolling_stays_inside_the_surah() {
        let mut reader = Reader::new();
        let mut fonts = Fonts::load();
        let state = State::default();
        let page = Rect::new(0, 0, 500, 400);
        let mut c = Canvas::new(500, 400);
        let baqarah = data().surahs[1].start;
        reader.go(baqarah);
        reader.draw(&mut c, &mut fonts, page, &state, baqarah);
        reader.scroll(-1000, page, &state, &mut fonts);
        assert_eq!((reader.top, reader.offset), (baqarah, 0));
        reader.scroll(100_000, page, &state, &mut fonts);
        assert_eq!(data().place(reader.top).0, 1);
        reader.draw(&mut c, &mut fonts, page, &state, baqarah);
        // The last verse ends at the bottom edge.
        let last = reader.seen.last().unwrap();
        assert_eq!((last.0, last.2), (data().surahs[2].start - 1, 400));
    }
}
