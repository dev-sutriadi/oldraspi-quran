//! The text of the Qur'an and its translations, built into the program.
//!
//! Verses are numbered 0..6236 in reading order. The Arabic is never changed here: searching
//! and drawing work on copies.

use std::sync::OnceLock;

/// Tanzil Uthmani 1.1, the file as downloaded: `surah|verse|text` lines and a notice.
const ARABIC: &str = include_str!("../data/quran-uthmani.txt");
/// The files of QuranEnc.com as downloaded, with their version and notice.
const INDONESIAN: &str = include_str!("../data/indonesian_affairs.csv");
const ENGLISH: &str = include_str!("../data/english_saheeh.csv");
/// The first verse of each of the 604 pages of the Madinah mushaf (Tanzil metadata).
const PAGES: &str = include_str!("../data/pages.txt");
const SURAHS: &str = include_str!("../data/surah.txt");

pub const VERSES: usize = 6236;
pub const SURAH_COUNT: usize = 114;
pub const PAGE_COUNT: usize = 604;

/// Surah and verse at which each of the 30 juz begins (Madinah mushaf).
const JUZ: [(u16, u16); 30] = [
    (1, 1), (2, 142), (2, 253), (3, 93), (4, 24), (4, 148), (5, 82), (6, 111), (7, 88), (8, 41),
    (9, 93), (11, 6), (12, 53), (15, 1), (17, 1), (18, 75), (21, 1), (23, 1), (25, 21), (27, 56),
    (29, 46), (33, 31), (36, 28), (39, 32), (41, 47), (46, 1), (51, 31), (58, 1), (67, 1), (78, 1),
];

pub struct Surah {
    pub name: &'static str,
    pub arabic: &'static str,
    pub meaning_id: &'static str,
    pub meaning_en: &'static str,
    /// Number of its first verse, counted through the whole book.
    pub start: usize,
    pub len: usize,
}

pub struct Data {
    pub surahs: Vec<Surah>,
    arabic: Vec<&'static str>,
    indonesian: Vec<Translation>,
    english: Vec<Translation>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language { Indonesian, English, None }

/// A verse in another language, with its footnotes (empty when it has none).
pub struct Translation {
    pub text: String,
    pub notes: String,
}

/// The records of a CSV file: fields between commas, quoted when they hold commas, quotes
/// (doubled) or line ends.
fn csv(file: &str) -> Vec<Vec<String>> {
    let (mut records, mut record, mut field) = (Vec::new(), Vec::new(), String::new());
    let mut quoted = false;
    let mut chars = file.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' => quoted = !quoted,
            ',' if !quoted => record.push(std::mem::take(&mut field)),
            '\n' if !quoted => {
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
            '\r' if !quoted => {}
            c => field.push(c),
        }
    }
    records
}

/// The rows `id,sura,aya,translation,footnotes`, after the notice and the column names.
fn translations(file: &str) -> Vec<Translation> {
    csv(file)
        .into_iter()
        .filter(|r| r.len() >= 5 && r[0].parse::<usize>().is_ok())
        .map(|mut r| Translation { notes: r.swap_remove(4), text: r.swap_remove(3) })
        .collect()
}

pub fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut start = 0;
        let surahs = SURAHS
            .lines()
            .map(|line| {
                let mut f = line.split('\t');
                let mut next = || f.next().unwrap_or_default();
                let (name, arabic, meaning_id, meaning_en) = (next(), next(), next(), next());
                let len = next().parse().unwrap_or(0);
                let s = Surah { name, arabic, meaning_id, meaning_en, start, len };
                start += len;
                s
            })
            .collect();
        Data {
            surahs,
            arabic: ARABIC
                .lines()
                .filter(|l| l.starts_with(|c: char| c.is_ascii_digit()))
                .filter_map(|l| l.splitn(3, '|').nth(2))
                .collect(),
            indonesian: translations(INDONESIAN),
            english: translations(ENGLISH),
        }
    })
}

