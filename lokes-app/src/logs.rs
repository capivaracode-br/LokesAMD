//! logs\play.log read into what the Logs page shows: the frame line every few
//! seconds, the hitches, the card's memory, the Raio-X lines and errors.

use crate::session::End;

#[derive(Clone, Copy)]
pub struct Sample {
    /// Seconds since the log's first line.
    pub t: f64,
    pub fps: f64,
    pub draws: u32,
    /// The card's busy share the frame line gives.
    #[allow(dead_code)]
    pub busy: Option<u32>,
}

#[derive(Default)]
pub struct Summary {
    pub samples: Vec<Sample>,
    pub hitches: Vec<(f64, f64)>,
    /// The most of the card's memory in use, and the budget then, MB.
    pub memory: Option<(u32, u32)>,
    pub pressure: usize,
    pub raio_x_cpu: Option<String>,
    pub frame_line: Option<String>,
    pub errors: Vec<String>,
    pub first: Option<String>,
    /// The last line's time, UTC.
    pub last: Option<String>,
    pub end: End,
    /// Where the game broke: the code, the module and the place in it.
    pub crash: Option<(String, String, String)>,
    /// Windows had no more memory to give.
    pub no_memory: bool,
    /// The points the card drew and the points the upscaler made of them: `1280x720`, `1920x1080`.
    pub drawn: Option<(String, String)>,
    /// Frame generation's lines in the world: (pictures a second, late ones, all of them).
    shown: Vec<(f64, f64, f64)>,
}

/// The line without colour codes and NULs.
pub fn clean(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            // ESC [ ... letter
            for d in chars.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else if c != '\0' {
            out.push(c);
        }
    }
    out
}

/// Seconds of the day in `2026-12-18T00:24:00.044677Z`, with the day as a count of seconds.
pub fn stamp(line: &str) -> Option<f64> {
    let b = line.as_bytes();
    if b.len() < 19 || b[10] != b'T' || b[13] != b':' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| line.get(r)?.parse::<f64>().ok();
    let day = n(8..10)?;
    let secs = line.get(17..).and_then(|s| s.split(|c: char| c != '.' && !c.is_ascii_digit()).next())?.parse::<f64>().ok()?;
    Some(day * 86_400.0 + n(11..13)? * 3600.0 + n(14..16)? * 60.0 + secs)
}

/// The number just before `word` in `line`.
fn number_before(line: &str, word: &str) -> Option<f64> {
    let at = line.find(word)?;
    line[..at].split_whitespace().last()?.trim_end_matches('%').parse().ok()
}

/// The frame rate and the draws a frame, where `line` (clean) is the frame line.
pub fn frame_line(line: &str) -> Option<(f64, u32)> {
    let rest = &line[line.find("larp_gpu::host: ")? + 16..];
    let fps = rest.split_once(" fps,")?.0.trim().parse().ok()?;
    Some((fps, number_before(rest, "draws/frame").unwrap_or(0.0) as u32))
}

