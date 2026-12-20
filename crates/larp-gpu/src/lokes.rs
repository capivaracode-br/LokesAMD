//! Lokes' own: what the performance panel (F9) shows beyond larp's (what holds the frame back, the
//! processor's use, the state of Lokes' features, the version) and the frame recorder the F10 menu
//! starts (`larp_hle` settings: Lokes, record), and the menu's live switches for Lokes VRS and Nitidez.
//!
//! The recorder: from the menu's start, each of the title's frames at the host's present notes its
//! time for [`RECORD_SECONDS`] (the panel's sampler calls [`frame`] at every present, shown or not);
//! then a thread writes `logs\lokes-fps-<date>-<time>.csv` (one row a frame: seconds from the start
//! and the frame's milliseconds) and the log says the average, the 1 % and 0.1 % lows and the
//! longest frame. Nothing is kept while none runs: a present reads one atomic.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

use crate::overlay::Tone;

/// Lokes' version, as the launcher's.
pub const VERSION: &str = "1.1.0";

/// The launcher's pink, for the panel's foot.
pub(crate) const PINK: [u8; 3] = [255, 61, 154];

/// The panel's foot: Lokes, its version, and the build's commit where the build knew it.
pub(crate) fn version_line() -> String {
    match option_env!("LOKES_COMMIT").map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) => format!("Lokes v{VERSION} ({c})"),
        None => format!("Lokes v{VERSION}"),
    }
}

/// What holds the frame back now, for the panel's Limit row: the shaders while pipelines are being
/// made, the card's memory past its budget, the card when it is busy (`busy`, percent, NaN while not
/// known) 90 % of the time or more, else the processor (the card waits for work).
pub(crate) fn limit(busy: f32) -> (String, Tone) {
    let [_, _, _, waiting] = crate::pipeline::host_counts();
    let over = crate::host::host()
        .and_then(|h| h.video_memory_groups())
        .is_some_and(|g| g[0][1] > g[0][0]);
    let (what, tone) = limit_of(waiting > 0, over, busy);
    (what.to_owned(), tone)
}

fn limit_of(compiling: bool, over_budget: bool, busy: f32) -> (&'static str, Tone) {
    match () {
        _ if compiling => ("Shaders", Tone::Fixed),
        _ if over_budget => ("VRAM", Tone::Fixed),
        _ if busy.is_nan() => ("-", Tone::Dim),
        _ if busy >= 90.0 => ("GPU", Tone::Value),
        _ => ("CPU", Tone::Fixed),
    }
}

/// The processor's use, all cores, over the time since the last call (at least a quarter second
/// apart: a closer call gives the last figure); `None` until there are two readings.
pub(crate) fn cpu_percent() -> Option<f32> {
    static LAST: Mutex<Option<(Instant, [u64; 3], Option<f32>)>> = Mutex::new(None);
    let now = system_times()?;
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    match last.as_mut() {
        Some((at, _, shown)) if at.elapsed() < Duration::from_millis(250) => *shown,
        Some((at, before, shown)) => {
            let busy = busy_share(*before, now);
            (*at, *before, *shown) = (Instant::now(), now, busy.or(*shown));
            *shown
        }
        None => {
            *last = Some((Instant::now(), now, None));
            None
        }
    }
}

/// The share of the time between two readings of [idle, kernel, user] (kernel counts idle in it)
/// the processors were busy, in percent.
fn busy_share(before: [u64; 3], now: [u64; 3]) -> Option<f32> {
    let [idle, kernel, user] = [0, 1, 2].map(|i| now[i].saturating_sub(before[i]));
    let total = kernel + user;
    (total > 0).then(|| ((total.saturating_sub(idle)) as f64 * 100.0 / total as f64) as f32)
}

/// The system's idle, kernel and user times, in 100 ns.
fn system_times() -> Option<[u64; 3]> {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::GetSystemTimes;
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: plain query into our structures.
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    let n = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    Some([n(idle), n(kernel), n(user)])
}

