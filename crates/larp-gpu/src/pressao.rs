//! Lokes VRAM pressure: the streamed textures one level coarser while the card stands past its
//! budget, and back once it has room again.
//!
//! On an 8 GB card the title's use creeps past the budget the system gives it (7.0-7.4 GB of
//! 8.1): after a frame reset (a cutscene, the map, the pause menu switch the upscaler and back)
//! some hundreds of MB stay, and the system's own budget shrinks as other programs take theirs.
//! Past it, the system moves the title's memory to the PC's: the global illumination's compute
//! went from 0.4 to 22 ms a frame there, the frame rate from 20 to 12 and it stayed so. The
//! streamed textures are the only large memory that can be given back at once without harm:
//! one level down takes about three quarters off the nearest ones (`crate::cardmem`
//! `ask_texture_drop`, the title drops the levels through its own jobs).
//!
//! At each frame-rate line (5 s): past the budget by 128 MB on two lines in a row, one level more
//! than the player's (never past the coarsest); back to the player's after 60 s with the use a
//! full 768 MB under the budget. Off with `LARP_VRAM_PRESSURE=0`. (After VODKA's streaming
//! pressure level 4, skuza and contributors, GPL-3.0-or-later; LarpCity v1.4-rc.2 frees memory
//! when the system runs low.)

use std::sync::Mutex;
use std::time::{Duration, Instant};

const OVER: u64 = 128 << 20;
const ROOM: u64 = 768 << 20;
const BACK_AFTER: Duration = Duration::from_secs(60);

fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = !std::env::var("LARP_VRAM_PRESSURE").is_ok_and(|v| matches!(v.trim(), "0" | "off"));
        if on {
            tracing::info!(
                "Lokes VRAM pressure: past the card's budget, the streamed textures one level coarser until it has room (LARP_VRAM_PRESSURE=0: off)"
            );
        }
        on
    })
}

struct State {
    /// Lines in a row past the budget.
    over: u32,
    /// The player's level while ours stands, and since when the use has had room.
    stepped: Option<(u32, Option<Instant>)>,
}
static STATE: Mutex<State> = Mutex::new(State { over: 0, stepped: None });

/// What [`decide`] does with one line.
#[derive(Debug, PartialEq)]
enum Step {
    Stay,
    Down,
    Back,
}

fn decide(used: u64, budget: u64, s: &mut State, now: Instant) -> Step {
    let past = used > budget.saturating_add(OVER);
    match s.stepped {
        None => {
            s.over = if past { s.over + 1 } else { 0 };
            if s.over >= 2 {
                s.over = 0;
                return Step::Down;
            }
        }
        Some((_, ref mut since)) => {
            if used.saturating_add(ROOM) <= budget {
                let t = *since.get_or_insert(now);
                if now.duration_since(t) >= BACK_AFTER {
                    return Step::Back;
                }
            } else {
                *since = None;
            }
        }
    }
    Step::Stay
}

/// A frame-rate line.
pub(crate) fn report() {
    if !on() {
        return;
    }
    let Some(f) = crate::cardmem::figures() else { return };
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    match decide(f.used, f.budget, &mut s, Instant::now()) {
        Step::Stay => {}
        Step::Down => {
            let player = crate::cardmem::texture_drop();
            if player >= 2 {
                return;
            }
            tracing::info!(
                used_mb = f.used >> 20,
                budget_mb = f.budget >> 20,
                "Lokes VRAM pressure: the card past its budget; streamed textures {} levels below the title's (the player's {player})",
                player + 1
            );
            crate::cardmem::ask_texture_drop(player + 1);
            s.stepped = Some((player, None));
        }
        Step::Back => {
            if let Some((player, _)) = s.stepped.take() {
                tracing::info!(
                    used_mb = f.used >> 20,
                    budget_mb = f.budget >> 20,
                    "Lokes VRAM pressure: the card has room again; streamed textures back to the player's {player} levels"
                );
                crate::cardmem::ask_texture_drop(player);
            }
        }
    }
}

#[test]
fn down_after_two_lines_past_and_back_after_a_minute_of_room() {
    let gb = |g: f64| (g * 1024.0 * 1024.0 * 1024.0) as u64;
    let mut s = State { over: 0, stepped: None };
    let t0 = Instant::now();
    assert_eq!(decide(gb(7.3), gb(6.9), &mut s, t0), Step::Stay);
    assert_eq!(decide(gb(7.0), gb(6.9), &mut s, t0), Step::Stay); // within 128 MB: resets
    assert_eq!(decide(gb(7.3), gb(6.9), &mut s, t0), Step::Stay);
    assert_eq!(decide(gb(7.3), gb(6.9), &mut s, t0), Step::Down);
    s.stepped = Some((1, None));
    assert_eq!(decide(gb(6.5), gb(6.9), &mut s, t0), Step::Stay); // 400 MB of room: not enough
    assert_eq!(decide(gb(6.0), gb(6.9), &mut s, t0), Step::Stay);
    assert_eq!(decide(gb(6.0), gb(6.9), &mut s, t0 + Duration::from_secs(30)), Step::Stay);
    assert_eq!(decide(gb(6.0), gb(6.9), &mut s, t0 + Duration::from_secs(61)), Step::Back);
}