pub fn parse(text: &str) -> Summary {
    let mut s = Summary::default();
    let mut start = None;
    let (mut closed, mut removed, mut broke) = (false, false, false);
    for raw in text.lines() {
        let line = clean(raw);
        let t = stamp(&line);
        if let (Some(t), None) = (t, start) {
            start = Some(t);
            s.first = line.get(..19).map(str::to_owned);
        }
        if t.is_some() {
            s.last = line.get(..19).map(str::to_owned);
        }
        let rel = t.zip(start).map_or(0.0, |(t, s0)| t - s0);
        if let Some((fps, draws)) = frame_line(&line) {
            s.samples.push(Sample { t: rel, fps, draws, busy: number_before(&line, "busy").map(|b| b as u32) });
        }
        if line.contains("hitch: a frame of ") {
            if let Some(ms) = line.split("hitch: a frame of ").nth(1).and_then(|r| r.split(' ').next()).and_then(|v| v.parse().ok()) {
                s.hitches.push((rel, ms));
            }
            if let Some(mem) = line.split("the card's memory ").nth(1) {
                let mut words = mem.split_whitespace();
                let used = words.next().and_then(|w| w.parse().ok());
                let budget = words.nth(1).and_then(|w| w.parse().ok());
                if let (Some(u), Some(b)) = (used, budget) {
                    s.use_memory(u, b);
                }
            }
        }
        if let Some(mem) = line.split("the card's own in use ").nth(1) {
            let mut n = mem.split(" MB").filter_map(|p| p.split_whitespace().last()?.parse().ok());
            if let (Some(u), Some(b)) = (n.next(), n.next()) {
                s.use_memory(u, b);
            }
        }
        if s.samples.last().is_some_and(|l| l.draws > 500) {
            if let Some(shown) = shown_line(&line) {
                s.shown.push(shown);
            }
        }
        if s.crash.is_none() {
            s.crash = crash_line(&line);
        }
        if let Some(rest) = line.split("max_render=").nth(1) {
            let word = |t: &str| t.split_whitespace().next().filter(|w| w.split('x').count() == 2 && w.bytes().all(|b| b.is_ascii_digit() || b == b'x')).map(str::to_owned);
            s.drawn = word(rest).zip(rest.split("max_upscale=").nth(1).and_then(word));
        }
        s.no_memory |= line.contains("os error 1455") || line.contains("LLVM ERROR: out of memory");
        closed |= line.contains("suspending (window closed)") || line.contains("title: ending (");
        removed |= line.contains("host GPU device removed") || line.contains("host GPU failure");
        broke |= line.contains("panicked at") || line.contains("larp: panic on thread") || line.contains("unhandled exception");
        if line.contains("Lokes VRAM pressure") {
            s.pressure += 1;
        }
        if let Some(at) = line.find("Raio-X CPU:") {
            s.raio_x_cpu = Some(line[at..].to_owned());
        }
        if let Some(at) = line.find("the title's frame in the layer") {
            s.frame_line = Some(line[at..].to_owned());
        }
        if (line.contains(" ERROR ") || line.contains("0x887A0006") || line.contains("0x887A0005") || line.contains("panicked"))
            && s.errors.len() < 20
        {
            s.errors.push(line.get(..line.len().min(300)).unwrap_or("").to_owned());
        }
    }
    s.end = match (removed, closed, broke) {
        (true, ..) => End::Driver,
        (_, true, _) => End::Normal,
        (.., true) => End::Broke,
        _ => End::Cut,
    };
    s
}

/// "unhandled exception 0x80000003 at larp-image-b99f.dll+0x3e42541": the code, the module and the place.
fn crash_line(line: &str) -> Option<(String, String, String)> {
    let mut words = line.split("unhandled exception ").nth(1)?.split_whitespace();
    let code = words.next().filter(|c| c.starts_with("0x"))?;
    let (module, place) = words.nth(1)?.trim_end_matches([',', ';', ':']).rsplit_once("+0x")?;
    Some((code.to_lowercase(), module.to_lowercase(), place.to_lowercase()))
}

/// Frame generation's line: the pictures a second, the late ones and all of them.
fn shown_line(line: &str) -> Option<(f64, f64, f64)> {
    let rest = line.split("frame generation shown: ").nth(1)?;
    let [rate, made, own, late] = [" pictures/s", " generated", " the title's", " late"].map(|w| {
        let at = rest.find(w)?;
        rest[..at].rsplit(['(', ' ']).next()?.parse::<f64>().ok()
    });
    let late = late?;
    Some((rate?, late, made? + own? + late))
}

impl Summary {
    fn use_memory(&mut self, used: u32, budget: u32) {
        if self.memory.is_none_or(|(most, _)| used > most) {
            self.memory = Some((used, budget));
        }
    }

