//! What is remembered between runs, as lines of text in `~/.config/rquran/state`.

use crate::data::{Language, VERSES};
use std::{env, fs, path::PathBuf};

#[derive(PartialEq, Debug)]
pub struct State {
    /// The verse at the top of the page when the program was closed.
    pub last: usize,
    pub bookmarks: Vec<usize>,
    pub language: Language,
    /// Size of the Arabic letters in pixels per em.
    pub size: u32,
    pub night: bool,
    /// The number of the chosen reciter.
    pub reciter: usize,
}

pub const SIZES: [u32; 6] = [20, 24, 28, 34, 40, 48];

impl Default for State {
    fn default() -> Self {
        let english = env::var("LANG").is_ok_and(|l| l.starts_with("en"));
        let language = if english { Language::English } else { Language::Indonesian };
        State { last: 0, bookmarks: Vec::new(), language, size: 28, night: false, reciter: 7 }
    }
}

impl State {
    pub fn parse(text: &str) -> Self {
        let mut s = State::default();
        let verse = |v: &str| v.parse().ok().filter(|&v: &usize| v < VERSES);
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            match key {
                "last" => s.last = verse(value).unwrap_or(0),
                "bookmarks" => s.bookmarks = value.split(',').filter_map(verse).collect(),
                "language" => {
                    s.language = match value {
                        "en" => Language::English,
                        "none" => Language::None,
                        _ => Language::Indonesian,
                    }
                }
                "size" => s.size = value.parse().ok().filter(|v| SIZES.contains(v)).unwrap_or(s.size),
                "night" => s.night = value == "1",
                "reciter" => s.reciter = value.parse().unwrap_or(s.reciter),
                _ => {}
            }
        }
        s.bookmarks.sort_unstable();
        s.bookmarks.dedup();
        s
    }

    pub fn text(&self) -> String {
        let bookmarks: Vec<String> = self.bookmarks.iter().map(usize::to_string).collect();
        let language = match self.language {
            Language::Indonesian => "id",
            Language::English => "en",
            Language::None => "none",
        };
        format!(
            "last={}\nbookmarks={}\nlanguage={language}\nsize={}\nnight={}\nreciter={}\n",
            self.last,
            bookmarks.join(","),
            self.size,
            u8::from(self.night),
            self.reciter
        )
    }

    pub fn toggle_bookmark(&mut self, verse: usize) {
        match self.bookmarks.binary_search(&verse) {
            Ok(i) => drop(self.bookmarks.remove(i)),
            Err(i) => self.bookmarks.insert(i, verse),
        }
    }

    fn path() -> Option<PathBuf> {
        let base = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("rquran/state"))
    }

    pub fn load() -> Self {
        let text = Self::path().and_then(|p| fs::read_to_string(p).ok());
        text.map_or_else(State::default, |t| State::parse(&t))
    }

    /// Written to a new file first, so that a power cut does not lose the bookmarks.
    pub fn save(&self) {
        let Some(path) = Self::path() else { return };
        let new = path.with_extension("new");
        let written = path
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&new, self.text()))
            .and_then(|()| fs::rename(&new, &path));
        if let Err(e) = written {
            eprintln!("rquran: cannot save {}: {e}", path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_survives_a_round_trip_and_bad_lines() {
        let mut s = State { last: 261, size: 34, night: true, language: Language::None, ..State::default() };
        s.toggle_bookmark(5);
        s.toggle_bookmark(2);
        s.toggle_bookmark(9);
        s.toggle_bookmark(5);
        assert_eq!(s.bookmarks, [2, 9]);
        assert_eq!(State::parse(&s.text()), s);
        let bad = State::parse("last=999999\nsize=3\nbookmarks=1,x,1\njunk");
        assert_eq!((bad.last, bad.size, bad.bookmarks), (0, 28, vec![1]));
    }
}
