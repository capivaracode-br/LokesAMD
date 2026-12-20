//! Lokes: the present queue (`LARP_PRESENT_QUEUE`). A direct queue of the layer's own, at high priority,
//! that the swap chain is made on, so that what shows a picture does not wait behind the title's next
//! frame on the graphics queue.
//!
//! Why: with frame generation the pictures between two of the title's frames are shown by
//! [`crate::dlssfg`]'s pacer at even steps of the frame time. Each is a small list (the picture into the
//! swap chain's buffer, the planes over it) and a present; on the graphics queue they wait behind
//! whatever the title has sent of its next frame, which on an RX 7600 at 4x was some 50 ms of work:
//! of three generated pictures the last two came after the title's next frame and were left out (23 to
//! 37 every 5 s), and 4x showed 44 pictures a second for 17 of the title's frames.
//!
//! On this queue they run as soon as what they read is made: the generation (graphics queue, behind the
//! title's frame it follows) is waited for by value ([`wait`]), not everything sent since. A queue of
//! high priority is given the card's time first between the graphics queue's work (Windows' scheduler
//! and the AMD and NVIDIA drivers preempt at least between lists).
//!
//! The swap chain made on it changes the title's own present too: the copy into the buffer stays on the
//! graphics queue, and this queue waits for it ([`after_graphics`]) before the present, which is what
//! the present on the graphics queue did by its order. Resizes wait for this queue too ([`idle`]).
//!
//! Off unless asked (`1`): on an RX 7600 (24.x driver, hardware scheduling on) the card was removed at the
//! first present with it (0x887A002B, a resource used without the access it needs), so it waits for a run
//! with LARP_D3D12_DRED=1 to say what. `auto` is the earlier rule: on where frame generation is asked for at
//! the start (`LARP_FRAME_GENERATION` 2x to 6x, or 1 to 5), not with Streamline (its swap chain is its
//! proxy's, on its queue) and not on Wine. Off: the swap chain on the graphics queue, as always.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::*;

struct Queue {
    queue: ID3D12CommandQueue,
    /// Signalled on the graphics queue, waited for here: the title's copies before its present.
    sync: ID3D12Fence,
    synced: AtomicU64,
    /// Signalled here: what [`idle`] waits for.
    done: ID3D12Fence,
    sent: AtomicU64,
}

// SAFETY: free-threaded D3D12 objects and atomics.
unsafe impl Send for Queue {}
unsafe impl Sync for Queue {}

static QUEUE: OnceLock<Option<Queue>> = OnceLock::new();
/// The swap chain was made on [`QUEUE`].
static BOUND: AtomicBool = AtomicBool::new(false);

/// Whether the present queue is wanted, for `LARP_PRESENT_QUEUE` (`asked`), `LARP_FRAME_GENERATION`
/// (`generation`), Streamline's frame generation and Wine.
fn decide(asked: Option<&str>, generation: Option<&str>, streamline: bool, wine: bool) -> bool {
    match asked.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("1" | "on" | "true" | "yes") => true,
        Some("auto") => !streamline && !wine && generation.is_some_and(asks_frames),
        _ => false,
    }
}

/// `LARP_FRAME_GENERATION` asks for generated frames: 2x to 6x, or a count 1 to 5.
fn asks_frames(value: &str) -> bool {
    let v = value.trim().to_ascii_lowercase();
    match v.strip_suffix('x') {
        Some(n) => n.parse::<u32>().is_ok_and(|n| (2..=6).contains(&n)),
        None => v.parse::<u32>().is_ok_and(|n| (1..=5).contains(&n)),
    }
}

