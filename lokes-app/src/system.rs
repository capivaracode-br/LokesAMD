//! What the app finds out in the background: this PC's card, its memory and its cores (for the recommended
//! settings), and the newest Lokes release on GitHub (for the update notice). Both run once at start on a
//! thread of their own, through PowerShell, so the app needs no crate for the registry, WMI or HTTPS.

use std::process::Command;
use std::sync::{Arc, Mutex};

/// The releases page and the API behind it.
pub const RELEASES: &str = "https://github.com/luispauloi72d-ai/LokesAMD/releases";
const LATEST: &str = "https://api.github.com/repos/luispauloi72d-ai/LokesAMD/releases/latest";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pc {
    /// The card's name as the driver gives it, the one with the most memory.
    pub gpu: String,
    /// Its own memory, MB.
    pub vram_mb: u64,
    pub ram_gb: u64,
    pub threads: usize,
}

impl Pc {
    pub fn vendor(&self) -> Vendor {
        let g = self.gpu.to_ascii_lowercase();
        if g.contains("radeon") || g.contains("amd") {
            Vendor::Amd
        } else if g.contains("nvidia") || g.contains("geforce") || g.contains("rtx") {
            Vendor::Nvidia
        } else if g.contains("intel") || g.contains("arc") {
            Vendor::Intel
        } else {
            Vendor::Other
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Vendor {
    Amd,
    Nvidia,
    Intel,
    Other,
}

/// What the background threads found, once they have.
#[derive(Default)]
pub struct Found {
    pub pc: Option<Pc>,
    /// The newest release's tag, when it is newer than this app.
    pub update: Option<String>,
    /// That release's zip, for the update in one click.
    pub update_zip: Option<String>,
}

pub type Shared = Arc<Mutex<Found>>;

/// A PowerShell command's output, with no window of its own.
fn powershell(script: &str) -> Option<String> {
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The cards' names and memory from the display adapters' registry keys (qwMemorySize is the card's own
/// memory, right past 4 GB, unlike WMI's AdapterRAM), and the RAM. Lines: `gpu|name|bytes`, `ram|bytes`.
const PC_SCRIPT: &str = r#"
$k = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0*'
Get-ItemProperty $k -ErrorAction SilentlyContinue | ForEach-Object {
  $m = $_.'HardwareInformation.qwMemorySize'
  if ($m) { "gpu|$($_.DriverDesc)|$m" }
}
"ram|$((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory)"
"#;

/// Reads the PC script's lines.
pub fn parse_pc(text: &str, threads: usize) -> Option<Pc> {
    let mut pc = Pc { threads, ..Pc::default() };
    for line in text.lines() {
        let parts: Vec<&str> = line.trim().split('|').collect();
        match parts.as_slice() {
            ["gpu", name, bytes] => {
                let mb = bytes.trim().parse::<u64>().unwrap_or(0) / (1024 * 1024);
                if mb > pc.vram_mb {
                    pc.vram_mb = mb;
                    pc.gpu = name.trim().to_owned();
                }
            }
            ["ram", bytes] => pc.ram_gb = (bytes.trim().parse::<u64>().unwrap_or(0) as f64 / (1u64 << 30) as f64).round() as u64,
            _ => {}
        }
    }
    (pc.vram_mb > 0).then_some(pc)
}

/// A tag's numbers: "v1.2.10" → [1, 2, 10].
fn numbers(tag: &str) -> Vec<u64> {
    tag.trim().trim_start_matches(['v', 'V']).split(['.', '-']).map_while(|p| p.parse().ok()).collect()
}

/// Whether `latest` is a newer version than `current`.
pub fn newer(latest: &str, current: &str) -> bool {
    let (a, b) = (numbers(latest), numbers(current));
    !a.is_empty() && a > b
}

/// Starts both lookups; their results land in the returned value, and `wake` repaints the app.
pub fn start(wake: impl Fn() + Send + Clone + 'static) -> Shared {
    let shared: Shared = Arc::default();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    {
        let shared = shared.clone();
        let wake = wake.clone();
        std::thread::spawn(move || {
            if let Some(pc) = powershell(PC_SCRIPT).and_then(|t| parse_pc(&t, threads)) {
                shared.lock().unwrap().pc = Some(pc);
                wake();
            }
        });
    }
    {
        let shared = shared.clone();
        std::thread::spawn(move || {
            // Two lines: the tag, and the first .zip among the release's files.
            let script = format!(
                "$ProgressPreference='SilentlyContinue'; $r = Invoke-RestMethod -TimeoutSec 8 '{LATEST}'; $r.tag_name; \
                 ($r.assets | Where-Object {{ $_.name -like '*.zip' }} | Select-Object -First 1).browser_download_url"
            );
            if let Some(out) = powershell(&script) {
                let mut lines = out.lines().map(str::trim).filter(|l| !l.is_empty());
                let tag = lines.next().unwrap_or_default().to_owned();
                let zip = lines.next().filter(|u| u.starts_with("https://github.com/")).map(str::to_owned);
                if newer(&tag, env!("CARGO_PKG_VERSION")) {
                    let mut found = shared.lock().unwrap();
                    found.update = Some(tag);
                    found.update_zip = zip;
                    drop(found);
                    wake();
                }
            }
        });
    }
    shared
}

/// The settings Lokes recommends for a PC, and why.
#[derive(Debug, PartialEq)]
pub struct Recommended {
    pub series_s: bool,
    /// The preset's name (options::PRESETS).
    pub preset: &'static str,
    /// Values on top of the preset's.
    pub extra: Vec<(&'static str, &'static str)>,
    pub why: String,
}

pub fn recommend(pc: &Pc) -> Recommended {
    let gb = pc.vram_mb as f64 / 1024.0;
    let mut extra = Vec::new();
    // Record on 6 threads where there are the cores for it.
    extra.push(("async_compute", if pc.threads >= 12 { "6" } else if pc.threads >= 8 { "on" } else { "off" }));
    let (series_s, preset, mut why) = if gb < 7.0 {
        extra.push(("texture_detail", "1"));
        (true, "Desempenho", format!("{gb:.0} GB de VRAM: Series S, predefinição Desempenho e texturas um nível abaixo pra caber."))
    } else if gb < 11.0 {
        (true, "Equilibrado", format!("{gb:.0} GB de VRAM: Series S e Equilibrado, o que o Lokes foi ajustado pra rodar (placas de 8 GB)."))
    } else if gb < 15.0 {
        (false, "Equilibrado", format!("{gb:.0} GB de VRAM: cabe o Series X; Equilibrado pra segurar o fps."))
    } else {
        (false, "Qualidade", format!("{gb:.0} GB de VRAM: Series X e Qualidade, sobra memória."))
    };
    if pc.ram_gb > 0 && pc.ram_gb < 16 {
        why.push_str(&format!(" Só {} GB de RAM: feche o navegador antes de jogar.", pc.ram_gb));
    }
    match pc.vendor() {
        Vendor::Nvidia => why.push_str(" Placa NVIDIA: roda, mas os ajustes do Lokes são feitos e medidos em AMD."),
        Vendor::Intel => why.push_str(" Placa Intel: não testada."),
        _ => {}
    }
    Recommended { series_s, preset, extra, why }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_biggest_card_and_the_ram() {
        let text = "gpu|AMD Radeon(TM) Graphics|536870912\r\ngpu|AMD Radeon RX 7600|8573157376\r\nram|17112109056\r\n";
        let pc = parse_pc(text, 12).unwrap();
        assert_eq!(pc.gpu, "AMD Radeon RX 7600");
        assert_eq!(pc.vram_mb, 8176);
        assert_eq!(pc.ram_gb, 16);
        assert_eq!(pc.vendor(), Vendor::Amd);
        assert!(parse_pc("ram|1\n", 4).is_none());
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(newer("v1.1.0", "1.0.0"));
        assert!(newer("v1.10.0", "1.9.3"));
        assert!(!newer("v1.1.0", "1.1.0"));
        assert!(!newer("v1.0.9", "1.1.0"));
        assert!(!newer("garbage", "1.1.0"));
    }

    #[test]
    fn recommends_by_vram() {
        let pc = |gb: u64, gpu: &str| Pc { gpu: gpu.into(), vram_mb: gb * 1024, ram_gb: 16, threads: 12 };
        let r = recommend(&pc(8, "AMD Radeon RX 7600"));
        assert!(r.series_s);
        assert_eq!(r.preset, "Equilibrado");
        assert!(r.extra.contains(&("async_compute", "6")));
        let r = recommend(&pc(6, "AMD Radeon RX 5600 XT"));
        assert_eq!(r.preset, "Desempenho");
        assert!(r.extra.contains(&("texture_detail", "1")));
        let r = recommend(&pc(16, "NVIDIA GeForce RTX 4070 Ti SUPER"));
        assert!(!r.series_s);
        assert_eq!(r.preset, "Qualidade");
        assert!(r.why.contains("NVIDIA"));
    }
}
