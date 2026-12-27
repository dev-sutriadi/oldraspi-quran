mod arabic;
mod data;
mod store;
mod view;
mod x;

use data::{data, Language, SURAH_COUNT, VERSES};
use ruztpi_dialog::MessageBox;
use ruztpi_field::{clipboard, Edit, TextField};
use ruztpi_icons::*;
use ruztpi_ui::{draw, tr, Part, ScrollBar, BAR};
use draw::{Canvas, Fonts, Rect, DARK, FACE, HILITE, LIGHT, SHADOW};
use std::time::{Duration, Instant};
use store::{State, SIZES};
use view::Reader;
use x::{Res, Surface, X};
use x11rb::{
    connection::Connection,
    protocol::{xproto::*, Event},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Cmd {
    PreviousSurah, NextSurah, Find, Bookmark, Copy, Exit,
    Toolbar, StatusBar, Indonesian, English, NoTranslation, Bigger, Smaller, Night, FullScreen,
    About,
}

type Chrome = ruztpi_ui::Chrome<Cmd>;
type Hit = ruztpi_ui::Hit<Cmd>;
type Item = ruztpi_ui::Item<Cmd>;

const MENUS: [(&str, &str, &[Item]); 3] = [
    ("&Baca", "&Read", &[
        Some((Cmd::PreviousSurah, "Surah se&belumnya", "&Previous surah", "Ctrl+PgUp")),
        Some((Cmd::NextSurah, "Surah beri&kutnya", "&Next surah", "Ctrl+PgDn")),
        None,
        Some((Cmd::Find, "&Cari atau lompat...", "&Find or go to...", "Ctrl+F")),
        Some((Cmd::Bookmark, "&Tandai ayat", "&Bookmark verse", "B")),
        Some((Cmd::Copy, "&Salin ayat", "&Copy verse", "Ctrl+C")),
        None,
        Some((Cmd::Exit, "Ke&luar", "E&xit", "Q")),
    ]),
    ("&Tampilan", "&View", &[
        Some((Cmd::Toolbar, "Bilah &alat", "&Toolbar", "")),
        Some((Cmd::StatusBar, "Bilah &status", "&Status bar", "")),
        None,
        Some((Cmd::Indonesian, "Terjemahan &Indonesia", "&Indonesian translation", "")),
        Some((Cmd::English, "Terjemahan I&nggris", "&English translation", "")),
        Some((Cmd::NoTranslation, "Tan&pa terjemahan", "No t&ranslation", "")),
        None,
        Some((Cmd::Bigger, "Huruf Arab per&besar", "&Larger Arabic", "+")),
        Some((Cmd::Smaller, "Huruf Arab per&kecil", "S&maller Arabic", "-")),
        Some((Cmd::Night, "&Mode malam", "Ni&ght mode", "M")),
        Some((Cmd::FullScreen, "La&yar penuh", "&Full screen", "F11")),
    ]),
    ("Ban&tuan", "&Help", &[Some((Cmd::About, "&Tentang", "&About", ""))]),
];

const BOOKMARK: [&str; 16] = [
    "                ",
    "    ########    ",
    "    #wwwwww#    ",
    "    #wggggg#    ",
    "    #wggggg#    ",
    "    #wggggg#    ",
    "    #wggggg#    ",
    "    #wggggg#    ",
    "    #wggggg#    ",
    "    #wggggg#    ",
    "    #wg##gg#    ",
    "    #g#  #g#    ",
    "    ##    ##    ",
    "                ",
    "                ",
    "                ",
];

fn icon(cmd: Cmd) -> &'static [&'static str] {
    match cmd {
        Cmd::PreviousSurah => &PREVIOUS,
        Cmd::NextSurah => &NEXT,
        Cmd::Bigger => &ZOOM_IN,
        Cmd::Smaller => &ZOOM_OUT,
        Cmd::Find => &FIND,
        Cmd::Bookmark => &BOOKMARK,
        _ => &[],
    }
}

