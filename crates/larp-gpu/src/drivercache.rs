//! NVIDIA's driver maps its shader cache file into the process at its first compilation. With every
//! pipeline of the loading taken from our cache on disk nothing is compiled there, and the first new
//! pipeline in the world pays the mapping (seconds, on a cache of some GB): a hitch while playing.
//!
//! From Clancy 1.9.9 (36fe69f, `CLANCY_DRIVER_CACHE_WARM`), as `LARP_DRIVER_CACHE_WARM` (on for an
//! NVIDIA card on Windows; `0` off, `1` on for any card): at the end of the title's render phases a
//! thread of ours has the driver compile one small compute pipeline, never used, whose code differs at
//! each start so that it is never in the cache. The mapping is paid on the loading screen. Nothing
//! waits for the thread. Clancy first measures the mapped views; here the probe is made each time,
//! once a run, which costs the same few milliseconds when the cache was mapped already.

use std::sync::OnceLock;

/// Whether to warm the driver's cache, for `LARP_DRIVER_CACHE_WARM`'s value (`asked`), the card and
/// Wine: `1` (also `on`, `true`, `yes`) on, `0` (also `off`, `false`, `no`) off; unset or anything
/// else, on for an NVIDIA card on Windows.
fn decide_warm(asked: Option<&str>, nvidia: bool, wine: bool) -> bool {
    match asked.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("1" | "on" | "true" | "yes") => true,
        Some("0" | "off" | "false" | "no") => false,
        _ => nvidia && !wine,
    }
}

/// From the end of the title's render phases (`crate::pipeline::wait_until_all_made`), once a run.
pub(crate) fn warm_after_phases() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        let Some(host) = crate::host::host_if_initialized() else { return };
        let asked = std::env::var("LARP_DRIVER_CACHE_WARM").ok();
        let on = decide_warm(asked.as_deref(), host.is_nvidia(), crate::host::on_wine());
        tracing::info!(on, "pipelines: the driver's shader cache is mapped at the end of the loading (LARP_DRIVER_CACHE_WARM)");
        if !on {
            return;
        }
        let spawned = std::thread::Builder::new().name("larp-driver-cache-warm".into()).spawn(|| {
            let began = std::time::Instant::now();
            let made = compile_probe();
            tracing::info!(
                made = made.is_ok(),
                error = made.err().map(|e| e.to_string()),
                ms = began.elapsed().as_millis() as u64,
                "pipelines: the driver's shader cache mapped by a pipeline of ours"
            );
        });
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "pipelines: the driver cache's warming thread did not start");
        }
    });
}

/// The source of [`compile_probe`]'s shader: it writes `literal` to its buffer, so the compiler keeps
/// it and each start's code is its own.
fn probe_source(literal: u32) -> String {
    format!("RWByteAddressBuffer u : register(u0); [numthreads(1, 1, 1)] void main() {{ u.Store(0, {literal}u); }}")
}

/// Makes and drops a compute pipeline whose code is new at each start (the milliseconds of the clock).
fn compile_probe() -> windows::core::Result<()> {
    use windows::Win32::Graphics::Direct3D12::{
        D3D12_COMPUTE_PIPELINE_STATE_DESC, D3D12_ROOT_PARAMETER_TYPE_UAV, D3D12_SHADER_BYTECODE, ID3D12PipelineState,
    };
    use windows::core::s;
    let device = &crate::host::host_if_initialized().ok_or_else(windows::core::Error::empty)?.device;
    let literal = std::time::UNIX_EPOCH.elapsed().unwrap_or_default().as_millis() as u32;
    let code = crate::host::compile(&probe_source(literal), s!("main"), s!("cs_5_1"))?;
    let params = [crate::host::root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_UAV, 0)];
    let root = crate::host::root_signature_from_params(device, &params)?;
    let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
        // SAFETY: a borrowed pointer the description never releases; `root` outlives the call.
        pRootSignature: unsafe { std::mem::transmute_copy(&root) },
        CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
        ..Default::default()
    };
    // SAFETY: the description points at live data.
    unsafe { device.CreateComputePipelineState::<ID3D12PipelineState>(&desc) }.map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warming_is_on_for_nvidia_on_windows_unless_asked() {
        assert!(decide_warm(None, true, false));
        assert!(!decide_warm(None, true, true));
        assert!(!decide_warm(None, false, false));
        assert!(!decide_warm(Some("auto"), false, false));
        assert!(decide_warm(Some(" ON "), false, true));
        assert!(!decide_warm(Some("0"), true, false));
        assert!(!decide_warm(Some("no"), true, false));
        assert_ne!(probe_source(1), probe_source(2));
    }
}
