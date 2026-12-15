//! Lokes dynamic resolution: the upscaler's render size raised where the card has room to spare, and back.
//!
//! The render size is the one launched with (`LARP_UPSCALER_SCALE`, the floor: never under it) or one of the steps
//! above it (balanced 0.58, quality 0.667). At each frame-rate line (every 5 s, `crate::host`): with the title's own
//! frames over the target by a quarter for three lines in a row, and 700 MB of the card's memory free, a step up;
//! under the target for two lines, a step down. A step is taken at the title's frame reset (`crate::dlss::ask_scale`),
//! which makes its targets again: a short pause, so steps are at least 30 s apart, never while pipelines are being
//! made, never in a menu or a load (45 frames a second or more). `LARP_DRS`: the target in frames a second (0 or unset: off).

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const STEPS: [f64; 3] = [0.5, 0.58, 2.0 / 3.0];
const APART: Duration = Duration::from_secs(30);
const ROOM: u64 = 700 << 20;

fn target() -> f64 {
    static TARGET: OnceLock<f64> = OnceLock::new();
    *TARGET.get_or_init(|| {
        let t = std::env::var("LARP_DRS").ok().and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(0.0);
        let t = if t.is_finite() { t.clamp(0.0, 60.0) } else { 0.0 };
        if t > 0.0 {
            tracing::info!(target_fps = t, "Lokes dynamic resolution: the render size raised above the one launched with where the card has room (LARP_DRS)");
        }
        t
    })
}

/// The step launched with: the first of [`STEPS`] at or over `LARP_UPSCALER_SCALE` (performance when unset).
fn floor() -> usize {
    let launched = std::env::var("LARP_UPSCALER_SCALE").ok().and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(0.5);
    STEPS.iter().position(|&s| s >= launched - 0.01).unwrap_or(STEPS.len() - 1)
}

struct State {
    step: usize,
    up: u32,
    down: u32,
    last: Option<Instant>,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);

/// What [`decide`] does with one frame-rate line.
#[derive(Debug, PartialEq)]
enum Move {
    Stay,
    Up,
    Down,
}

/// The step after a line at `fps` with `room` of the card free, from `step` (floor `lowest`), counting lines in a row
/// in `up` and `down`.
fn decide(fps: f64, target: f64, room: u64, step: usize, lowest: usize, up: &mut u32, down: &mut u32) -> Move {
    if fps < target - 0.5 {
        *up = 0;
        *down += 1;
        if *down >= 2 && step > lowest {
            *down = 0;
            return Move::Down;
        }
    } else if fps >= target * 1.25 && room >= ROOM {
        *down = 0;
        *up += 1;
        if *up >= 3 && step + 1 < STEPS.len() {
            *up = 0;
            return Move::Up;
        }
    } else {
        *up = 0;
        *down = 0;
    }
    Move::Stay
}

/// A frame-rate line: `fps` the title's own frames a second over the last 5 s.
pub(crate) fn report(fps: f64) {
    let target = target();
    if target <= 0.0 || !crate::dlss::live() {
        return;
    }
    let mut held = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let lowest = floor();
    let state = held.get_or_insert(State { step: lowest, up: 0, down: 0, last: None });
    // A menu, a load or a loading screen (they run far over any target: a step up taken there was
    // a step the world could not hold, 0.58 at 52 a second in a load and 18 in the street), or
    // pipelines being made: nothing to judge.
    if fps >= 45.0 || crate::pipeline::making() > 0 {
        state.up = 0;
        state.down = 0;
        return;
    }
    if state.last.is_some_and(|t| t.elapsed() < APART) {
        return;
    }
    let room = crate::cardmem::room().1.unwrap_or(0);
    let to = match decide(fps, target, room, state.step, lowest, &mut state.up, &mut state.down) {
        Move::Stay => return,
        Move::Up => state.step + 1,
        Move::Down => state.step - 1,
    };
    tracing::info!(
        fps,
        target,
        card_room_mb = room >> 20,
        "Lokes dynamic resolution: render size {} -> {} of the output's",
        STEPS[state.step],
        STEPS[to]
    );
    state.step = to;
    state.last = Some(Instant::now());
    crate::dlss::ask_scale(STEPS[to]);
}

#[test]
fn steps_up_with_room_for_three_lines_and_down_after_two_under() {
    let (mut up, mut down) = (0, 0);
    let room = 1 << 30;
    assert_eq!(decide(28.0, 20.0, room, 0, 0, &mut up, &mut down), Move::Stay);
    assert_eq!(decide(28.0, 20.0, room, 0, 0, &mut up, &mut down), Move::Stay);
    assert_eq!(decide(28.0, 20.0, room, 0, 0, &mut up, &mut down), Move::Up);
    // No room on the card: no step up.
    let (mut up, mut down) = (0, 0);
    for _ in 0..5 {
        assert_eq!(decide(28.0, 20.0, 100 << 20, 0, 0, &mut up, &mut down), Move::Stay);
    }
    // Under the target twice: down, never under the floor.
    let (mut up, mut down) = (0, 0);
    assert_eq!(decide(17.0, 20.0, room, 1, 0, &mut up, &mut down), Move::Stay);
    assert_eq!(decide(17.0, 20.0, room, 1, 0, &mut up, &mut down), Move::Down);
    let (mut up, mut down) = (0, 0);
    for _ in 0..4 {
        assert_eq!(decide(17.0, 20.0, room, 0, 0, &mut up, &mut down), Move::Stay);
    }
}