    /// Seconds in the world: between its lines, one after the other.
    pub fn played(&self) -> f64 {
        self.samples.windows(2).filter(|w| w[0].draws > 500 && w[1].draws > 500).map(|w| (w[1].t - w[0].t).clamp(0.0, 30.0)).sum()
    }

    /// Pictures a second on the screen in the world, where frame generation ran.
    pub fn shown(&self) -> Option<f64> {
        (!self.shown.is_empty()).then(|| self.shown.iter().map(|s| s.0).sum::<f64>() / self.shown.len() as f64)
    }

    /// The share of the pictures that came late and were left out.
    pub fn late(&self) -> Option<f64> {
        let (late, all) = self.shown.iter().fold((0.0, 0.0), |(l, a), s| (l + s.1, a + s.2));
        (all > 0.0).then(|| late / all)
    }

    /// The frame lines in the world: more than 500 draws a frame (menus and loading draw a handful).
    pub fn world(&self) -> impl Iterator<Item = &Sample> {
        self.samples.iter().filter(|s| s.draws > 500)
    }

    /// Average fps of the world frames, the lowest 5 s line and how many lines.
    pub fn fps_stats(&self) -> Option<(f64, f64, usize)> {
        let v: Vec<f64> = self.world().map(|s| s.fps).collect();
        (!v.is_empty()).then(|| (v.iter().sum::<f64>() / v.len() as f64, v.iter().copied().fold(f64::MAX, f64::min), v.len()))
    }

    /// The frame rate along the time in the world: its seconds, menus and loading left out, and the frames a second then.
    pub fn world_line(&self) -> Vec<(f64, f64)> {
        let mut at = 0.0;
        let mut last: Option<f64> = None;
        self.world()
            .map(|w| {
                at += last.map_or(0.0, |l| (w.t - l).clamp(0.0, 30.0));
                last = Some(w.t);
                (at, w.fps)
            })
            .collect()
    }

    /// The hitches in the world: its second then, and how long each took, ms.
    pub fn world_hitches(&self) -> Vec<(f64, f64)> {
        let world: Vec<f64> = self.world().map(|w| w.t).collect();
        let line = self.world_line();
        let of = |&(t, ms): &(f64, f64)| {
            let i = world.partition_point(|w| *w < t);
            // (A line a few seconds after the last one: nothing loaded between them.)
            (i > 0 && i < world.len() && world[i] - world[i - 1] < 30.0).then(|| (line[i - 1].0 + t - world[i - 1], ms))
        };
        self.hitches.iter().filter_map(of).collect()
    }

    /// The frame rate in the world from its start to its end, in at most `n` points.
    pub fn line(&self, n: usize) -> Vec<f32> {
        let v: Vec<f64> = self.world().map(|s| s.fps).collect();
        let n = n.min(v.len());
        (0..n)
            .map(|i| {
                let part = &v[i * v.len() / n..(i + 1) * v.len() / n];
                (part.iter().sum::<f64>() / part.len() as f64) as f32
            })
            .collect()
    }

    /// The share of world lines at or above `fps`.
    pub fn share_at_least(&self, fps: f64) -> f64 {
        let (n, k) = self.world().fold((0, 0), |(n, k), s| (n + 1, k + usize::from(s.fps >= fps)));
        if n == 0 { 0.0 } else { k as f64 / n as f64 }
    }
}