fn hint(cmd: Cmd) -> &'static str {
    match cmd {
        Cmd::PreviousSurah => tr("Surah sebelumnya", "Previous surah"),
        Cmd::NextSurah => tr("Surah berikutnya", "Next surah"),
        Cmd::Bigger => tr("Perbesar huruf Arab", "Larger Arabic letters"),
        Cmd::Smaller => tr("Perkecil huruf Arab", "Smaller Arabic letters"),
        Cmd::Find => tr("Ketik nama surah, 2:255, atau kata dalam terjemahan", "Type a surah, 2:255 or a word"),
        Cmd::Bookmark => tr("Tandai atau hapus tanda pada ayat terpilih", "Mark or unmark the selected verse"),
        _ => "",
    }
}

static LAYOUT: ruztpi_ui::Layout<Cmd> = ruztpi_ui::Layout {
    menus: &MENUS,
    tools: &[
        Some(Cmd::PreviousSurah), Some(Cmd::NextSurah), None,
        Some(Cmd::Find), Some(Cmd::Bookmark), None,
        Some(Cmd::Smaller), Some(Cmd::Bigger),
    ],
    icon,
    color: ruztpi_icons::color,
    hint,
    fields: &[64, 90],
};

#[derive(Clone, Copy)]
struct Checks {
    toolbar: bool,
    status: bool,
    language: Language,
    night: bool,
    fullscreen: bool,
    size: u32,
    surah: usize,
}

impl ruztpi_ui::State<Cmd> for Checks {
    fn enabled(&self, cmd: Cmd) -> bool {
        match cmd {
            Cmd::PreviousSurah => self.surah > 0,
            Cmd::NextSurah => self.surah + 1 < SURAH_COUNT,
            Cmd::Smaller => self.size > SIZES[0],
            Cmd::Bigger => self.size < SIZES[SIZES.len() - 1],
            _ => true,
        }
    }
    fn checked(&self, cmd: Cmd) -> bool {
        match cmd {
            Cmd::Toolbar => self.toolbar,
            Cmd::StatusBar => self.status,
            Cmd::Indonesian => self.language == Language::Indonesian,
            Cmd::English => self.language == Language::English,
            Cmd::NoTranslation => self.language == Language::None,
            Cmd::Night => self.night,
            Cmd::FullScreen => self.fullscreen,
            _ => false,
        }
    }
    fn toolbar(&self) -> bool {
        self.toolbar
    }
    fn status_bar(&self) -> bool {
        self.status
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tab { Surah, Juz, Marks }

#[derive(Clone, Copy)]
enum Grab {
    List(Part, i32),
    Page(Part, i32),
}

const SIDE: i32 = 184;
const ROW: i32 = 18;
const MIN_PANE: i32 = 200;
const SEARCH_LIMIT: usize = 200;
/// Pixels per arrow key or wheel notch.
const STEP: i32 = 40;

struct App {
    x: X,
    fonts: Fonts,
    main: Surface,
    chrome: Chrome,
    reader: Reader,
    state: State,
    selected: usize,
    tab: Tab,
    /// The search box and whether typing goes to it.
    field: TextField,
    typing: bool,
    /// Verses whose translation matched what was typed, shown in place of the tab.
    results: Option<Vec<usize>>,
    list_top: usize,
    grab: Option<Grab>,
    about: Option<(Surface, Box<MessageBox>)>,
    toolbar: bool,
    status: bool,
    fullscreen: bool,
    notice: Option<String>,
    title: String,
    saved: Instant,
    running: bool,
}

/// The icon of the window: width, height and ARGB pixels, at 16 and 32 pixels.
fn window_icon() -> Vec<u32> {
    let images: [(u32, &[u8]); 2] =
        [(16, include_bytes!("../assets/icon-16.argb")), (32, include_bytes!("../assets/icon-32.argb"))];
    let mut out = Vec::new();
    for (size, bytes) in images {
        out.extend([size, size]);
        out.extend(bytes.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])));
    }
    out
}

impl App {
    fn new(argument: Option<&str>) -> Res<Self> {
        let x = X::open()?;
        let mut fonts = Fonts::load();
        let size = ((x.screen.0 - 20).clamp(x::MIN_W, 760), (x.screen.1 - 60).clamp(x::MIN_H, 1000));
        let main = x.window(size.0, size.1, "Ruztpi Al-Qur'an", &window_icon(), None)?;
        let chrome = Chrome::new(&LAYOUT, &mut fonts);
        let state = State::load();
        let start = argument.and_then(|a| data().parse_reference(a)).unwrap_or(state.last);
        let mut app = App {
            x, fonts, main, chrome,
            reader: Reader::new(),
            state,
            selected: start,
            tab: Tab::Surah,
            field: TextField::default(),
            typing: false,
            results: None,
            list_top: 0,
            grab: None,
            about: None,
            toolbar: true,
            status: true,
            fullscreen: false,
            notice: None,
            title: String::new(),
            saved: Instant::now(),
            running: true,
        };
        app.go(start);
        Ok(app)
    }

