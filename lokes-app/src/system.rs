//! What the app finds out in the background: this PC's card, its memory and its cores (for the recommended
//! settings), and the newest Lokes release on GitHub (for the update notice). Both run once at start on a
//! thread of their own, through PowerShell, so the app needs no crate for the registry, WMI or HTTPS.

use std::process::Command;
use std::sync::{Arc, Mutex};

/// The releases page and the API behind it.
pub const RELEASES: &str = "https://github.com/capivaracode-br/LokesAMD/releases";
const LATEST: &str = "https://api.github.com/repos/capivaracode-br/LokesAMD/releases/latest";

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

/// The PC's own time: year, month, weekday, day, hour, minute, second, thousandths.
#[cfg(windows)]
fn local_time() -> [u16; 8] {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(time: *mut [u16; 8]);
    }
    let mut t = [0; 8];
    // SAFETY: a SYSTEMTIME is these eight 16-bit numbers, and nothing else is written.
    unsafe { GetLocalTime(&mut t) };
    t
}

/// (Where this is tested, Brazil's time.)
#[cfg(not(windows))]
fn local_time() -> [u16; 8] {
    let t = utc_seconds() - 3 * 3600;
    let (y, m, d) = crate::manage::civil(t.div_euclid(86_400));
    let s = t.rem_euclid(86_400);
    [y as u16, m as u16, 0, d as u16, (s / 3600) as u16, (s / 60 % 60) as u16, (s % 60) as u16, 0]
}

fn utc_seconds() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// The PC's time as seconds since 1970 began there.
pub fn local_seconds() -> i64 {
    let [y, m, _, d, h, min, s, _] = local_time().map(i64::from);
    crate::manage::days(y, m, d) * 86_400 + h * 3600 + min * 60 + s
}

/// How far the PC's time is from UTC, in minutes (Brazil's -3 h is -180).
pub fn utc_offset() -> i64 {
    // (To the quarter of an hour: the two clocks are not read at once.)
    ((local_seconds() - utc_seconds()) as f64 / 900.0).round() as i64 * 15
}

/// The hour it is here, 0 to 24, and the days since 2000 began.
pub fn hour_and_day() -> (f32, i64) {
    let t = local_seconds();
    (t.rem_euclid(86_400) as f32 / 3600.0, t.div_euclid(86_400) - 10_957)
}

/// The first of Windows' own notes after a time that says how the PC went off: 41, on again with no shutdown before;
/// 6006, 13 or 1074, shut down as asked.
fn power_script(utc: &str) -> String {
    format!(
        "$t = [datetime]::Parse('{utc}Z', [cultureinfo]::InvariantCulture).ToLocalTime(); \
         Get-WinEvent -FilterHashtable @{{ LogName = 'System'; Id = 41, 6006, 13, 1074; StartTime = $t }} -ErrorAction SilentlyContinue | \
         Where-Object {{ $_.ProviderName -match 'Kernel-Power|Kernel-General|EventLog|User32' }} | \
         Sort-Object TimeCreated | Select-Object -First 1 | ForEach-Object {{ \"id|$($_.Id)\" }}"
    )
}

/// Whether Windows says the PC went off with no shutdown after `utc` (a log's time, `2026-12-24T01:15:13`).
pub fn went_off_after(utc: &str) -> bool {
    // It goes in a script: a time and nothing else.
    let time = utc.len() == 19 && utc.bytes().all(|b| b.is_ascii_digit() || b"-:T".contains(&b));
    time && powershell(&power_script(utc)).is_some_and(|out| out.trim() == "id|41")
}

/// What Windows says for the check-up (checkup.rs).
pub fn check(letters: &[char]) -> crate::checkup::Windows {
    powershell(&crate::checkup::script(letters)).map(|t| crate::checkup::parse(&t)).unwrap_or_default()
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
        (true, "Desempenho", "Pra ela: Series S, Desempenho e texturas um nível abaixo, pra caber.".to_owned())
    } else if gb < 11.0 {
        (true, "Equilibrado", "Pra ela: Series S e Equilibrado, o que o Lokes foi ajustado pra rodar.".to_owned())
    } else if gb < 15.0 {
        (false, "Equilibrado", "Pra ela: cabe o Series X, com Equilibrado pra segurar o fps.".to_owned())
    } else {
        (false, "Qualidade", "Pra ela: Series X e Qualidade, sobra memória.".to_owned())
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