/// The Raio-X CPU line's stages: (name, ms a frame).
pub fn raio_x_stages(line: &str) -> Vec<(String, f64)> {
    let Some(rest) = line.split("ms in all; ").nth(1) else { return Vec::new() };
    rest.split("; ")
        .filter_map(|part| {
            let open = part.rfind(" (")?;
            let head = &part[..open];
            let sp = head.rfind(' ')?;
            Some((head[..sp].to_owned(), head[sp + 1..].parse().ok()?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_drawn_in_so_many_points() {
        let samples = (0..100).map(|i| Sample { t: f64::from(i) * 5.0, fps: if i < 50 { 20.0 } else { 30.0 }, draws: if i % 10 == 9 { 1 } else { 4000 }, busy: None }).collect();
        let s = Summary { samples, ..Summary::default() };
        let line = s.line(8);
        assert_eq!((line.len(), line[0], line[7]), (8, 20.0, 30.0));
        assert_eq!(s.line(4000).len(), 90);
    }

    #[test]
    fn the_time_in_the_world_leaves_the_menus_out() {
        // Ten seconds, a menu of a hundred, five more; a hitch in each.
        let sample = |t: f64, fps: f64, draws: u32| Sample { t, fps, draws, busy: None };
        let samples = vec![sample(10.0, 30.0, 4000), sample(15.0, 28.0, 4000), sample(60.0, 60.0, 10), sample(115.0, 26.0, 4000), sample(120.0, 24.0, 4000)];
        let s = Summary { samples, hitches: vec![(12.0, 80.0), (70.0, 900.0), (117.0, 300.0), (400.0, 50.0)], ..Summary::default() };
        assert_eq!(s.world_line(), [(0.0, 30.0), (5.0, 28.0), (35.0, 26.0), (40.0, 24.0)]);
        assert_eq!(s.world_hitches(), [(2.0, 80.0), (37.0, 300.0)]);
    }

    #[test]
    fn the_points_drawn_are_the_upscalers() {
        let log = "2026-12-24T01:15:16.9Z  INFO larp_gpu::fsr: FSR: the title's upscaler context made flags=0x29 max_render=1280x720 max_upscale=1920x1080 headers=\"4.1.1\"\n";
        assert_eq!(parse(log).drawn, Some(("1280x720".to_owned(), "1920x1080".to_owned())));
        assert_eq!(parse("x max_render=C:\\x max_upscale=1920x1080\n").drawn, None);
    }

    #[test]
    fn reads_frame_lines_and_hitches() {
        let log = "\u{1b}[2m2026-12-18T00:24:00.044677Z\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m larp_gpu::host: 46.7 fps, 21.4 ms/frame (0.4 ms preparing), 1 draws/frame; the card about 13% busy\n\
                   2026-12-18T00:25:58.000000Z  INFO larp_gpu::host: 22.8 fps, 43.8 ms/frame (7.8 ms preparing: copies), 7210 draws/frame; dropped; the card about 91% busy\n\
                   2026-12-18T00:31:51.000000Z  WARN larp_gpu::hitch: hitch: a frame of 80 ms where the 14 before ran at 32.4 ms (median); the card's memory 6547 of 7127 MB; frame generation off\n\
                   2026-12-18T00:32:00.000000Z  INFO larp_gpu::submitzones: Raio-X CPU: the layer's submit path by place and stage (LARP_CARD_TIMES), ms a frame over 120 frames, threads added up (times entered a frame): 12.50 ms in all; steps (copies, refreshes, fills) 6.100 (19.0); flushes 2.000 (19.0)\n";
        let s = parse(log);
        assert_eq!(s.samples.len(), 2);
        assert_eq!(s.samples[1].draws, 7210);
        assert_eq!(s.samples[1].busy, Some(91));
        assert!((s.samples[1].t - 118.0).abs() < 0.1);
        assert_eq!(s.fps_stats().map(|f| f.2), Some(1));
        assert_eq!(s.hitches.len(), 1);
        assert_eq!(s.hitches[0].1, 80.0);
        assert!((s.hitches[0].0 - 470.96).abs() < 0.1);
        assert_eq!(s.memory, Some((6547, 7127)));
        assert_eq!((s.line(48), s.line(0)), (vec![22.8], vec![]));
        let st = raio_x_stages(s.raio_x_cpu.as_deref().unwrap());
        assert_eq!(st, vec![("steps (copies, refreshes, fills)".to_owned(), 6.1), ("flushes".to_owned(), 2.0)]);
    }
}