    fn checks(&self) -> Checks {
        Checks {
            toolbar: self.toolbar,
            status: self.status,
            language: self.state.language,
            night: self.state.night,
            fullscreen: self.fullscreen,
            size: self.state.size,
            surah: self.surah(),
        }
    }

    /// The surah on the page.
    fn surah(&self) -> usize {
        data().place(self.reader.top).0
    }

    fn workspace(&self) -> Rect {
        Chrome::workspace(self.main.canvas.w, self.main.canvas.h, &self.checks())
    }

    fn side(&self) -> i32 {
        SIDE.min(self.main.canvas.w - MIN_PANE)
    }

    fn field_rect(&self) -> Rect {
        let w = self.workspace();
        Rect::new(w.x + 4, w.y + 4, self.side() - 8, 22)
    }

    fn tabs_rect(&self) -> Rect {
        let f = self.field_rect();
        Rect::new(f.x, f.y + f.h + 4, f.w, 20)
    }

    fn list_rect(&self) -> Rect {
        let (w, t) = (self.workspace(), self.tabs_rect());
        let y = t.y + t.h + 2;
        Rect::new(t.x, y, t.w, (w.y + w.h - y - 4).max(ROW))
    }

    fn pane(&self) -> Rect {
        let w = self.workspace();
        Rect::new(self.side(), w.y, w.w - self.side(), w.h)
    }

    fn page(&self) -> Rect {
        let p = self.pane();
        Rect::new(p.x + 2, p.y + 2, p.w - BAR - 4, p.h - 4)
    }

    fn rows(&self) -> usize {
        ((self.list_rect().h - 4) / ROW).max(1) as usize
    }

    fn list_len(&self) -> usize {
        match (&self.results, self.tab) {
            (Some(found), _) => found.len(),
            (None, Tab::Surah) => data().find_surahs(self.field.text()).len(),
            (None, Tab::Juz) => 30,
            (None, Tab::Marks) => self.state.bookmarks.len(),
        }
    }

    /// Text on the left, text on the right and the verse a row of the list leads to.
    fn row(&self, i: usize, surahs: &[usize]) -> Option<(String, String, usize)> {
        let d = data();
        match (&self.results, self.tab) {
            (Some(found), _) => found.get(i).map(|&v| (d.reference(v), String::new(), v)),
            (None, Tab::Surah) => surahs.get(i).map(|&s| {
                let surah = &d.surahs[s];
                (format!("{}. {}", s + 1, surah.name), surah.arabic.to_string(), surah.start)
            }),
            (None, Tab::Juz) => (i < 30).then(|| {
                let v = d.juz_start(i + 1);
                (format!("Juz {}", i + 1), {
                    let (s, n) = d.place(v);
                    format!("{}:{n}", s + 1)
                }, v)
            }),
            (None, Tab::Marks) => self.state.bookmarks.get(i).map(|&v| (d.reference(v), String::new(), v)),
        }
    }

    fn surah_filter(&self) -> Vec<usize> {
        if self.results.is_none() && self.tab == Tab::Surah { data().find_surahs(self.field.text()) } else { Vec::new() }
    }

    /// Shows a verse at the top of the page and selects it.
    fn go(&mut self, verse: usize) {
        let verse = verse.min(VERSES - 1);
        self.selected = verse;
        self.reader.go(verse);
        // Keep the surah in sight in the list.
        if self.results.is_none() && self.tab == Tab::Surah && self.field.text().is_empty() {
            let s = data().place(verse).0;
            let rows = self.rows();
            if s < self.list_top || s >= self.list_top + rows {
                self.list_top = s.saturating_sub(rows / 3).min(SURAH_COUNT.saturating_sub(rows));
            }
        }
    }

