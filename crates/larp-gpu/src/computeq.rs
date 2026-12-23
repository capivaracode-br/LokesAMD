//! Lokes: MVFG's frames made on a compute queue of their own (`LARP_MVFG_ASYNC`).
//!
//! On the graphics queue the generation stands between two of the title's frames: 4.2 ms of 37 on an RX 7600 at
//! 4x, with nothing else drawn meanwhile. Its passes are dispatches and copies only, so a compute queue takes them,
//! and the card runs that queue beside the title's next frame, in what the frame's draws leave idle of it.
//!
//! The order, on one fence of [`crate::dlssfg`]'s, whose values only grow: the graphics queue copies the title's
//! picture, depth and motion vectors into ours and signals n; this queue waits for n, generates and signals n + 1; the
//! present queue waits for n + 1 to show; and the graphics queue waits for n + 1 before it writes the same textures
//! for the next frame. A compute queue cannot take a texture to or from the pixel shader's state, which our
//! pictures rest in: the graphics list leaves them as the generation needs them, and the first list that shows one
//! takes them back (`Pictures::working`).
//!
//! On where the pictures are shown from the present queue ([`crate::presentq`]) on an AMD card; `1` asks for it on any
//! other, `0` keeps the generation on the graphics queue. The card's time by what ran (`LARP_CARD_TIMES`) does not
//! count it there.

use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::*;

use crate::host::Host;

struct Queue(ID3D12CommandQueue);
// SAFETY: a free-threaded D3D12 object.
unsafe impl Send for Queue {}
// SAFETY: as above.
unsafe impl Sync for Queue {}

/// `LARP_MVFG_ASYNC` (`asked`), else on an AMD card.
fn wanted(asked: Option<&str>, amd: bool) -> bool {
    match asked.map(str::trim) {
        Some("1" | "on") => true,
        Some("0" | "off") => false,
        _ => amd,
    }
}

/// The queue, made at the first ask; `None` when it is not wanted, could not be made, or the pictures are shown from
/// the graphics queue (which would wait for each generation at once).
fn queue(host: &Host) -> Option<&'static ID3D12CommandQueue> {
    static QUEUE: OnceLock<Option<Queue>> = OnceLock::new();
    if !crate::presentq::on() {
        return None;
    }
    QUEUE
        .get_or_init(|| {
            let on = wanted(std::env::var("LARP_MVFG_ASYNC").ok().as_deref(), host.is_amd());
            tracing::info!(on, "MVFG frame generation: on a compute queue of its own, beside the title's next frame (LARP_MVFG_ASYNC)");
            if !on {
                return None;
            }
            // SAFETY: plain object creation.
            let make = |priority: D3D12_COMMAND_QUEUE_PRIORITY| unsafe {
                host.device.CreateCommandQueue::<ID3D12CommandQueue>(&D3D12_COMMAND_QUEUE_DESC {
                    Type: D3D12_COMMAND_LIST_TYPE_COMPUTE,
                    Priority: priority.0,
                    ..Default::default()
                })
            };
            make(D3D12_COMMAND_QUEUE_PRIORITY_HIGH)
                .or_else(|_| make(D3D12_COMMAND_QUEUE_PRIORITY_NORMAL))
                .inspect_err(|e| tracing::warn!(error = %e, "MVFG frame generation: no compute queue; it stays on the graphics queue"))
                .ok()
                .map(Queue)
        })
        .as_ref()
        .map(|q| &q.0)
}

/// Whether MVFG's frames are made on it.
pub(crate) fn on(host: &Host) -> bool {
    queue(host).is_some()
}

/// Runs `list` (of the compute type) once `fence` reaches `value`, then signals `value + 1`.
pub(crate) fn run(host: &Host, list: &ID3D12GraphicsCommandList, fence: &ID3D12Fence, value: u64) -> windows::core::Result<()> {
    let queue = queue(host).ok_or_else(windows::core::Error::empty)?;
    // SAFETY: a closed list, our queue and the caller's fence.
    unsafe {
        queue.Wait(fence, value)?;
        queue.ExecuteCommandLists(&[Some(windows::core::Interface::cast(list)?)]);
        queue.Signal(fence, value + 1)
    }
}

#[test]
fn on_amd_cards_unless_asked_otherwise() {
    assert!(wanted(None, true));
    assert!(!wanted(None, false));
    assert!(wanted(Some(" 1 "), false));
    assert!(!wanted(Some("off"), true));
}