/// Lokes' features as they run, for the full panel: a name, its state, and whether it is on.
pub(crate) fn features() -> Vec<(&'static str, String, bool)> {
    let ponte = crate::perf_flags::fed_mapped();
    let gated = crate::pager::gated_total();
    let reserved = crate::cardmem::reserved_bytes();
    let raio_x = crate::cardzones::times();
    let vrs = crate::vrs::status();
    let nitidez = crate::mvfg::nitidez_status();
    vec![
        ("Ponte", if ponte { "on".to_owned() } else { "off".to_owned() }, ponte),
        ("Portão", if gated > 0 { format!("{gated} recusas") } else { "on".to_owned() }, true),
        (
            "Reserva VRAM",
            match reserved {
                Some(b) => format!("{} MB", b >> 20),
                None => "off".to_owned(),
            },
            reserved.is_some(),
        ),
        ("VRS", vrs.clone(), vrs != "off"),
        ("Nitidez", nitidez.clone(), nitidez != "off"),
        ("Turbo", crate::turbo::short().unwrap_or_else(|| "off".to_owned()), crate::turbo::short().is_some()),
        ("Raio-X", if raio_x { "on".to_owned() } else { "off".to_owned() }, raio_x),
    ]
}

/// The frames the recorder notes.
pub const RECORD_SECONDS: u64 = 60;

/// Whether a recording runs: the one atomic a present reads while none does.
static RECORDING: AtomicBool = AtomicBool::new(false);

struct Recording {
    began: Instant,
    last: Option<Instant>,
    times: Vec<f32>,
}

static RECORD: Mutex<Option<Recording>> = Mutex::new(None);
/// The last recording's summary, for the menu's line and the panel.
static LAST: Mutex<Option<String>> = Mutex::new(None);

/// The F10 menu: starts recording the next [`RECORD_SECONDS`] of frames (one running goes on).
pub fn record() {
    let mut held = RECORD.lock().unwrap_or_else(|e| e.into_inner());
    if held.is_some() {
        return;
    }
    *held = Some(Recording { began: Instant::now(), last: None, times: Vec::with_capacity(8192) });
    RECORDING.store(true, Relaxed);
    tracing::info!("Lokes: recording the frames' times for {RECORD_SECONDS} s (F10)");
}

/// One of the title's frames at the host's present.
pub(crate) fn frame() {
    crate::turbo::frame();
    if !RECORDING.load(Relaxed) {
        return;
    }
    let mut held = RECORD.lock().unwrap_or_else(|e| e.into_inner());
    let Some(r) = held.as_mut() else { return };
    let now = Instant::now();
    if let Some(last) = r.last {
        r.times.push(now.duration_since(last).as_secs_f32() * 1000.0);
    }
    r.last = Some(now);
    if now.duration_since(r.began) >= Duration::from_secs(RECORD_SECONDS) {
        let done = held.take();
        RECORDING.store(false, Relaxed);
        drop(held);
        if let Some(r) = done {
            let _ = std::thread::Builder::new().name("lokes-record".into()).spawn(move || write(r.times));
        }
    }
}

/// The recording's file and summary.
fn write(times: Vec<f32>) {
    let summary = summarize(&times);
    let dir = std::path::Path::new("logs");
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join(format!("lokes-fps-{}.csv", stamp(std::time::SystemTime::now())));
    let mut text = String::with_capacity(times.len() * 16 + 64);
    text.push_str("seconds,frame_ms\n");
    let mut at = 0.0f64;
    for ms in &times {
        at += f64::from(*ms) / 1000.0;
        text.push_str(&format!("{at:.4},{ms:.3}\n"));
    }
    let line = match (&summary, std::fs::write(&path, text)) {
        (Some(s), Ok(())) => format!("{s} ({})", path.display()),
        (Some(s), Err(e)) => format!("{s} (file not written: {e})"),
        (None, _) => "too few frames".to_owned(),
    };
    tracing::info!("Lokes: {RECORD_SECONDS} s of frames recorded: {line}");
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = summary;
}