    fn scroll_list(&mut self, by: isize) {
        let max = self.list_len().saturating_sub(self.rows());
        self.list_top = self.list_top.saturating_add_signed(by).min(max);
    }

    fn scroll_page(&mut self, by: i32) {
        let page = self.page();
        self.reader.scroll(by, page, &self.state, &mut self.fonts);
        // The selection follows the page, so that B marks a verse in sight.
        let first = self.reader.first_in_sight(page);
        if self.selected < first || !self.reader.in_sight(self.selected, page) {
            self.selected = first;
        }
    }

    fn submit(&mut self) {
        let text = self.field.text().trim().to_string();
        self.notice = None;
        if let Some(verse) = data().parse_reference(&text) {
            self.results = None;
            self.go(verse);
            return;
        }
        let surahs = data().find_surahs(&text);
        if !text.is_empty() && !surahs.is_empty() {
            self.tab = Tab::Surah;
            self.results = None;
            self.list_top = 0;
            self.go(data().surahs[surahs[0]].start);
            return;
        }
        let found = data().search(&text, self.state.language, SEARCH_LIMIT + 1);
        if found.is_empty() {
            self.notice = Some(tr("Tidak ditemukan", "Nothing found").to_string());
            return;
        }
        self.notice = Some(if found.len() > SEARCH_LIMIT {
            format!("{} {SEARCH_LIMIT} {}", tr("Lebih dari", "More than"), tr("ayat", "verses"))
        } else {
            format!("{} {}", found.len(), tr("ayat ditemukan", "verses found"))
        });
        self.list_top = 0;
        self.go(found[0]);
        self.results = Some(found.into_iter().take(SEARCH_LIMIT).collect());
    }

    fn typed_in_field(&mut self) {
        self.results = None;
        self.notice = None;
        self.list_top = 0;
        if !self.field.text().is_empty() {
            self.tab = Tab::Surah;
        }
    }

    fn set_size(&mut self, step: isize) {
        let at = SIZES.iter().position(|&s| s == self.state.size).unwrap_or(2);
        self.state.size = SIZES[at.saturating_add_signed(step).min(SIZES.len() - 1)];
    }

    fn run(&mut self, cmd: Cmd) -> Res<()> {
        use ruztpi_ui::State as _;
        if !self.checks().enabled(cmd) {
            return Ok(());
        }
        match cmd {
            Cmd::PreviousSurah => self.go(data().surahs[self.surah() - 1].start),
            Cmd::NextSurah => self.go(data().surahs[self.surah() + 1].start),
            Cmd::Find => {
                self.typing = true;
                self.field.select_all();
            }
            Cmd::Bookmark => {
                self.state.toggle_bookmark(self.selected);
                let marked = self.state.bookmarks.binary_search(&self.selected).is_ok();
                let what = if marked { tr("Ditandai", "Bookmarked") } else { tr("Tanda dihapus", "Unmarked") };
                self.notice = Some(format!("{what}: {}", data().reference(self.selected)));
                self.save();
            }
            Cmd::Copy => {
                let d = data();
                let mut text = d.arabic(self.selected).to_string();
                if let Some(t) = d.translation(self.selected, self.state.language) {
                    text = format!("{text}\n{}", t.text);
                }
                clipboard::copy(&format!("{text}\n(QS. {})", d.reference(self.selected)));
                self.notice = Some(format!("{}: {}", tr("Disalin", "Copied"), d.reference(self.selected)));
            }
            Cmd::Exit => self.running = false,
            Cmd::Toolbar => self.toolbar = !self.toolbar,
            Cmd::StatusBar => self.status = !self.status,
            Cmd::Indonesian => self.state.language = Language::Indonesian,
            Cmd::English => self.state.language = Language::English,
            Cmd::NoTranslation => self.state.language = Language::None,
            Cmd::Bigger => self.set_size(1),
            Cmd::Smaller => self.set_size(-1),
            Cmd::Night => self.state.night = !self.state.night,
            Cmd::FullScreen => {
                self.fullscreen = !self.fullscreen;
                self.x.set_fullscreen(self.main.win, self.fullscreen)?;
            }
            Cmd::About => {
                let version = format!("Ruztpi Al-Qur'an {}", env!("CARGO_PKG_VERSION"));
                let box_ = MessageBox::about(
                    tr("Tentang", "About"),
                    &[
                        &version,
                        tr("Teks: Tanzil Project (tanzil.net) 1.1, CC BY 3.0", "Text: Tanzil Project (tanzil.net) 1.1, CC BY 3.0"),
                        tr("Indonesia: Kementerian Agama RI, QuranEnc.com v1.0.1", "Indonesian: Ministry of Religious Affairs, QuranEnc.com v1.0.1"),
                        tr("Inggris: Saheeh International, QuranEnc.com v1.1.2", "English: Saheeh International, QuranEnc.com v1.1.2"),
                        tr("Huruf: Amiri Quran (SIL OFL)", "Font: Amiri Quran (SIL OFL)"),
                    ],
                    &window_icon(),
                );
                let (w, h) = box_.size();
                let surface = self.x.window(w, h, box_.title(), &window_icon(), Some(self.main.win))?;
                self.about = Some((surface, Box::new(box_)));
            }
        }
        Ok(())
    }

