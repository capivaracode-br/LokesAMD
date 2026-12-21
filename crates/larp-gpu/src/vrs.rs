//! Lokes VRS: variable rate shading by what the eye would not see.
//!
//! At each of the title's upscaler dispatches (`crate::fsr::dispatch`), a compute pass (`crate::mvfg::vrs_map`)
//! reads the title's picture before the upscaler and its motion vectors and writes a shading rate image, one texel
//! per tile of the render size: 2x2 where the tile's colours are all but even or what is in it moves fast, 1x1
//! everywhere else. The title's draws of the next frame into targets of the render size take it
//! (`crate::draw`, at each change of targets): their pixel shaders run once per 2x2 pixels in those tiles. Depth,
//! coverage and every other pass (shadows, cube maps, the interface at the output size) are as they were. Programs that
//! cut their own pixels out (hair, leaves, fences, dithered fades) always run once per pixel ([`covering`]).
//!
//! RDNA 2 and later and Turing and later have the shading rate image (tier 2). Off unless `LARP_VRS` asks
//! (`on`, `forte`: thresholds twice as wide), or the F10 menu turns it on while playing ([`ask`]).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

/// The thresholds' scale (1 on, 2 forte), 0 off: the F10 menu's choice ([`ask`]) once it made one, else
/// `LARP_VRS` as the launch set it.
fn strength() -> f32 {
    base().max(f32::from_bits(BOOST.load(Relaxed)))
}

/// The strength the player chose, without the Modo Turbo's.
fn base() -> f32 {
    let asked = LIVE.load(Relaxed);
    if asked != NONE {
        return f32::from_bits(asked);
    }
    static STRENGTH: OnceLock<f32> = OnceLock::new();
    *STRENGTH.get_or_init(|| started(std::env::var("LARP_VRS").ok().as_deref()))
}

/// The Modo Turbo's floor under the strength (`crate::turbo`), as f32 bits: 0 none.
static BOOST: AtomicU32 = AtomicU32::new(0);

/// The Modo Turbo (`crate::turbo`): the strength is at least `floor` (0 none, 1 on, 2 forte) from the next
/// frame, over the player's own choice; 0 gives the player's back.
pub(crate) fn boost(floor: f32) {
    let floor = floor.clamp(0.0, 2.0);
    if BOOST.swap(floor.to_bits(), Relaxed) != floor.to_bits() {
        tracing::info!(floor, strength = strength(), "Lokes VRS: floor set by the Modo Turbo");
    }
    if strength() <= 0.0 {
        READY.store(false, Relaxed);
    }
}

/// Whether the card can take the map at all (tier 2), for the Modo Turbo's line.
pub(crate) fn can() -> bool {
    tile().is_some()
}

/// `LARP_VRS`'s value as a strength.
fn started(asked: Option<&str>) -> f32 {
    match asked.map(str::trim) {
        Some("on") | Some("1") => 1.0,
        Some("forte") | Some("2") => 2.0,
        _ => 0.0,
    }
}

/// The F10 menu's choice, as f32 bits; [`NONE`] before it made one.
static LIVE: AtomicU32 = AtomicU32::new(NONE);
const NONE: u32 = u32::MAX;

/// The F10 menu (`larp_hle` settings, Lokes VRS): 0 off, 1 on, 2 forte, from the next frame; `None` gives the
/// launch's back. Turned off, the map is no longer made and the draws go back to full rate at their next change
/// of targets.
pub fn ask(asked: Option<f32>) {
    let bits = asked.map_or(NONE, |s| s.clamp(0.0, 2.0).to_bits());
    if LIVE.swap(bits, Relaxed) != bits {
        tracing::info!(strength = strength(), "Lokes VRS: set by the F10 menu");
    }
    if strength() <= 0.0 {
        READY.store(false, Relaxed);
    }
}

