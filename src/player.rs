//! Recitation: one verse after another to the end of the surah, each downloaded when first
//! wanted and played by `mpg123`.

use crate::online::Online;
use std::{
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, Sender},
        Arc,
    },
    thread,
    time::Duration,
};

#[derive(Debug, PartialEq)]
pub enum Report {
    /// This verse of the surah is being downloaded.
    Loading(usize),
    Playing(usize),
    Finished,
    Failed(String),
}

pub struct Player {
    stop: Arc<AtomicBool>,
    reports: Receiver<Report>,
}

fn run(online: Online, reciter: usize, surah: usize, ayahs: std::ops::RangeInclusive<usize>, stop: &AtomicBool, out: &Sender<Report>) -> Result<(), String> {
    for ayah in ayahs {
        let _ = out.send(Report::Loading(ayah));
        let file = online.audio(reciter, surah, ayah)?;
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let mut child = Command::new("mpg123")
            .arg("-q")
            .arg(&file)
            .spawn()
            .map_err(|e| format!("mpg123: {e} (apk add mpg123)"))?;
        let _ = out.send(Report::Playing(ayah));
        loop {
            if stop.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Ok(());
            }
            match child.try_wait().map_err(|e| e.to_string())? {
                Some(status) if status.success() => break,
                Some(_) => return Err("Audio tidak bisa diputar.".to_string()),
                None => thread::sleep(Duration::from_millis(50)),
            }
        }
    }
    Ok(())
}

impl Player {
    pub fn start(online: Online, reciter: usize, surah: usize, ayahs: std::ops::RangeInclusive<usize>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (out, reports) = channel();
        let flag = stop.clone();
        thread::spawn(move || {
            let result = run(online, reciter, surah, ayahs, &flag, &out);
            let _ = out.send(result.map_or_else(Report::Failed, |()| Report::Finished));
        });
        Player { stop, reports }
    }

    pub fn report(&self) -> Option<Report> {
        self.reports.try_recv().ok()
    }

    /// Ends the recitation, and waits until the sound has stopped.
    pub fn stop(self) {
        self.stop.store(true, Ordering::Relaxed);
        while !matches!(
            self.reports.recv_timeout(Duration::from_secs(1)),
            Err(_) | Ok(Report::Finished | Report::Failed(_))
        ) {}
    }
}