    fn key(&mut self, e: &KeyPressEvent) -> Res<()> {
        let symbol = self.x.symbol(e);
        let has = |m: ModMask| u16::from(e.state) & u16::from(m) != 0;
        let (ctrl, alt, shift) = (has(ModMask::CONTROL), has(ModMask::M1), has(ModMask::SHIFT));
        match self.chrome.key(&self.checks(), symbol, alt) {
            Hit::Run(cmd) => return self.run(cmd),
            Hit::Used => return Ok(()),
            Hit::Outside => {}
        }
        if self.typing {
            match symbol {
                0xff0d => self.submit(),
                0xff1b => {
                    self.field.clear();
                    self.typed_in_field();
                    self.typing = false;
                }
                0xff52 | 0xff54 | 0xff55 | 0xff56 | 0xff09 => self.typing = false,
                _ => {
                    let typed = if ctrl { symbol } else { self.x.typed_symbol(e) };
                    if self.field.key(typed, ctrl, shift) == Edit::Changed {
                        self.typed_in_field();
                    }
                }
            }
            if self.typing || symbol == 0xff1b || symbol == 0xff09 {
                return Ok(());
            }
        }
        let height = self.page().h;
        match symbol {
            0xff52 => self.scroll_page(-STEP),
            0xff54 => self.scroll_page(STEP),
            0xff55 if ctrl => return self.run(Cmd::PreviousSurah),
            0xff56 if ctrl => return self.run(Cmd::NextSurah),
            0xff55 => self.scroll_page(STEP - height),
            0xff56 | 0x20 => self.scroll_page(height - STEP),
            0xff50 => self.go(data().surahs[self.surah()].start),
            0xff57 => {
                let s = &data().surahs[self.surah()];
                let last = s.start + s.len - 1;
                self.go(last);
                self.scroll_page(0);
            }
            0xffc8 => return self.run(Cmd::FullScreen),
            0xff1b if self.fullscreen => return self.run(Cmd::FullScreen),
            0xff1b => self.results = None,
            0x66 if ctrl => return self.run(Cmd::Find),
            0x2f => return self.run(Cmd::Find),
            0x63 if ctrl => return self.run(Cmd::Copy),
            0x62 => return self.run(Cmd::Bookmark),
            0x6d => return self.run(Cmd::Night),
            0x71 => return self.run(Cmd::Exit),
            0x2b | 0x3d => return self.run(Cmd::Bigger),
            0x2d => return self.run(Cmd::Smaller),
            _ => {}
        }
        Ok(())
    }

    fn list_bar(&self) -> ScrollBar {
        let r = self.list_rect();
        let rows = self.rows() as i32;
        ScrollBar {
            rect: Rect::new(r.x + r.w - BAR - 2, r.y + 2, BAR, r.h - 4),
            vertical: true,
            total: (self.list_len() as i32).max(rows) * ROW,
            page: rows * ROW,
            pos: self.list_top as i32 * ROW,
        }
    }