/// The menu's line for Lokes VRS.
pub fn status() -> String {
    match (strength(), tile()) {
        (s, _) if s <= 0.0 => "off".to_owned(),
        (_, None) => "the card has no tier 2 variable rate shading".to_owned(),
        (s, Some(t)) => format!("{} (tiles of {t} pixels){}", if s >= 2.0 { "forte" } else { "on" }, if READY.load(Relaxed) { "" } else { ", waiting for the upscaler" }),
    }
}

/// The card's tile size when it has tier 2 shading rate images, else `None`.
fn tile() -> Option<u32> {
    static TILE: OnceLock<Option<u32>> = OnceLock::new();
    *TILE.get_or_init(|| {
        let host = crate::host::host()?;
        let mut o = D3D12_FEATURE_DATA_D3D12_OPTIONS6::default();
        // SAFETY: the structure of that feature, of its size.
        let asked = unsafe {
            host.device.CheckFeatureSupport(
                D3D12_FEATURE_D3D12_OPTIONS6,
                (&mut o as *mut D3D12_FEATURE_DATA_D3D12_OPTIONS6).cast(),
                std::mem::size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS6>() as u32,
            )
        };
        let tile = (asked.is_ok() && o.VariableShadingRateTier.0 >= D3D12_VARIABLE_SHADING_RATE_TIER_2.0)
            .then_some(o.ShadingRateImageTileSize)
            .filter(|t| matches!(t, 8 | 16 | 32));
        match tile {
            Some(t) => tracing::info!(tile = t, strength = strength(), "Lokes VRS: shading rate image by contrast and motion (LARP_VRS)"),
            None => tracing::warn!("Lokes VRS: asked for, but the card has no tier 2 variable rate shading; off"),
        }
        tile
    })
}

/// The shading rate image and the render size it was made for.
struct Image {
    rates: ID3D12Resource,
    render: [u32; 2],
    tile: u32,
}
static IMAGE: Mutex<Option<Image>> = Mutex::new(None);
/// A map was written for the render size in [`IMAGE`] (the draws take it from the next frame).
static READY: AtomicBool = AtomicBool::new(false);
/// The render size of the map, packed, for [`apply`] without the lock.
static RENDER: AtomicU64 = AtomicU64::new(0);

/// At the title's upscaler dispatch, recorded behind it on `list`: the next frame's map from `picture` and `vectors`
/// (in the state of a shader's read outside the pixel stage). Nothing when off.
pub(crate) fn dispatched(
    list: &ID3D12GraphicsCommandList,
    picture: &ID3D12Resource,
    vectors: &ID3D12Resource,
    render: [u32; 2],
    vectors_scale: [f32; 2],
    vectors_at_output: bool,
    upscale: [u32; 2],
) {
    // Off (the launch's, or the menu's since): no map, the draws at full rate.
    if strength() <= 0.0 {
        READY.store(false, Relaxed);
        return;
    }
    let Some(tile) = tile() else { return };
    if render[0] == 0 || render[1] == 0 {
        return;
    }
    let mut held = IMAGE.lock().unwrap_or_else(|e| e.into_inner());
    if held.as_ref().is_none_or(|i| i.render != render || i.tile != tile) {
        READY.store(false, Relaxed);
        let size = [render[0].div_ceil(tile), render[1].div_ceil(tile)];
        let Some(rates) = make(size) else { return };
        *held = Some(Image { rates, render, tile });
    }
    let Some(image) = held.as_ref() else { return };
    let vectors_size = if vectors_at_output { upscale } else { render };
    let barrier = |from, to| crate::host::transition(&image.rates, from, to);
    // SAFETY: an open list; the image lives for the run.
    unsafe { list.ResourceBarrier(&[barrier(D3D12_RESOURCE_STATE_SHADING_RATE_SOURCE, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)]) };
    let made = crate::mvfg::vrs_map(list, picture, vectors, &image.rates, render, vectors_size, vectors_scale, tile, strength());
    // SAFETY: as above.
    unsafe { list.ResourceBarrier(&[barrier(D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_SHADING_RATE_SOURCE)]) };
    match made {
        Ok(()) => {
            RENDER.store(u64::from(render[0]) << 32 | u64::from(render[1]), Relaxed);
            READY.store(true, Relaxed);
        }
        Err(why) => {
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Relaxed) {
                tracing::warn!("Lokes VRS: no map ({why}); draws stay at full rate");
            }
        }
    }
}

