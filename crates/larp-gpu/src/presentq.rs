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
//! The swap chain made on it changes the title's own present too. Its buffers are written only on this
//! queue: on an RX 7600 the card was removed (0x887A002B, a resource used without the access it needs) at
//! the first present when the title's copy wrote the buffer on the graphics queue, as FSR's and DLSS's own
//! frame generation never do (the title draws into a proxy there). So the title's copy goes into a texture
//! of ours, the stage ([`stage`]), on the graphics queue; this queue waits for it ([`after_graphics`]) and
//! copies the stage into the swap chain's buffer ([`present_stage`]) before the present; the graphics queue
//! waits for that copy before it writes the stage again ([`before_graphics`]). Resizes wait for this queue
//! too ([`idle`]).
//!
//! On (`auto`, unset) where frame generation is asked for at the start (`LARP_FRAME_GENERATION` 2x to
//! 10x, or 1 to 10), not with Streamline (its swap chain is its proxy's, on its queue) and not on Wine;
//! `1` on whatever is asked, `0` off. Off: the swap chain on the graphics queue, as always.

use std::sync::{Mutex, OnceLock};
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
        Some("0" | "off" | "false" | "no") => false,
        _ => !streamline && !wine && generation.is_some_and(asks_frames),
    }
}

/// `LARP_FRAME_GENERATION` asks for generated frames: 2x to 10x, or a number 1 to 10.
fn asks_frames(value: &str) -> bool {
    let v = value.trim().to_ascii_lowercase();
    match v.strip_suffix('x') {
        Some(n) => n.parse::<u32>().is_ok_and(|n| (2..=10).contains(&n)),
        None => v.parse::<u32>().is_ok_and(|n| (1..=10).contains(&n)),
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

/// The stage: the texture the title's present copies into while the swap chain is on this queue.
struct Stage {
    texture: ID3D12Resource,
    width: u64,
    height: u32,
    format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT,
}
// SAFETY: a free-threaded D3D12 object.
unsafe impl Send for Stage {}

static STAGE: Mutex<Option<Stage>> = Mutex::new(None);
/// Stages of sizes before, kept (a resize may still have work on them in the air; they are few).
static OLD_STAGES: Mutex<Vec<Stage>> = Mutex::new(Vec::new());
/// [`Queue::done`]'s value behind the last copy of the stage into a buffer.
static COPIED: AtomicU64 = AtomicU64::new(0);

/// A list of this queue's and the value of [`Queue::done`] behind its last run.
struct CopyList {
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    ran: u64,
}
// SAFETY: free-threaded D3D12 objects, used under the lock.
unsafe impl Send for CopyList {}
static COPY_LISTS: Mutex<Vec<CopyList>> = Mutex::new(Vec::new());

/// The stage for the swap chain's buffer `back` (its size and format), made at the first ask and again
/// for another size; `None` while the swap chain is on the graphics queue, or if it could not be made
/// (then the copy writes the buffer, as before).
pub(crate) fn stage(device: &ID3D12Device, back: &ID3D12Resource) -> Option<ID3D12Resource> {
    queue()?;
    // SAFETY: a live resource.
    let desc = unsafe { back.GetDesc() };
    let mut held = STAGE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = held.as_ref().filter(|s| (s.width, s.height, s.format) == (desc.Width, desc.Height, desc.Format)) {
        return Some(s.texture.clone());
    }
    let mut made_desc = desc;
    made_desc.Alignment = 0;
    made_desc.Flags = D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET;
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation of a resource.
    let result = unsafe {
        device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &made_desc, D3D12_RESOURCE_STATE_COMMON, None, &mut made)
    };
    let Some(texture) = result.ok().and(made) else {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::warn!("present queue: no stage for the title's present; its copy writes the swap chain's buffer");
        }
        return None;
    };
    tracing::info!(
        width = desc.Width,
        height = desc.Height,
        format = desc.Format.0,
        "present queue: the title's present copies into a stage, put into the swap chain's buffer on this queue"
    );
    if let Some(old) = held.replace(Stage { texture: texture.clone(), width: desc.Width, height: desc.Height, format: desc.Format }) {
        let mut olds = OLD_STAGES.lock().unwrap_or_else(|e| e.into_inner());
        olds.push(old);
        if olds.len() > 4 {
            olds.remove(0);
        }
    }
    Some(texture)
}

/// Before the title's copy into the stage on the graphics queue: the graphics queue waits until this
/// queue has copied the stage out the last time.
pub(crate) fn before_graphics(graphics: &ID3D12CommandQueue) {
    let Some(q) = queue() else { return };
    let copied = COPIED.load(Relaxed);
    if copied > 0 {
        // SAFETY: our queues and fence.
        let _ = unsafe { graphics.Wait(&q.done, copied) };
    }
}

/// After [`after_graphics`], before the present: the stage copied into `back`, the swap chain's current
/// buffer, on this queue. Both are in the present (common) state before and after.
pub(crate) fn present_stage(device: &ID3D12Device, stage: &ID3D12Resource, back: &ID3D12Resource) -> windows::core::Result<()> {
    let q = queue().ok_or_else(windows::core::Error::empty)?;
    // SAFETY: our fence.
    let finished = unsafe { q.done.GetCompletedValue() };
    let mut lists = COPY_LISTS.lock().unwrap_or_else(|e| e.into_inner());
    let index = match lists.iter().position(|l| l.ran <= finished) {
        Some(i) => i,
        None => {
            // SAFETY: plain object creation.
            let made = unsafe {
                let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
                let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
                list.Close()?;
                CopyList { allocator, list, ran: 0 }
            };
            lists.push(made);
            lists.len() - 1
        }
    };
    let own = &mut lists[index];
    let n = q.sent.fetch_add(1, Relaxed) + 1;
    let t = crate::host::transition;
    // SAFETY: the list's last run finished; live resources in the states named; our queue and fence.
    unsafe {
        own.allocator.Reset()?;
        own.list.Reset(&own.allocator, None)?;
        own.list.ResourceBarrier(&[
            t(stage, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_SOURCE),
            t(back, D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_COPY_DEST),
        ]);
        own.list.CopyResource(back, stage);
        own.list.ResourceBarrier(&[
            t(stage, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COMMON),
            t(back, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PRESENT),
        ]);
        own.list.Close()?;
        q.queue.ExecuteCommandLists(&[Some(windows::core::Interface::cast(&own.list)?)]);
        q.queue.Signal(&q.done, n)?;
    }
    own.ran = n;
    COPIED.store(n, Relaxed);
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
    fn on_with_frame_generation_at_the_start_unless_asked_otherwise() {
        assert!(decide(None, Some("4x"), false, false));
        assert!(!decide(Some("0"), Some("4x"), false, false));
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
        assert!(asks_frames("10x"));
        assert!(!asks_frames("11x"));
        assert!(!asks_frames("1x"));
    }
}