    /// The bar of the page counts in verses of the surah, so that no verse out of sight
    /// has to be laid out.
    fn page_bar(&self) -> ScrollBar {
        let p = self.pane();
        let s = &data().surahs[self.surah()];
        let page = self.reader.in_sight_count(self.page()) as i32 * 100;
        ScrollBar {
            rect: Rect::new(p.x + p.w - BAR, p.y, BAR, p.h),
            vertical: true,
            total: s.len as i32 * 100,
            page: page.min(s.len as i32 * 100),
            pos: (self.reader.top - s.start) as i32 * 100,
        }
    }

    fn bar_to_verse(&mut self, pos: i32) {
        let s = &data().surahs[self.surah()];
        let n = ((pos + 50) / 100).clamp(0, s.len as i32 - 1) as usize;
        self.go(s.start + n);
    }

    fn press(&mut self, e: &ButtonPressEvent) -> Res<()> {
        let (px, py) = (i32::from(e.event_x), i32::from(e.event_y));
        if e.detail == 4 || e.detail == 5 {
            self.chrome.close();
            let down = if e.detail == 5 { 1 } else { -1 };
            if px < self.side() {
                self.scroll_list(3 * down);
            } else {
                self.scroll_page(STEP * down as i32);
            }
            return Ok(());
        }
        if e.detail != 1 {
            return Ok(());
        }
        let checks = self.checks();
        let w = self.main.canvas.w;
        match self.chrome.press(&mut self.fonts, &checks, w, px, py) {
            Hit::Run(cmd) => return self.run(cmd),
            Hit::Used => return Ok(()),
            Hit::Outside => {}
        }
        self.typing = self.field_rect().contains(px, py);
        let (tabs, list) = (self.tabs_rect(), self.list_rect());
        let bar = self.list_bar();
        if let Some(part) = bar.hit(px, py) {
            self.grab = Some(Grab::List(part, bar.grab(px, py)));
            if part != Part::Thumb {
                self.list_top = (bar.stepped(part, ROW) / ROW) as usize;
            }
        } else if tabs.contains(px, py) {
            let third = ((px - tabs.x) * 3 / tabs.w).clamp(0, 2);
            self.tab = [Tab::Surah, Tab::Juz, Tab::Marks][third as usize];
            self.results = None;
            self.field.clear();
            self.list_top = 0;
        } else if list.contains(px, py) {
            let i = self.list_top + ((py - list.y - 2) / ROW).max(0) as usize;
            if let Some((_, _, verse)) = self.row(i, &self.surah_filter()) {
                self.go(verse);
            }
        } else {
            let bar = self.page_bar();
            if let Some(part) = bar.hit(px, py) {
                self.grab = Some(Grab::Page(part, bar.grab(px, py)));
                let height = self.page().h;
                match part {
                    Part::Less => self.scroll_page(-STEP),
                    Part::More => self.scroll_page(STEP),
                    Part::PageLess => self.scroll_page(STEP - height),
                    Part::PageMore => self.scroll_page(height - STEP),
                    Part::Thumb => {}
                }
            } else if self.page().contains(px, py) {
                if let Some(verse) = self.reader.at(py, self.page()) {
                    self.selected = verse;
                }
            }
        }
        Ok(())
    }

    fn motion(&mut self, px: i32, py: i32) {
        match self.grab {
            Some(Grab::List(Part::Thumb, grab)) => {
                self.list_top = (self.list_bar().dragged(px, py, grab) / ROW) as usize;
            }
            Some(Grab::Page(Part::Thumb, grab)) => {
                let pos = self.page_bar().dragged(px, py, grab);
                self.bar_to_verse(pos);
            }
            _ => {
                let checks = self.checks();
                let w = self.main.canvas.w;
                self.chrome.motion(&mut self.fonts, &checks, w, px, py);
            }
        }
    }

    fn release(&mut self, px: i32, py: i32) -> Res<()> {
        if self.grab.take().is_some() {
            return Ok(());
        }
        let checks = self.checks();
        let w = self.main.canvas.w;
        if let Hit::Run(cmd) = self.chrome.release(&mut self.fonts, &checks, w, px, py) {
            self.run(cmd)?;
        }
        Ok(())
    }

