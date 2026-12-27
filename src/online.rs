//! What the mushaf and the recitations need from the network, fetched when the user asks
//! and kept in the user's own folders.
//!
//! Nothing of this is part of the program or its package: the terms of Quran Foundation do
//! not allow their content in public packages. Page fonts and downloaded recitations may be
//! kept; the arrangement of the pages is asked again after a week.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime},
};

/// The server in between, which holds the key to the Quran Foundation API.
const SERVER: &str = "https://rquran-proxy.black-surf-94e6.workers.dev";
const FONTS: &str = "https://verses.quran.foundation/fonts/quran/hafs/v1/ttf";
const WEEK: Duration = Duration::from_secs(7 * 24 * 3600);

/// A word of a page: its glyphs in the page's font, and the verse it belongs to.
#[derive(Debug, PartialEq)]
pub struct Word {
    pub glyphs: String,
    pub surah: usize,
    pub ayah: usize,
}

#[derive(Debug, PartialEq)]
pub struct PageLayout {
    /// Line numbers from 1, with their words in reading order.
    pub lines: Vec<(usize, Vec<Word>)>,
}

#[derive(Debug, PartialEq)]
pub struct Reciter {
    pub id: usize,
    pub name: String,
}

#[derive(Clone)]
pub struct Online {
    server: String,
    cache: PathBuf,
    downloads: PathBuf,
}

fn folder(variable: &str, fallback: &str) -> PathBuf {
    env::var_os(variable)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(fallback))
}

impl Online {
    /// The address of the server comes from `RQURAN_SERVER`, from the file
    /// `~/.config/rquran/server`, or is built in.
    pub fn new() -> Self {
        let file = folder("XDG_CONFIG_HOME", ".config").join("rquran/server");
        let server = env::var("RQURAN_SERVER")
            .ok()
            .or_else(|| fs::read_to_string(file).ok())
            .unwrap_or_else(|| SERVER.to_string());
        Online {
            server: server.trim().trim_end_matches('/').to_string(),
            cache: folder("XDG_CACHE_HOME", ".cache").join("rquran"),
            downloads: folder("XDG_DATA_HOME", ".local/share").join("rquran/audio"),
        }
    }

    /// Keeps a copy of `url` at `path`, unless the one there is younger than `age`.
    fn keep(&self, url: &str, path: &Path, age: Option<Duration>) -> Result<(), String> {
        let fresh = fs::metadata(path).and_then(|m| m.modified()).is_ok_and(|at| match age {
            Some(age) => SystemTime::now().duration_since(at).is_ok_and(|d| d < age),
            None => true,
        });
        if fresh {
            return Ok(());
        }
        let part = path.with_extension("part");
        fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
        let status = Command::new("curl")
            .args(["-fsSL", "--proto", "=https", "--connect-timeout", "20", "--max-time", "300", "--retry", "2", "-o"])
            .arg(&part)
            .arg("--")
            .arg(url)
            .status()
            .map_err(|e| format!("curl: {e}"))?;
        if !status.success() {
            let _ = fs::remove_file(&part);
            return Err("Tidak bisa mengunduh. Periksa sambungan internet.".to_string());
        }
        fs::rename(&part, path).map_err(|e| e.to_string())
    }

