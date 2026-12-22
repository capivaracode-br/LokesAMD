//! Compiles D3D12 Memory Allocator and the layer's two C functions over it (`d3d12ma/`), for
//! `src/texheap.rs`. Only a Windows target has D3D12. And names the code a pipeline's description follows from,
//! for `src/pipeline/manifest.rs` ([`pipeline_code`]).

use std::path::{Path, PathBuf};

/// Files and folders of `src/` that no pipeline's description follows from: frame generation, the panels, pacing,
/// memory budgets, measurements. All others count, a new file too.
const APART: [&str; 32] = [
    "aftermath.rs", "antilag.rs", "capture.rs", "cardzones.rs", "copystat.rs", "dlssfg.rs", "drs.rs", "frame.rs",
    "framewaits.rs", "fsrfg.rs", "hitch.rs", "hud_layout.rs", "lokes.rs", "loopreport.rs", "mfg.rs", "mvfg.hlsl",
    "mvfg.rs", "nis", "output_mode.rs", "overlay", "overlay.rs", "perf_flags.rs", "pix", "presentq.rs", "pressao.rs",
    "reflex.rs", "sharpen.rs", "slfg", "slfg.rs", "submitzones.rs", "tdr.rs", "turbo.rs",
];

/// The files under `at`, but those of `apart` directly in it.
fn files(at: &Path, apart: &[&str], out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(at) else { return };
    for path in entries.flatten().map(|e| e.path()) {
        if path.file_name().and_then(|n| n.to_str()).is_some_and(|n| apart.contains(&n)) {
            continue;
        }
        if path.is_dir() { files(&path, &[], out) } else { out.push(path) }
    }
}

/// A hash of the translator's code, this crate's less [`APART`], and the dependencies' versions.
fn pipeline_code() -> String {
    let mut all = Vec::new();
    files(Path::new("src"), &APART, &mut all);
    files(Path::new("../larp-shader/src"), &[], &mut all);
    all.push("../../Cargo.lock".into());
    all.sort();
    // FNV-1a, two of them from different starts.
    let mut hash = [0xcbf2_9ce4_8422_2325_u64, 0x6c62_272e_07bb_0142];
    for path in all {
        let name = path.to_string_lossy().replace('\\', "/");
        let text = std::fs::read(&path).unwrap_or_default();
        // The same code whatever its line ends.
        for b in name.bytes().chain([0]).chain(text.into_iter().filter(|b| *b != b'\r')).chain([0]) {
            for h in &mut hash {
                *h = (*h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3).rotate_left(5);
            }
        }
    }
    format!("{:016x}{:016x}", hash[0], hash[1])
}

fn main() {
    println!("cargo:rerun-if-changed=d3d12ma");
    for at in ["src", "../larp-shader/src", "../../Cargo.lock"] {
        println!("cargo:rerun-if-changed={at}");
    }
    println!("cargo:rustc-env=LARP_PIPELINE_CODE={}", pipeline_code());
    // Lokes: the build's commit for the performance panel's foot (`src/lokes.rs`), where the source is a git
    // checkout; a downloaded folder has none and the foot says the version alone.
    if let Ok(out) = std::process::Command::new("git").args(["rev-parse", "--short", "HEAD"]).output() {
        let commit = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if out.status.success() && !commit.is_empty() {
            println!("cargo:rustc-env=LOKES_COMMIT={commit}");
        }
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .include("d3d12ma")
        .file("d3d12ma/D3D12MemAlloc.cpp")
        .file("d3d12ma/shim.cpp")
        .warnings(false)
        .compile("larp_d3d12ma");
}
