//! What the game is doing now, from the log it is writing (logs\play.log.err): how many of its pipelines are made
//! and how long the rest will take, then its frame rate.

use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How much of the log one look reads at most.
const MOST: u64 = 4 << 20;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Doing {
    /// Nothing said yet.
    Opening,
    /// `made` of `of` pipelines, and the seconds the rest will take once there is a pace to tell by. `new`: the driver
    /// compiles them now, for the first time; else they come from the cache, which takes seconds.
    Shaders { made: u64, of: u64, left: Option<f64>, new: bool },
    /// In the game; its real frames a second when it has said them.
    Playing(Option<f64>),
}

pub struct Live {
    path: PathBuf,
    read: u64,
    /// The last line's beginning, while its end is not written.
    rest: String,
    looked: Option<Instant>,
    /// Seconds of the log's clock and pipelines made then, over the last [`PACE`] seconds.
    pace: VecDeque<(f64, u64)>,
    pub doing: Doing,
}

/// The stretch the pace is told by.
const PACE: f64 = 90.0;

impl Live {
    /// Of a game being started: what its log says so far is the last session's.
    pub fn start(path: PathBuf) -> Live {
        let read = std::fs::metadata(&path).map_or(0, |m| m.len());
        Live { read, ..Live::new(path) }
    }

    fn new(path: PathBuf) -> Live {
        Live { path, read: 0, rest: String::new(), looked: None, pace: VecDeque::new(), doing: Doing::Opening }
    }

    /// Reads what was written since the last look, once a second at most.
    pub fn look(&mut self) {
        if self.looked.is_some_and(|t| t.elapsed() < Duration::from_millis(900)) {
            return;
        }
        self.looked = Some(Instant::now());
        let Ok(mut file) = std::fs::File::open(&self.path) else { return };
        let len = file.metadata().map_or(0, |m| m.len());
        if len < self.read {
            // The launch script put the last session's log away and began this one's.
            *self = Live { looked: self.looked, ..Live::new(std::mem::take(&mut self.path)) };
        }
        self.read = self.read.max(len.saturating_sub(MOST));
        let mut bytes = Vec::new();
        if file.seek(SeekFrom::Start(self.read)).is_err() || file.take(MOST).read_to_end(&mut bytes).is_err() {
            return;
        }
        self.read += bytes.len() as u64;
        self.feed(&String::from_utf8_lossy(&bytes));
    }

    fn feed(&mut self, text: &str) {
        let all = std::mem::take(&mut self.rest) + text;
        let (whole, rest) = all.rsplit_once('\n').unwrap_or(("", &all));
        self.rest = rest.to_owned();
        for line in whole.lines() {
            let line = crate::logs::clean(line);
            if line.contains("pipelines: being made") {
                let (Some(made), Some(of)) = (field(&line, "made="), field(&line, "of=")) else { continue };
                let left = crate::logs::stamp(&line).and_then(|now| self.left(now, made, of));
                let new = field(&line, "compiled=").is_some_and(|c| c * 2 >= made && c > 0);
                self.doing = Doing::Shaders { made, of, left, new };
            } else if line.contains("every queued one is made") {
                self.doing = Doing::Playing(None);
            } else if let Some((fps, draws)) = crate::logs::frame_line(&line) {
                // The menu's frames say nothing of the game's pace.
                if let Doing::Playing(_) = self.doing {
                    self.doing = Doing::Playing((draws > 500).then_some(fps));
                }
            }
        }
    }

    /// The seconds the pipelines not made will take, at the pace of the last [`PACE`] seconds.
    fn left(&mut self, now: f64, made: u64, of: u64) -> Option<f64> {
        if self.pace.back().is_some_and(|&(t, m)| now < t || made < m) {
            self.pace.clear();
        }
        self.pace.push_back((now, made));
        while self.pace.len() > 2 && self.pace.front().is_some_and(|&(t, _)| now - t > PACE) {
            self.pace.pop_front();
        }
        let &(t, m) = self.pace.front()?;
        (now - t >= 15.0 && made > m).then(|| (of - of.min(made)) as f64 * (now - t) / (made - m) as f64)
    }
}

/// The number after ` key` in a log line's fields.
fn field(line: &str, key: &str) -> Option<u64> {
    line.split_whitespace().find_map(|w| w.strip_prefix(key))?.parse().ok()
}

/// "uns 22 min", "menos de 1 min", "1 h 05": time to wait, for people.
pub fn wait(seconds: f64) -> String {
    let min = (seconds / 60.0).round() as u64;
    match min {
        0 => "menos de 1 min".to_owned(),
        1..=59 => format!("uns {min} min"),
        _ => format!("{} h {:02}", min / 60, min % 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(second: u32, made: u64, compiled: u64) -> String {
        format!("2026-12-23T21:{:02}:{:02}.5Z  INFO larp_gpu::pipeline::make: pipelines: being made made={made} of=1000 compiled={compiled}\n", second / 60, second % 60)
    }

    #[test]
    fn tells_the_shaders_left_then_the_frame_rate() {
        let mut live = Live::new(PathBuf::new());
        live.feed("2026-12-23T21:00:00.1Z  INFO larp_gpu::host: 60.0 fps, 16.7 ms/frame (0.0 ms preparing), 0 draws/frame\n");
        assert_eq!(live.doing, Doing::Opening);
        live.feed(&made(0, 100, 5));
        assert_eq!(live.doing, Doing::Shaders { made: 100, of: 1000, left: None, new: false });
        // Ten a second: 700 left take 70 s. A line may come in two parts.
        let line = made(20, 300, 200);
        live.feed(&line[..50]);
        live.feed(&line[50..]);
        assert_eq!(live.doing, Doing::Shaders { made: 300, of: 1000, left: Some(70.0), new: true });
        live.feed("2026-12-23T21:01:10.1Z  INFO larp_gpu::pipeline::make: pipelines: every queued one is made, the title gets its input made=1000\n");
        assert_eq!(live.doing, Doing::Playing(None));
        live.feed("\u{1b}[2m2026-12-23T21:02:00.1Z\u{1b}[0m  INFO larp_gpu::host: 24.9 fps, 40.1 ms/frame (5.0 ms preparing), 4135 draws/frame\n");
        assert_eq!(live.doing, Doing::Playing(Some(24.9)));
    }

    #[test]
    fn waits_are_said_for_people() {
        assert_eq!([wait(20.0), wait(1300.0), wait(3900.0)], ["menos de 1 min", "uns 22 min", "1 h 05"]);
    }
}
