//! The launcher's housekeeping: the saves' backups, the options' profiles, and the update in one click.
//!
//! Saves: the title's `data\7952987A\saves` and `storage` (where its slots and its cloud cache are),
//! copied whole into `backups\<date>-<time>\`; a restore first backs up what is there now.
//! Profiles: `options.ini` copied into `profiles\<name>.ini`; applying one copies it back (the one it
//! replaces goes to `options.ini.antes-perfil`).
//! Update: a PowerShell script, written next to the app and run in a console of its own, that waits
//! for the app to close, downloads the newest release's zip from GitHub, unpacks it in a temporary
//! folder and copies it over this one, keeping everything that is the player's (saves, cache, logs,
//! options, controls, the game's folder, benchmarks), then starts the app again.

use std::path::{Path, PathBuf};

/// The title's folder inside `data\`.
const TITLE: &str = "7952987A";
/// The folders of the title's data a backup holds.
pub const SAVED: [&str; 2] = ["saves", "storage"];

/// A backup or a profile: its name and when it was made (seconds since 1970).
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub modified: u64,
    pub bytes: u64,
}

fn modified(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

/// The bytes of the files under `dir`.
pub fn size_of(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else { return std::fs::metadata(dir).map_or(0, |m| m.len()) };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => size_of(&e.path()),
            _ => e.metadata().map_or(0, |m| m.len()),
        })
        .sum()
}

/// Copies `from` into `to`, folders and all, files over files of the same name.
pub fn copy_dir(from: &Path, to: &Path) -> std::io::Result<u64> {
    std::fs::create_dir_all(to)?;
    let mut bytes = 0;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            bytes += copy_dir(&e.path(), &target)?;
        } else {
            bytes += std::fs::copy(e.path(), &target)?;
        }
    }
    Ok(bytes)
}

/// `YYYY-MM-DD HH-MM-SS` of now, in local time where Windows says it (else UTC), for folder names.
pub fn stamp_now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let secs = secs + local_offset();
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = civil(days);
    format!("{y:04}-{m:02}-{d:02} {:02}-{:02}-{:02}", rest / 3600, rest / 60 % 60, rest % 60)
}

/// The local time's offset from UTC in seconds (Brazil's -3 h is -10800), from the `TZ`-free source the
/// app has: none, so UTC, unless `LOKES_UTC_OFFSET` says it (the launcher sets nothing; the names stay
/// sortable either way).
fn local_offset() -> i64 {
    std::env::var("LOKES_UTC_OFFSET").ok().and_then(|v| v.trim().parse::<i64>().ok()).map_or(0, |h| h * 3600)
}

/// The civil date of days since 1970-01-01.
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// The title's data folder of a package at `root`.
pub fn title_data(root: &Path) -> PathBuf {
    root.join("data").join(TITLE)
}

/// The backups, newest first.
pub fn backups(root: &Path) -> Vec<Entry> {
    let mut list: Vec<Entry> = std::fs::read_dir(root.join("backups"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| Entry {
            name: e.file_name().to_string_lossy().into_owned(),
            modified: modified(&e.path()),
            bytes: size_of(&e.path()),
            path: e.path(),
        })
        .collect();
    list.sort_by(|a, b| b.name.cmp(&a.name));
    list
}

/// Backs up the saves into `backups\<stamp><note>`; its folder.
pub fn backup(root: &Path, note: &str) -> std::io::Result<PathBuf> {
    let data = title_data(root);
    // One of its own, even with two in a second: a backup never goes into another.
    let name = format!("{}{note}", stamp_now());
    let all = root.join("backups");
    let to = (1..).map(|n| all.join(if n == 1 { name.clone() } else { format!("{name} {n}") })).find(|p| !p.exists()).unwrap_or_else(|| all.join(&name));
    let mut any = false;
    for part in SAVED {
        let from = data.join(part);
        if from.is_dir() {
            copy_dir(&from, &to.join(part))?;
            any = true;
        }
    }
    if !any {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "não há saves ainda (data\\7952987A\\saves)"));
    }
    Ok(to)
}

/// Puts a backup's saves back, after backing up the ones there now (" antes de restaurar").
pub fn restore(root: &Path, backup_dir: &Path) -> std::io::Result<PathBuf> {
    let kept = backup(root, " antes de restaurar").ok();
    let data = title_data(root);
    for part in SAVED {
        let from = backup_dir.join(part);
        if from.is_dir() {
            copy_dir(&from, &data.join(part))?;
        }
    }
    Ok(kept.unwrap_or_else(|| backup_dir.to_owned()))
}

/// A name a file can have: letters of any language, digits, spaces, `-` and `_`.
pub fn clean_name(name: &str) -> String {
    let cleaned: String = name.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).collect();
    cleaned.trim().chars().take(40).collect()
}

/// The profiles, by name.
pub fn profiles(root: &Path) -> Vec<Entry> {
    let mut list: Vec<Entry> = std::fs::read_dir(root.join("profiles"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("ini")))
        .map(|e| Entry {
            name: e.path().file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
            modified: modified(&e.path()),
            bytes: e.metadata().map_or(0, |m| m.len()),
            path: e.path(),
        })
        .collect();
    list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    list
}

/// Saves the options as profile `name`.
pub fn save_profile(root: &Path, name: &str) -> std::io::Result<PathBuf> {
    let name = clean_name(name);
    if name.is_empty() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "dê um nome ao perfil"));
    }
    let dir = root.join("profiles");
    std::fs::create_dir_all(&dir)?;
    let to = dir.join(format!("{name}.ini"));
    std::fs::copy(root.join("options.ini"), &to)?;
    Ok(to)
}

