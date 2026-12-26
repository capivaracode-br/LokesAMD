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

/// `YYYY-MM-DD HH-MM-SS` of now, in the PC's time, for folder names.
pub fn stamp_now() -> String {
    let secs = crate::system::local_seconds();
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = civil(days);
    format!("{y:04}-{m:02}-{d:02} {:02}-{:02}-{:02}", rest / 3600, rest / 60 % 60, rest % 60)
}

/// The days from 1970-01-01 to a date.
pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    y.div_euclid(400) * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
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

/// Backs up the saves into `backups\<stamp><what> - <game>`; its folder. `what` it is for: nothing, or a word or two.
pub fn backup(root: &Path, what: &str) -> std::io::Result<PathBuf> {
    let data = title_data(root);
    let space = if what.is_empty() { "" } else { " " };
    let (all, game) = (root.join("backups"), crate::games::current(root));
    // One of its own: a second one in the same second waits for the next, so that none goes into another.
    let to = loop {
        let to = all.join(format!("{}{space}{what} - {game}", stamp_now()));
        if !to.exists() {
            break to;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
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

/// What the backups made before each session are for, and how many of them each game keeps.
const AUTO: &str = "automático";
const KEPT: usize = 5;

/// Whether two folders hold the same files, byte for byte.
fn same(a: &Path, b: &Path) -> bool {
    let names = |d: &Path| -> std::io::Result<Vec<(std::ffi::OsString, bool)>> {
        let mut all = Vec::new();
        for e in std::fs::read_dir(d)? {
            let e = e?;
            all.push((e.file_name(), e.file_type()?.is_dir()));
        }
        all.sort();
        Ok(all)
    };
    let (Ok(of_a), Ok(of_b)) = (names(a), names(b)) else { return false };
    of_a == of_b
        && of_a.iter().all(|(n, dir)| {
            let (a, b) = (a.join(n), b.join(n));
            if *dir {
                return same(&a, &b);
            }
            let long = |p: &Path| std::fs::metadata(p).map(|m| m.len()).ok();
            long(&a) == long(&b) && matches!((std::fs::read(&a), std::fs::read(&b)), (Ok(x), Ok(y)) if x == y)
        })
}

/// The saves copied before a game, where they are not as in the newest such copy; the oldest ones past [`KEPT`] go.
pub fn auto_backup(root: &Path) -> std::io::Result<Option<PathBuf>> {
    let data = title_data(root);
    // (Saves are a few MB. Far more than that is something else, and would keep the player waiting.)
    if !data.join("saves").is_dir() || SAVED.iter().map(|p| size_of(&data.join(p))).sum::<u64>() > 500 << 20 {
        return Ok(None);
    }
    let game = crate::games::current(root);
    let auto = || backups(root).into_iter().filter(|b| Named::of(&b.name).is_some_and(|n| n.what == AUTO && n.game.as_ref() == Some(&game)));
    let last = auto().next();
    if last.is_some_and(|b| SAVED.iter().all(|p| !data.join(p).is_dir() || same(&data.join(p), &b.path.join(p)))) {
        return Ok(None);
    }
    let made = backup(root, AUTO)?;
    for old in auto().skip(KEPT) {
        std::fs::remove_dir_all(&old.path)?;
    }
    Ok(Some(made))
}

/// What a backup's folder is named by.
#[derive(Debug, PartialEq)]
pub struct Named {
    /// Its day (days since 1970), and the hour and minute.
    pub day: i64,
    pub time: (i64, i64),
    pub what: String,
    /// The game its saves are of (the older ones do not say).
    pub game: Option<String>,
}

impl Named {
    pub fn of(name: &str) -> Option<Named> {
        let n = |r: std::ops::Range<usize>| name.get(r)?.parse::<i64>().ok();
        let (day, time) = (days(n(0..4)?, n(5..7)?, n(8..10)?), (n(11..13)?, n(14..16)?));
        // (Seconds too, but in the oldest.)
        let rest = name.get(16..).unwrap_or("");
        let rest = rest.strip_prefix('-').filter(|r| r.as_bytes().first().is_some_and(u8::is_ascii_digit)).and_then(|r| r.get(2..)).unwrap_or(rest);
        let (what, game) = rest.split_once(" - ").map_or((rest, None), |(w, g)| (w, Some(g.trim().to_owned())));
        Some(Named { day, time, what: what.trim().to_owned(), game })
    }

    /// "Hoje às 18:05".
    pub fn when(&self, today: i64) -> String {
        let day = match today - self.day {
            0 => "Hoje".to_owned(),
            1 => "Ontem".to_owned(),
            _ => {
                let (_, m, d) = civil(self.day);
                format!("{d:02}/{m:02}")
            }
        };
        format!("{day} às {:02}:{:02}", self.time.0, self.time.1)
    }
}

/// Puts a backup's saves back, after backing up the ones there now ("antes de restaurar").
pub fn restore(root: &Path, backup_dir: &Path) -> std::io::Result<PathBuf> {
    let kept = backup(root, "antes de restaurar").ok();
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
    fn a_copy_before_each_session_and_five_of_them() {
        let root = temp("auto");
        assert_eq!(auto_backup(&root).unwrap(), None);
        let slot = title_data(&root).join("saves").join("slot");
        std::fs::create_dir_all(slot.parent().unwrap()).unwrap();
        // One made by hand, and another game's, stay whatever comes after.
        std::fs::write(&slot, "0").unwrap();
        let own = backup(&root, "").unwrap();
        let others = root.join("backups").join("2026-01-01 10-00-00 automático - Outro");
        std::fs::create_dir_all(others.join("saves")).unwrap();
        let mut made = Vec::new();
        for i in 1..=8 {
            std::fs::write(&slot, i.to_string()).unwrap();
            // (Names go by the second: each older than the next.)
            let to = auto_backup(&root).unwrap().unwrap();
            let named = root.join("backups").join(format!("2026-12-0{i} 10-00-00 automático - Principal"));
            std::fs::rename(&to, &named).unwrap();
            made.push(named);
            assert_eq!(auto_backup(&root).unwrap(), None, "the same saves are not copied twice");
        }
        assert!(own.is_dir() && others.is_dir());
        let left: Vec<bool> = made.iter().map(|p| p.is_dir()).collect();
        assert_eq!(left.iter().filter(|l| **l).count(), KEPT, "{left:?}");
        assert_eq!(std::fs::read_to_string(made[7].join("saves").join("slot")).unwrap(), "8");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_backups_name_says_when_what_for_and_of_which_game() {
        let today = days(2026, 12, 26);
        let said = |n: &str| Named::of(n).map(|n| (n.when(today), n.what, n.game.unwrap_or_default()));
        let is = |when: &str, what: &str, game: &str| Some((when.to_owned(), what.to_owned(), game.to_owned()));
        assert_eq!(said("2026-12-26 18-05-09 automático - Do zero"), is("Hoje às 18:05", "automático", "Do zero"));
        assert_eq!(said("2026-12-25 09-00-00 - Principal"), is("Ontem às 09:00", "", "Principal"));
        assert_eq!(said("2026-12-25 09-00-00 antes de trocar - A - B 2"), is("Ontem às 09:00", "antes de trocar", "A - B 2"));
        // The older ones.
        assert_eq!(said("2026-12-20 09-00-00 antes de restaurar"), is("20/12 às 09:00", "antes de restaurar", ""));
        assert_eq!(said("2026-12-20 09-00-00"), is("20/12 às 09:00", "", ""));
        assert_eq!(said("2026-12-22 21.10"), is("22/12 às 21:10", "", ""));
        assert_eq!(said("minha pasta"), None);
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
        for n in [-1, 0, 10_957, 20_807, 20_819] {
            let (y, m, d) = civil(n);
            assert_eq!(days(y, i64::from(m), i64::from(d)), n);
        }
    }
}