    fn about_event(&mut self, event: &Event) {
        let Some((surface, box_)) = &mut self.about else { return };
        let answer = match event {
            Event::Expose(_) => {
                surface.expose();
                None
            }
            Event::ClientMessage(_) => Some(()),
            Event::KeyPress(e) => box_.key(self.x.symbol(e)).map(drop),
            Event::ButtonPress(e) if e.detail == 1 => {
                box_.press(e.event_x.into(), e.event_y.into());
                None
            }
            Event::ButtonRelease(e) if e.detail == 1 => box_.release(e.event_x.into(), e.event_y.into()).map(drop),
            _ => None,
        };
        if answer.is_some() {
            if let Some((surface, _)) = self.about.take() {
                let _ = self.x.conn.destroy_window(surface.win);
            }
        }
    }

    fn event(&mut self, event: Event) -> Res<()> {
        let window = match &event {
            Event::KeyPress(e) => e.event,
            Event::ButtonPress(e) | Event::ButtonRelease(e) => e.event,
            Event::MotionNotify(e) => e.event,
            Event::LeaveNotify(e) => e.event,
            Event::Expose(e) => e.window,
            Event::ConfigureNotify(e) => e.window,
            Event::ClientMessage(e) if e.data.as_data32()[0] == self.x.a.WM_DELETE_WINDOW => e.window,
            Event::MappingNotify(_) => return self.x.load_keys(),
            _ => return Ok(()),
        };
        if window != self.main.win {
            self.about_event(&event);
            return Ok(());
        }
        match event {
            Event::Expose(_) => self.main.expose(),
            Event::ConfigureNotify(e) => {
                let (w, h) = (i32::from(e.width), i32::from(e.height));
                if (w, h) != (self.main.canvas.w, self.main.canvas.h) {
                    self.main.canvas = Canvas::new(w, h);
                }
            }
            Event::ClientMessage(_) => self.running = false,
            Event::KeyPress(e) => self.key(&e)?,
            Event::ButtonPress(e) => self.press(&e)?,
            Event::MotionNotify(e) => self.motion(e.event_x.into(), e.event_y.into()),
            Event::ButtonRelease(e) if e.detail == 1 => self.release(e.event_x.into(), e.event_y.into())?,
            Event::LeaveNotify(_) => self.chrome.leave(),
            _ => {}
        }
        Ok(())
    }

    fn draw(&mut self) {
        let checks = self.checks();
        let (field, tabs, list, pane, page) =
            (self.field_rect(), self.tabs_rect(), self.list_rect(), self.pane(), self.page());
        let surahs = self.surah_filter();
        self.list_top = self.list_top.min(self.list_len().saturating_sub(self.rows()));
        let workspace = Chrome::workspace(self.main.canvas.w, self.main.canvas.h, &checks);
        self.main.canvas.fill(workspace, FACE);
        let c = &mut self.main.canvas;
        let f = &mut self.fonts;

        c.field(field, LIGHT);
        let inner = field.w - 10;
        if self.field.text().is_empty() && !self.typing {
            let t = f.fit(tr("Surah, 2:255, atau kata...", "Surah, 2:255 or a word..."), inner);
            f.text(c, field.x + 5, field.y + 4, &t, SHADOW);
        } else {
            let text = self.field.text();
            // Long text shows its end, where the typing is.
            let cut = text.char_indices().map(|c| c.0).find(|&i| f.width(&text[i..]) <= inner).unwrap_or(0);
            let shown = &text[cut..];
            f.text(c, field.x + 5, field.y + 4, shown, DARK);
            let (from, to) = self.field.selection();
            if self.typing && from != to {
                let x0 = f.width(&text[cut..from.max(cut)]);
                let x1 = f.width(&text[cut..to.max(cut)]);
                c.fill(Rect::new(field.x + 5 + x0, field.y + 3, x1 - x0, 16), HILITE);
                f.text(c, field.x + 5 + x0, field.y + 4, &text[from.max(cut)..to.max(cut)], LIGHT);
            }
            if self.typing {
                let at = f.width(&text[cut..self.field.cursor().max(cut)]);
                c.fill(Rect::new(field.x + 5 + at, field.y + 4, 1, 14), DARK);
            }
        }

        let third = tabs.w / 3;
        for (i, (tab, name)) in [(Tab::Surah, "Surah"), (Tab::Juz, "Juz"), (Tab::Marks, tr("Tanda", "Marks"))]
            .into_iter()
            .enumerate()
        {
            let r = Rect::new(tabs.x + third * i as i32, tabs.y, third, tabs.h);
            draw::button(c, f, r, name, self.tab == tab && self.results.is_none());
        }

        self.draw_list(list, &surahs);
        let held = |grab: Option<Grab>, list: bool| match grab {
            Some(Grab::List(part, _)) if list => Some(part),
            Some(Grab::Page(part, _)) if !list => Some(part),
            _ => None,
        };
        self.list_bar().draw(&mut self.main.canvas, held(self.grab, true));

        self.main.canvas.sunken(pane);
        self.reader.draw(&mut self.main.canvas, &mut self.fonts, page, &self.state, self.selected);
        self.page_bar().draw(&mut self.main.canvas, held(self.grab, false));

        let message = self.notice.clone().unwrap_or_else(|| data().reference(self.selected));
        let juz = format!("Juz {}", data().juz_of(self.selected));
        let verses = format!("{} {}", data().surahs[self.surah()].len, tr("ayat", "verses"));
        self.chrome.draw(&mut self.main.canvas, &mut self.fonts, &checks, &[&message, &juz, &verses]);

        if let Some((surface, box_)) = &mut self.about {
            let (w, h) = box_.size();
            surface.canvas.blit(Rect::new(0, 0, w, h), box_.render());
        }
    }