    fn ask(&self, path: &str, name: &str) -> Result<serde_json::Value, String> {
        let file = self.cache.join(name);
        if self.server.is_empty() {
            return Err("Alamat server belum diatur (~/.config/rquran/server).".to_string());
        }
        self.keep(&format!("{}/v1/{path}", self.server), &file, Some(WEEK))?;
        let text = fs::read_to_string(&file).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|_| {
            let _ = fs::remove_file(&file);
            "Jawaban server tidak dikenali.".to_string()
        })
    }

    /// The font of a page and the arrangement of its words.
    pub fn page(&self, page: usize) -> Result<(PageLayout, Vec<u8>), String> {
        let font = self.cache.join(format!("fonts/p{page}.ttf"));
        self.keep(&format!("{FONTS}/p{page}.ttf"), &font, None)?;
        let layout = page_layout(&self.ask(&format!("page/{page}"), &format!("pages/{page}.json"))?);
        let layout = layout.ok_or("Susunan halaman tidak dikenali.")?;
        Ok((layout, fs::read(font).map_err(|e| e.to_string())?))
    }

    pub fn reciters(&self) -> Result<Vec<Reciter>, String> {
        let value = self.ask("recitations", "recitations.json")?;
        let list = value["recitations"].as_array().ok_or("Daftar qari tidak dikenali.")?;
        Ok(list
            .iter()
            .filter_map(|r| {
                let style = r["style"].as_str().map(|s| format!(" ({s})")).unwrap_or_default();
                Some(Reciter { id: r["id"].as_u64()? as usize, name: format!("{}{style}", r["name"].as_str()?) })
            })
            .collect())
    }

    fn recording(&self, reciter: usize, surah: usize, ayah: usize) -> PathBuf {
        self.downloads.join(format!("{reciter}/{surah:03}{ayah:03}.mp3"))
    }

    /// The file of one verse, downloaded if it is not there yet.
    pub fn audio(&self, reciter: usize, surah: usize, ayah: usize) -> Result<PathBuf, String> {
        let file = self.recording(reciter, surah, ayah);
        if file.exists() {
            return Ok(file);
        }
        let list = self.ask(&format!("audio/{reciter}/{surah}"), &format!("audio/{reciter}-{surah}.json"))?;
        let url = audio_url(&list, &format!("{surah}:{ayah}")).ok_or("Audio ayat ini tidak tersedia.")?;
        self.keep(url, &file, None)?;
        Ok(file)
    }

    pub fn delete_downloads(&self) -> std::io::Result<()> {
        match fs::remove_dir_all(&self.downloads) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

fn audio_url<'a>(list: &'a serde_json::Value, verse: &str) -> Option<&'a str> {
    list["files"].as_array()?.iter().find(|f| f["verse"] == verse)?["url"].as_str()
}

fn page_layout(value: &serde_json::Value) -> Option<PageLayout> {
    let lines = value["lines"].as_array()?.iter().map(|line| {
        let words = line["words"].as_array()?.iter().map(|w| {
            let number = |i: usize| w[i].as_u64().map(|n| n as usize);
            Some(Word { glyphs: w[0].as_str()?.to_string(), surah: number(1)?, ayah: number(2)? })
        });
        let number = line["line"].as_u64().filter(|n| (1..=15).contains(n))?;
        Some((number as usize, words.collect::<Option<Vec<_>>>()?))
    });
    let lines = lines.collect::<Option<Vec<_>>>()?;
    let sound = lines.iter().flat_map(|l| &l.1).all(|w| (1..=114).contains(&w.surah) && w.ayah > 0);
    (!lines.is_empty() && sound).then_some(PageLayout { lines })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_answers_of_the_server() {
        let page = serde_json::json!({"lines": [{"line": 3, "words": [["ab", 2, 1]]}]});
        let word = Word { glyphs: "ab".into(), surah: 2, ayah: 1 };
        assert_eq!(page_layout(&page), Some(PageLayout { lines: vec![(3, vec![word])] }));
        for bad in [r#"{"lines":[]}"#, r#"{"lines":[{"line":16,"words":[]}]}"#, r#"{"lines":[{"line":1,"words":[["a",0,1]]}]}"#, "{}"] {
            assert_eq!(page_layout(&serde_json::from_str(bad).unwrap()), None, "{bad}");
        }
        let list = serde_json::json!({"files": [{"verse": "2:1", "url": "https://x/1.mp3"}]});
        assert_eq!(audio_url(&list, "2:1"), Some("https://x/1.mp3"));
        assert_eq!(audio_url(&list, "2:2"), None);
    }
}