/// Average fps, 1 % and 0.1 % lows (the mean of the slowest hundredth and thousandth) and the
/// longest frame, of frame times in ms.
fn summarize(times: &[f32]) -> Option<String> {
    let sum: f32 = times.iter().sum();
    if times.len() < 10 || sum <= 0.0 {
        return None;
    }
    let mut sorted = times.to_vec();
    sorted.sort_by(|a, b| b.total_cmp(a));
    let mean = |k: usize| sorted[..k.max(1)].iter().sum::<f32>() / k.max(1) as f32;
    let fps = |ms: f32| 1000.0 / ms.max(0.001);
    Some(format!(
        "{:.1} fps, 1% {:.1}, 0.1% {:.1}, longest {:.1} ms, {} frames",
        times.len() as f32 * 1000.0 / sum,
        fps(mean(times.len().div_ceil(100))),
        fps(mean(times.len().div_ceil(1000))),
        sorted[0],
        times.len()
    ))
}

/// The panel's line while a recording runs or after one: the seconds left, or the last summary.
pub(crate) fn recording_line() -> Option<String> {
    if RECORDING.load(Relaxed) {
        let held = RECORD.lock().unwrap_or_else(|e| e.into_inner());
        let left = held.as_ref().map_or(0, |r| RECORD_SECONDS.saturating_sub(r.began.elapsed().as_secs()));
        return Some(format!("{left} s"));
    }
    None
}

/// The menu's line for the recorder.
pub fn record_status() -> String {
    if let Some(line) = recording_line() {
        return format!("recording, {line} left");
    }
    match LAST.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        Some(s) => format!("last: {s}; file in logs"),
        None => format!("{RECORD_SECONDS} s of frames to logs\\lokes-fps-*.csv"),
    }
}

/// `YYYYMMDD-HHMMSS` (UTC) of a time.
fn stamp(t: std::time::SystemTime) -> String {
    let secs = t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = (secs / 86_400, secs % 86_400);
    let (y, m, d) = civil(days as i64);
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", rest / 3600, rest / 60 % 60, rest % 60)
}

/// The civil date of a count of days since 1970-01-01 (Howard Hinnant's algorithm).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// The F10 menu's live switches (`larp_hle` settings).
pub fn ask_vrs(strength: Option<f32>) {
    crate::vrs::ask(strength);
}
pub fn vrs_status() -> String {
    crate::vrs::status()
}
pub fn ask_nitidez(strength: Option<f32>) {
    crate::mvfg::ask_nitidez(strength);
}
pub fn nitidez_status() -> String {
    crate::mvfg::nitidez_status()
}
pub fn ask_turbo(fps: Option<f32>) {
    crate::turbo::ask(fps);
}
pub fn turbo_status() -> String {
    crate::turbo::status()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_is_shaders_then_memory_then_the_card_then_the_processor() {
        assert_eq!(limit_of(true, true, 99.0).0, "Shaders");
        assert_eq!(limit_of(false, true, 99.0).0, "VRAM");
        assert_eq!(limit_of(false, false, f32::NAN).0, "-");
        assert_eq!(limit_of(false, false, 95.0).0, "GPU");
        assert_eq!(limit_of(false, false, 70.0).0, "CPU");
    }

    #[test]
    fn busy_share_counts_kernel_with_idle_in_it() {
        assert_eq!(busy_share([0, 0, 0], [50, 80, 20]), Some(50.0));
        assert_eq!(busy_share([10, 10, 10], [10, 10, 10]), None);
    }

    #[test]
    fn summaries_and_stamps() {
        let times = vec![20.0f32; 1000];
        let s = summarize(&times).unwrap();
        assert!(s.starts_with("50.0 fps, 1% 50.0, 0.1% 50.0"), "{s}");
        assert!(summarize(&[1.0; 3]).is_none());
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_806), (2026, 12, 19));
        let t = std::time::UNIX_EPOCH + Duration::from_secs(20_806 * 86_400 + 3600 * 23 + 61);
        assert_eq!(stamp(t), "20261219-230101");
    }
}