    fn draw_list(&mut self, list: Rect, surahs: &[usize]) {
        let rows: Vec<_> = (self.list_top..self.list_top + self.rows()).map_while(|i| self.row(i, surahs)).collect();
        let (empty, tab) = (self.list_len() == 0, self.tab);
        self.main.canvas.field(list, LIGHT);
        let (c, f) = (&mut self.main.canvas, &mut self.fonts);
        let width = list.w - BAR - 6;
        for (n, (left, right, verse)) in rows.into_iter().enumerate() {
            let i = self.list_top + n;
            let r = Rect::new(list.x + 2, list.y + 2 + n as i32 * ROW, width, ROW);
            let on = match (&self.results, self.tab) {
                (None, Tab::Surah) => data().place(verse).0 == data().place(self.reader.top).0,
                (None, Tab::Juz) => data().juz_of(self.selected) == i + 1,
                _ => verse == self.selected,
            };
            if on {
                c.fill(r, HILITE);
            }
            let ink = if on { LIGHT } else { DARK };
            let rw = f.width(&right);
            let left = f.fit(&left, r.w - rw - 12);
            f.text(c, r.x + 3, r.y + 2, &left, ink);
            f.text(c, r.x + r.w - rw - 3, r.y + 2, &right, ink);
        }
        if empty {
            let t = match tab {
                Tab::Marks => tr("Tekan B untuk menandai", "Press B to mark"),
                _ => tr("Tekan Enter untuk mencari", "Press Enter to search"),
            };
            let t = f.fit(t, width - 6);
            f.text(c, list.x + 5, list.y + 6, &t, SHADOW);
        }
    }

    fn save(&mut self) {
        self.state.last = self.reader.top;
        self.state.save();
        self.saved = Instant::now();
    }

    fn main_loop(&mut self) -> Res<()> {
        while self.running {
            let title = format!("{} - Ruztpi Al-Qur'an", data().surahs[self.surah()].name);
            if title != self.title {
                self.x.set_title(self.main.win, &title)?;
                self.title = title;
            }
            self.draw();
            self.x.present(&mut self.main)?;
            if let Some((surface, _)) = &mut self.about {
                self.x.present(surface)?;
            }
            self.x.conn.flush()?;
            // Sleeps in the kernel until something happens: no CPU use while idle.
            let mut event = Some(self.x.conn.wait_for_event()?);
            while let Some(e) = event {
                self.event(e)?;
                event = self.x.conn.poll_for_event()?;
            }
            // The place read is kept even if the program is not closed properly.
            if self.saved.elapsed() > Duration::from_secs(20) && self.state.last != self.reader.top {
                self.save();
            }
        }
        self.save();
        Ok(())
    }
}

fn main() {
    let argument = std::env::args().nth(1);
    if argument.as_deref() == Some("--version") {
        println!("rquran {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if let Err(error) = App::new(argument.as_deref()).and_then(|mut app| app.main_loop()) {
        eprintln!("rquran: {error}");
        std::process::exit(1);
    }
}
