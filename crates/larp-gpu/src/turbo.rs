//! Lokes' Modo Turbo: holds a frame rate by turning Lokes VRS up while the title's frames fall short of it,
//! and back once there is room again.
//!
//! The title's frames (not frame generation's pictures) are counted at the host's present ([`frame`], from
//! `crate::lokes::frame`) in windows of [`WINDOW`]. Each window's rate goes to [`Turbo::step`]: two windows
//! in a row under 95 % of the target raise the level (0 nothing, 1 VRS on, 2 VRS forte), four in a row over
//! 120 % lower it, and after each change the next two windows are not judged, so that the change shows first.
//! Not judged either: windows while pipelines are being made (the frame falls for the shaders, not for the
//! shading), and windows of a menu, a load or a scene standing still (at 45 frames a second or more and half again
//! the target: on an RX 7600 at 30 the level went down at 41 to 60 a second and back up 10 s later, six times in 50
//! minutes). The level is a floor under the player's own VRS ([`crate::vrs::boost`]): what they chose stays the
//! least. A step of the render size after VRS forte was tried and left out: each change stood the game still for
//! 1.2 to 1.7 s (the title makes its targets again) and the frame rate after it was the one before.
//!
//! The target: `LARP_LOKES_TURBO` as the launch set it (`30`, `40`, `60`, or `on` for 30; off without it),
//! or the F10 menu's ([`ask`]) once it chose one.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// A judged window's length.
const WINDOW: Duration = Duration::from_secs(2);
/// The highest level: VRS forte.
const TOP: u8 = 2;

/// The menu's target, in frames a second; [`NONE`] before it chose one (then the launch's).
static LIVE: AtomicU32 = AtomicU32::new(NONE);
const NONE: u32 = u32::MAX;

fn started(asked: Option<&str>) -> u32 {
    match asked.map(str::trim) {
        Some("on") | Some("1") => 30,
        Some(n) => n.parse::<u32>().ok().filter(|n| (15..=240).contains(n)).unwrap_or(0),
        None => 0,
    }
}

/// The target frame rate, 0 off.
fn target() -> u32 {
    let asked = LIVE.load(Relaxed);
    if asked != NONE {
        return asked;
    }
    static TARGET: OnceLock<u32> = OnceLock::new();
    *TARGET.get_or_init(|| {
        let t = started(std::env::var("LARP_LOKES_TURBO").ok().as_deref());
        if t > 0 {
            tracing::info!(target = t, "Lokes Modo Turbo: holding the frame rate with VRS (LARP_LOKES_TURBO)");
        }
        t
    })
}

/// The F10 menu: the target (0 off) from now on; `None` gives the launch's back.
pub fn ask(fps: Option<f32>) {
    let value = fps.map_or(NONE, |f| f.clamp(0.0, 240.0) as u32);
    if LIVE.swap(value, Relaxed) != value {
        tracing::info!(target = target(), "Lokes Modo Turbo: target set by the F10 menu");
    }
    if target() == 0 {
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        *state = None;
        drop(state);
        crate::vrs::boost(0.0);
    }
}

/// What the controller decided, judging one window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Move {
    Stay,
    Up,
    Down,
}

/// The controller: the level and the windows counted toward a change.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Turbo {
    pub level: u8,
    low: u8,
    high: u8,
    /// Windows left before the next is judged.
    cool: u8,
}

impl Turbo {
    /// Judges a window: `fps` its rate, `target` the one to hold, `skip` a window not to judge.
    pub(crate) fn step(&mut self, fps: f32, target: u32, skip: bool) -> Move {
        if self.cool > 0 {
            self.cool -= 1;
            return Move::Stay;
        }
        // A menu, a load, a scene standing still: far over any target.
        let idle = fps >= 45.0_f32.max(target as f32 * 1.5);
        if skip || target == 0 || idle {
            self.low = 0;
            self.high = 0;
            return Move::Stay;
        }
        let t = target as f32;
        if fps < t * 0.95 {
            self.low += 1;
            self.high = 0;
        } else if fps > t * 1.2 {
            self.high += 1;
            self.low = 0;
        } else {
            self.low = 0;
            self.high = 0;
        }
        if self.low >= 2 && self.level < TOP {
            self.level += 1;
            self.low = 0;
            self.cool = 2;
            return Move::Up;
        }
        if self.high >= 4 && self.level > 0 {
            self.cool = 2;
            self.level -= 1;
            self.high = 0;
            return Move::Down;
        }
        Move::Stay
    }
}