/// The image, in the state the draws read it in.
fn make(size: [u32; 2]) -> Option<ID3D12Resource> {
    let host = crate::host::host()?;
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(size[0]),
        Height: size[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_R8_UINT,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation.
    let result = unsafe {
        host.device.CreateCommittedResource(
            &heap,
            D3D12_HEAP_FLAG_NONE,
            &desc,
            D3D12_RESOURCE_STATE_SHADING_RATE_SOURCE,
            None,
            &mut made,
        )
    };
    if let Err(e) = result {
        tracing::warn!(error = ?e, "Lokes VRS: no shading rate image");
    }
    made
}

/// A map is being made (the draws look at their targets' size).
#[inline]
pub(crate) fn wanted() -> bool {
    READY.load(Relaxed)
}

/// At a change of the title's targets on `list`: the map where the first target (`width` x `height`) is of the
/// render size (within 16 pixels, the title's alignment), else full rate.
pub(crate) fn apply(list: &ID3D12GraphicsCommandList, width: u64, height: u32) {
    if !READY.load(Relaxed) {
        return;
    }
    let render = RENDER.load(Relaxed);
    let (rw, rh) = ((render >> 32) as u64, (render & 0xFFFF_FFFF) as u32);
    let at_render = width >= rw && width <= rw + 16 && height >= rh && height <= rh + 16;
    let Ok(list5) = list.cast::<ID3D12GraphicsCommandList5>() else { return };
    let held = IMAGE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(image) = held.as_ref() else { return };
    // SAFETY: an open list; the image lives for the run, in the state these read it in.
    unsafe {
        if at_render {
            let combiners = [D3D12_SHADING_RATE_COMBINER_PASSTHROUGH, D3D12_SHADING_RATE_COMBINER_OVERRIDE];
            list5.RSSetShadingRate(D3D12_SHADING_RATE_1X1, Some(combiners.as_ptr()));
            list5.RSSetShadingRateImage(&image.rates);
        } else {
            list5.RSSetShadingRateImage(None::<&ID3D12Resource>);
            list5.RSSetShadingRate(D3D12_SHADING_RATE_1X1, None);
        }
    }
}

/// Between two draws into the same targets: the map set aside (`full`: every pixel of the next draws its own) for a
/// pipeline whose pixel program kills pixels or exports what it covers, or taken again. Such a program run once for
/// 2x2 pixels keeps or drops the four together: a character's dark hair, all but even in brightness and so in coarse
/// tiles, went see-through and blurred (RX 7600, forte). Where no map is set, both are full rate.
pub(crate) fn covering(list: &ID3D12GraphicsCommandList, full: bool) {
    let Ok(list5) = list.cast::<ID3D12GraphicsCommandList5>() else { return };
    let image = if full { D3D12_SHADING_RATE_COMBINER_PASSTHROUGH } else { D3D12_SHADING_RATE_COMBINER_OVERRIDE };
    let combiners = [D3D12_SHADING_RATE_COMBINER_PASSTHROUGH, image];
    // SAFETY: an open list of a card with the map (asked while one is made), two combiners read during the call.
    unsafe { list5.RSSetShadingRate(D3D12_SHADING_RATE_1X1, Some(combiners.as_ptr())) };
}

/// Before the layer's own work on a title list (its upscaler, its interface): full rate.
pub(crate) fn full_rate(list: &ID3D12GraphicsCommandList) {
    if !READY.load(Relaxed) {
        return;
    }
    let Ok(list5) = list.cast::<ID3D12GraphicsCommandList5>() else { return };
    // SAFETY: an open list.
    unsafe {
        list5.RSSetShadingRateImage(None::<&ID3D12Resource>);
        list5.RSSetShadingRate(D3D12_SHADING_RATE_1X1, None);
    }
}