/// Applies a profile: it becomes the options; the options it replaces go to `options.ini.antes-perfil`.
pub fn apply_profile(root: &Path, profile: &Path) -> std::io::Result<()> {
    let options = root.join("options.ini");
    if options.is_file() {
        std::fs::copy(&options, root.join("options.ini.antes-perfil"))?;
    }
    std::fs::copy(profile, &options)?;
    Ok(())
}

/// The update script: waits for the app (`pid`) to close, downloads `url` (the release's zip), unpacks
/// it and copies it over `root`, leaving the player's things as they are, and starts the app again.
pub fn update_script(root: &Path, url: &str, tag: &str, pid: u32) -> String {
    let root = root.display().to_string().replace('\'', "''");
    let url = url.replace('\'', "''");
    let tag = tag.replace('\'', "''");
    format!(
        r#"$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$root = '{root}'
Write-Host "Lokes: atualizando para {tag}" -ForegroundColor Magenta
Write-Host "Esperando o Lokes fechar..."
try {{ Wait-Process -Id {pid} -Timeout 30 -ErrorAction SilentlyContinue }} catch {{}}
$tmp = Join-Path $env:TEMP ('lokes-update-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {{
    $zip = Join-Path $tmp 'lokes.zip'
    Write-Host "Baixando {tag}..."
    Invoke-WebRequest -Uri '{url}' -OutFile $zip -UseBasicParsing
    Write-Host "Extraindo..."
    Expand-Archive -Path $zip -DestinationPath (Join-Path $tmp 'x') -Force
    $src = Join-Path $tmp 'x'
    $inner = Get-ChildItem $src -Directory
    if ($inner.Count -eq 1 -and -not (Test-Path (Join-Path $src 'Lokes.exe'))) {{ $src = $inner[0].FullName }}
    if (-not ((Test-Path (Join-Path $src 'bin\Lokes.exe')) -or (Test-Path (Join-Path $src 'bin\larp.exe')))) {{ throw 'o zip nao parece um pacote do Lokes (sem bin\Lokes.exe)' }}
    # O que e do jogador fica como esta.
    $keep = @('data', 'cache', 'logs', 'bench', 'backups', 'profiles', 'virage', 'options.ini', 'controls.ini', 'game-dir.txt')
    Get-ChildItem $src | Where-Object {{ $keep -notcontains $_.Name }} | ForEach-Object {{
        $to = Join-Path $root $_.Name
        if ($_.PSIsContainer) {{ Copy-Item $_.FullName -Destination $root -Recurse -Force }}
        else {{ Copy-Item $_.FullName -Destination $to -Force }}
    }}
    # Opcoes novas: o options.ini do jogador fica; o novo vai ao lado para comparar.
    if (Test-Path (Join-Path $src 'options.ini')) {{ Copy-Item (Join-Path $src 'options.ini') (Join-Path $root 'options.ini.novo') -Force }}
    Write-Host "Pronto: {tag} instalado." -ForegroundColor Green
}} catch {{
    Write-Host "A atualizacao falhou: $_" -ForegroundColor Red
    Write-Host "Nada do que era seu foi apagado. Baixe o zip em github.com/capivaracode-br/LokesAMD/releases."
    Read-Host "Enter para fechar"
}} finally {{
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}}
Start-Process (Join-Path $root 'Lokes.exe') -WorkingDirectory $root
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lokes-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn backups_and_restores_keep_what_was_there() {
        let root = temp("saves");
        let saves = title_data(&root).join("saves").join("0009");
        std::fs::create_dir_all(&saves).unwrap();
        std::fs::write(saves.join("slot"), "one").unwrap();
        let first = backup(&root, "").unwrap();
        assert_eq!(std::fs::read_to_string(first.join("saves").join("0009").join("slot")).unwrap(), "one");
        std::fs::write(saves.join("slot"), "two").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let kept = restore(&root, &first).unwrap();
        assert_eq!(std::fs::read_to_string(saves.join("slot")).unwrap(), "one");
        assert_eq!(std::fs::read_to_string(kept.join("saves").join("0009").join("slot")).unwrap(), "two");
        assert_eq!(backups(&root).len(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn no_saves_no_backup() {
        let root = temp("empty");
        assert!(backup(&root, "").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn profiles_save_and_apply() {
        let root = temp("profiles");
        std::fs::write(root.join("options.ini"), "vrs = on\n").unwrap();
        let p = save_profile(&root, "Jogar: 4K!").unwrap();
        assert!(p.ends_with("Jogar 4K.ini"));
        std::fs::write(root.join("options.ini"), "vrs = off\n").unwrap();
        apply_profile(&root, &p).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("options.ini")).unwrap(), "vrs = on\n");
        assert_eq!(std::fs::read_to_string(root.join("options.ini.antes-perfil")).unwrap(), "vrs = off\n");
        assert_eq!(profiles(&root).len(), 1);
        assert!(save_profile(&root, "!!").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_update_script_keeps_the_players_things() {
        let s = update_script(Path::new("C:\\Users\\O'Neil\\Lokes"), "https://x/Lokes-1.2.zip", "v1.2.0", 42);
        assert!(s.contains("$root = 'C:\\Users\\O''Neil\\Lokes'"));
        assert!(s.contains("Wait-Process -Id 42"));
        for kept in ["'data'", "'cache'", "'options.ini'", "'game-dir.txt'", "'backups'"] {
            assert!(s.contains(kept), "{kept}");
        }
        assert_eq!(civil(20_807), (2026, 12, 20));
    }
}