/// Letters and digits in small case, so that "al-fatihah", "Al Fatihah" and "alfatihah" match.
fn plain(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

impl Data {
    /// The verse as the mushaf numbers it. Tanzil puts the basmalah in front of the first
    /// verse of a surah; the page shows it on a line of its own, see [`Self::basmalah`].
    pub fn arabic(&self, verse: usize) -> &'static str {
        self.split(verse).1
    }

    /// The basmalah that opens the surah, when `verse` is its first verse. In Al-Fatihah it
    /// is the first verse itself, and At-Taubah has none.
    pub fn basmalah(&self, verse: usize) -> Option<&'static str> {
        Some(self.split(verse).0).filter(|b| !b.is_empty())
    }

    /// The stored line in two parts, neither of them changed.
    fn split(&self, verse: usize) -> (&'static str, &'static str) {
        let line = self.arabic[verse];
        let (surah, number) = self.place(verse);
        if number != 1 || surah == 0 || surah == 8 {
            return ("", line);
        }
        // Four words. Their spelling differs a little in two surahs, so they are counted.
        match line.match_indices(' ').nth(3) {
            Some((at, _)) => (&line[..at], &line[at + 1..]),
            None => ("", line),
        }
    }

    pub fn translation(&self, verse: usize, language: Language) -> Option<&Translation> {
        match language {
            Language::Indonesian => Some(&self.indonesian[verse]),
            Language::English => Some(&self.english[verse]),
            Language::None => None,
        }
    }

    /// Surah index (from 0) and verse number (from 1) of a verse.
    pub fn place(&self, verse: usize) -> (usize, usize) {
        let s = self.surahs.partition_point(|s| s.start <= verse) - 1;
        (s, verse - self.surahs[s].start + 1)
    }

    /// The verse with this surah and verse number, both from 1.
    pub fn verse(&self, surah: usize, number: usize) -> Option<usize> {
        let s = self.surahs.get(surah.checked_sub(1)?)?;
        (1..=s.len).contains(&number).then(|| s.start + number - 1)
    }

    pub fn reference(&self, verse: usize) -> String {
        let (s, n) = self.place(verse);
        format!("{} {}:{n}", self.surahs[s].name, s + 1)
    }

    /// The first verse of juz 1..=30.
    pub fn juz_start(&self, juz: usize) -> usize {
        let (s, n) = JUZ[juz - 1];
        self.verse(s.into(), n.into()).unwrap_or(0)
    }

    pub fn juz_of(&self, verse: usize) -> usize {
        (1..=30).rev().find(|&j| self.juz_start(j) <= verse).unwrap_or(1)
    }

    /// The first verse of page 1..=604.
    pub fn page_start(&self, page: usize) -> usize {
        let line = PAGES.lines().nth(page - 1).unwrap_or("1 1");
        let mut n = line.split(' ').filter_map(|n| n.parse().ok());
        let (s, a) = (n.next().unwrap_or(1), n.next().unwrap_or(1));
        self.verse(s, a).unwrap_or(0)
    }

    pub fn page_of(&self, verse: usize) -> usize {
        let (mut low, mut high) = (1, PAGE_COUNT);
        while low < high {
            let middle = (low + high).div_ceil(2);
            if self.page_start(middle) <= verse { low = middle } else { high = middle - 1 }
        }
        low
    }

    /// Surahs whose name, meaning or number matches.
    pub fn find_surahs(&self, query: &str) -> Vec<usize> {
        let q = plain(query);
        (0..self.surahs.len())
            .filter(|&i| {
                let s = &self.surahs[i];
                q.is_empty()
                    || (i + 1).to_string() == q
                    || [s.name, s.meaning_id, s.meaning_en].iter().any(|t| plain(t).contains(&q))
                    || s.arabic.contains(query.trim())
            })
            .collect()
    }

    /// "2:255", "2 255" or "al baqarah 255".
    pub fn parse_reference(&self, query: &str) -> Option<usize> {
        let query = query.trim();
        let at = query.rfind([':', ' '])?;
        let number = query[at + 1..].parse().ok()?;
        let head = query[..at].trim_end_matches([':', ' ']);
        let surah = match head.parse() {
            Ok(n) => n,
            Err(_) => {
                let h = plain(head);
                let exact = self.surahs.iter().position(|s| plain(s.name) == h);
                let found = self.find_surahs(head);
                exact.or((found.len() == 1).then(|| found[0]))? + 1
            }
        };
        self.verse(surah, number)
    }

    /// Verses whose translation contains the words, up to `limit`.
    pub fn search(&self, query: &str, language: Language, limit: usize) -> Vec<usize> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let language = if language == Language::None { Language::Indonesian } else { language };
        (0..VERSES)
            .filter(|&v| self.translation(v, language).is_some_and(|t| t.text.to_lowercase().contains(&q)))
            .take(limit)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verses per surah in the Kufan count of the Madinah mushaf.
    const COUNTS: [usize; 114] = [
        7, 286, 200, 176, 120, 165, 206, 75, 129, 109, 123, 111, 43, 52, 99, 128, 111, 110, 98, 135,
        112, 78, 118, 64, 77, 227, 93, 88, 69, 60, 34, 30, 73, 54, 45, 83, 182, 88, 75, 85, 54, 53,
        89, 59, 37, 35, 38, 29, 18, 45, 60, 49, 62, 55, 78, 96, 29, 22, 24, 13, 14, 11, 11, 18, 12,
        12, 30, 52, 52, 44, 28, 28, 20, 56, 40, 31, 50, 40, 46, 42, 29, 19, 36, 25, 22, 17, 19, 26,
        30, 20, 15, 21, 11, 8, 8, 19, 5, 8, 8, 11, 11, 8, 3, 9, 5, 4, 7, 3, 6, 3, 5, 4, 5, 6,
    ];

    #[test]
    fn every_surah_and_verse_is_there() {
        let d = data();
        assert_eq!(d.surahs.len(), SURAH_COUNT);
        assert!(d.surahs.iter().map(|s| s.len).eq(COUNTS));
        assert_eq!(d.arabic.len(), VERSES);
        assert!((0..VERSES).all(|v| !d.arabic(v).is_empty()));
        for text in [&d.indonesian, &d.english] {
            assert_eq!(text.len(), VERSES);
            assert!(text.iter().all(|t| !t.text.trim().is_empty()));
        }
    }

    #[test]
    fn verses_are_found_by_reference() {
        let d = data();
        let kursi = d.verse(2, 255).unwrap();
        assert_eq!(d.place(kursi), (1, 255));
        assert_eq!(d.parse_reference("2:255"), Some(kursi));
        assert_eq!(d.parse_reference("al baqarah 255"), Some(kursi));
        assert_eq!(d.parse_reference("yasin"), None);
        assert_eq!(d.parse_reference("2:287"), None);
        assert_eq!(d.parse_reference("115:1"), None);
        assert_eq!(d.find_surahs("fatihah"), [0]);
    }

    #[test]
    fn the_basmalah_is_set_apart_without_changing_the_text() {
        let d = data();
        let whole = |v: usize| format!("{} {}", d.basmalah(v).unwrap(), d.arabic(v));
        for s in 0..SURAH_COUNT {
            let v = d.surahs[s].start;
            assert_eq!(d.basmalah(v).is_some(), s != 0 && s != 8);
            if d.basmalah(v).is_some() {
                assert_eq!(whole(v), d.arabic[v]);
                assert!(d.basmalah(v).unwrap().ends_with("ِيمِ"));
            }
        }
        assert_eq!(d.arabic(d.verse(2, 1).unwrap()).chars().next(), Some('ا'));
    }

    #[test]
    fn pages_of_the_mushaf() {
        let d = data();
        assert_eq!(PAGES.lines().count(), PAGE_COUNT);
        assert_eq!((d.page_of(0), d.page_of(d.verse(2, 1).unwrap()), d.page_of(VERSES - 1)), (1, 2, 604));
        assert_eq!(d.page_of(d.verse(2, 255).unwrap()), 42);
    }

    #[test]
    fn reads_quoted_fields() {
        assert_eq!(csv("a,\"b \"\"c\"\",\nd\"\r\n"), [["a".to_string(), "b \"c\",\nd".into()]]);
    }

    #[test]
    fn juz_boundaries() {
        let d = data();
        assert_eq!(d.juz_of(0), 1);
        assert_eq!(d.juz_of(d.verse(2, 141).unwrap()), 1);
        assert_eq!(d.juz_of(d.verse(2, 142).unwrap()), 2);
        assert_eq!(d.juz_of(VERSES - 1), 30);
    }
}