/// The present queue to make the swap chain on, made at the first ask; `None` when it is not wanted
/// or could not be made.
pub(crate) fn for_swap_chain(device: &ID3D12Device, streamline: bool) -> Option<ID3D12CommandQueue> {
    let q = QUEUE.get_or_init(|| {
        let asked = std::env::var("LARP_PRESENT_QUEUE").ok();
        let generation = std::env::var("LARP_FRAME_GENERATION").ok();
        let on = decide(asked.as_deref(), generation.as_deref(), streamline, crate::host::on_wine());
        tracing::info!(on, "present queue: the swap chain on a direct queue of high priority of its own (LARP_PRESENT_QUEUE)");
        if !on {
            return None;
        }
        // SAFETY: plain object creation.
        let made = unsafe {
            (|| -> windows::core::Result<Queue> {
                let desc = |priority: D3D12_COMMAND_QUEUE_PRIORITY| D3D12_COMMAND_QUEUE_DESC {
                    Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
                    Priority: priority.0,
                    ..Default::default()
                };
                let queue = device
                    .CreateCommandQueue::<ID3D12CommandQueue>(&desc(D3D12_COMMAND_QUEUE_PRIORITY_HIGH))
                    .or_else(|_| device.CreateCommandQueue::<ID3D12CommandQueue>(&desc(D3D12_COMMAND_QUEUE_PRIORITY_NORMAL)))?;
                Ok(Queue {
                    queue,
                    sync: device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?,
                    synced: AtomicU64::new(0),
                    done: device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?,
                    sent: AtomicU64::new(0),
                })
            })()
        };
        match made {
            Ok(q) => Some(q),
            Err(e) => {
                tracing::warn!(error = %e, "present queue: not made; the swap chain on the graphics queue");
                None
            }
        }
    });
    q.as_ref().map(|q| q.queue.clone())
}

/// The swap chain was made on the present queue (`true`) or not.
pub(crate) fn bound(on: bool) {
    BOUND.store(on, Relaxed);
    if on {
        tracing::info!("present queue: the swap chain is on it");
    }
}

/// The present queue, while the swap chain is on it.
fn queue() -> Option<&'static Queue> {
    BOUND.load(Relaxed).then(|| QUEUE.get().and_then(Option::as_ref)).flatten()
}

/// Whether presents go through the present queue.
pub(crate) fn on() -> bool {
    queue().is_some()
}

/// Before the title's own present: the present queue waits for what the graphics queue has been sent
/// so far (the copy into the swap chain's buffer). Nothing while the swap chain is on the graphics queue.
pub(crate) fn after_graphics(graphics: &ID3D12CommandQueue) {
    let Some(q) = queue() else { return };
    let n = q.synced.fetch_add(1, Relaxed) + 1;
    // SAFETY: our queues and fence.
    unsafe {
        let _ = graphics.Signal(&q.sync, n);
        let _ = q.queue.Wait(&q.sync, n);
    }
}

/// Runs `list` on the present queue once `fence` (signalled on another queue) reaches `value`, then
/// signals `done` with `done_value`.
pub(crate) fn run(
    list: &ID3D12GraphicsCommandList,
    fence: &ID3D12Fence,
    value: u64,
    done: &ID3D12Fence,
    done_value: u64,
) -> windows::core::Result<()> {
    let q = queue().ok_or_else(windows::core::Error::empty)?;
    // SAFETY: a closed list, our queue and the callers' fences.
    unsafe {
        q.queue.Wait(fence, value)?;
        q.queue.ExecuteCommandLists(&[Some(windows::core::Interface::cast(list)?)]);
        q.queue.Signal(done, done_value)?;
    }
    Ok(())
}

/// Waits (bounded) until everything sent to the present queue has run: before the swap chain's buffers
/// are made again or the swap chain goes.
pub(crate) fn idle() {
    let Some(q) = queue() else { return };
    let n = q.sent.fetch_add(1, Relaxed) + 1;
    // SAFETY: our queue and fence.
    unsafe {
        if q.queue.Signal(&q.done, n).is_err() {
            return;
        }
        let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while q.done.GetCompletedValue() < n && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_micros(200));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_unless_asked_and_auto_with_frame_generation_at_the_start() {
        // Off unless asked, since the removal at the first present on an RX 7600.
        assert!(!decide(None, Some("4x"), false, false));
        assert!(decide(Some("auto"), Some("4x"), false, false));
        assert!(decide(Some("auto"), Some("2x"), false, false));
        assert!(decide(Some("auto"), Some("3"), false, false));
        assert!(!decide(Some("auto"), Some("off"), false, false));
        assert!(!decide(Some("auto"), Some("0"), false, false));
        assert!(!decide(Some("auto"), None, false, false));
        assert!(!decide(Some("auto"), Some("4x"), true, false));
        assert!(!decide(Some("auto"), Some("4x"), false, true));
        assert!(decide(Some("1"), None, false, false));
        assert!(!decide(Some("off"), Some("4x"), false, false));
        assert!(!asks_frames("7x"));
        assert!(!asks_frames("1x"));
    }
}