struct State {
    turbo: Turbo,
    began: Instant,
    frames: u32,
    last_fps: f32,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// One of the title's frames at the host's present. One atomic while the Modo Turbo is off.
pub(crate) fn frame() {
    let target = target();
    if target == 0 {
        return;
    }
    let mut held = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    let state = held.get_or_insert_with(|| State { turbo: Turbo::default(), began: now, frames: 0, last_fps: 0.0 });
    state.frames += 1;
    let took = now.duration_since(state.began);
    if took < WINDOW {
        return;
    }
    let fps = state.frames as f32 / took.as_secs_f32();
    let [_, _, _, compiling] = crate::pipeline::host_counts();
    // A window far longer than asked is a pause (loading, the menu open): not judged.
    let skip = compiling > 0 || took > WINDOW * 3;
    let moved = state.turbo.step(fps, target, skip);
    state.began = now;
    state.frames = 0;
    state.last_fps = fps;
    let level = state.turbo.level;
    drop(held);
    if moved != Move::Stay {
        tracing::info!(fps = format!("{fps:.1}"), target, level, "Lokes Modo Turbo: {}", if moved == Move::Up { "VRS up" } else { "VRS down" });
        crate::vrs::boost(f32::from(level));
    }
}

/// The menu's and the panel's line.
pub fn status() -> String {
    let target = target();
    if target == 0 {
        return "off".to_owned();
    }
    if !crate::vrs::can() {
        return format!("target {target} fps; the card has no tier 2 variable rate shading, nothing to turn");
    }
    let held = STATE.lock().unwrap_or_else(|e| e.into_inner());
    match held.as_ref() {
        Some(s) if s.last_fps > 0.0 => format!(
            "target {target} fps, now {:.0}; {}",
            s.last_fps,
            match s.turbo.level {
                0 => "VRS as you chose",
                1 => "VRS on",
                _ => "VRS forte",
            }
        ),
        _ => format!("target {target} fps"),
    }
}

/// The panel's short line: the level, or `None` while off.
pub(crate) fn short() -> Option<String> {
    let target = target();
    if target == 0 {
        return None;
    }
    let level = STATE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or(0, |s| s.turbo.level);
    Some(format!("{target} fps, nível {level}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_target_reads_numbers_and_on() {
        assert_eq!(started(None), 0);
        assert_eq!(started(Some("on")), 30);
        assert_eq!(started(Some(" 40 ")), 40);
        assert_eq!(started(Some("off")), 0);
        assert_eq!(started(Some("5")), 0);
    }

    #[test]
    fn two_short_windows_raise_it_and_the_change_shows_first() {
        let mut t = Turbo::default();
        assert_eq!(t.step(20.0, 30, false), Move::Stay);
        assert_eq!(t.step(20.0, 30, false), Move::Up);
        assert_eq!(t.level, 1);
        // Two windows not judged.
        assert_eq!(t.step(20.0, 30, false), Move::Stay);
        assert_eq!(t.step(20.0, 30, false), Move::Stay);
        assert_eq!(t.step(20.0, 30, false), Move::Stay);
        assert_eq!(t.step(20.0, 30, false), Move::Up);
        assert_eq!(t.level, 2);
        // The top holds.
        for _ in 0..6 {
            assert_eq!(t.step(10.0, 30, false), Move::Stay);
        }
        assert_eq!(t.level, 2);
    }

    #[test]
    fn four_windows_with_room_lower_it() {
        let mut t = Turbo { level: 1, ..Turbo::default() };
        for _ in 0..3 {
            assert_eq!(t.step(40.0, 30, false), Move::Stay);
        }
        assert_eq!(t.step(40.0, 30, false), Move::Down);
        assert_eq!(t.level, 0);
        for _ in 0..8 {
            assert_eq!(t.step(40.0, 30, false), Move::Stay);
        }
    }

    #[test]
    fn a_menu_or_a_load_is_not_judged() {
        let mut t = Turbo { level: 2, ..Turbo::default() };
        for _ in 0..10 {
            assert_eq!(t.step(60.0, 30, false), Move::Stay);
            assert_eq!(t.step(50.0, 30, false), Move::Stay);
        }
        assert_eq!(t.level, 2);
    }

    #[test]
    fn near_the_target_or_skipped_it_stays() {
        let mut t = Turbo::default();
        for _ in 0..10 {
            assert_eq!(t.step(30.0, 30, false), Move::Stay);
        }
        assert_eq!(t.step(20.0, 30, false), Move::Stay);
        assert_eq!(t.step(20.0, 30, true), Move::Stay);
        assert_eq!(t.step(20.0, 30, false), Move::Stay);
        assert_eq!(t.level, 0);
    }
}
