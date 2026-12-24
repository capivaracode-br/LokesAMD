//! More than one game at once: the title keeps one set of saves, so the others wait in `data\jogos\<name>\` (its
//! `saves` and `storage`, as [`crate::manage`] backs them up), and `data\jogos\atual.txt` names the one in play.
//! Going to another moves folders, after a backup that is checked; nothing here deletes a save.

use crate::manage::{backup, clean_name, copy_dir, size_of, title_data, SAVED};
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

/// The name of the game there was before there were names.
const FIRST: &str = "Principal";

fn folder(root: &Path) -> PathBuf {
    root.join("data").join("jogos")
}

/// The name of the game in play.
pub fn current(root: &Path) -> String {
    let name = std::fs::read_to_string(folder(root).join("atual.txt")).map(|s| clean_name(&s)).unwrap_or_default();
    if name.is_empty() { FIRST.to_owned() } else { name }
}

/// The games that wait, by name, and the bytes of each.
pub fn others(root: &Path) -> Vec<(String, u64)> {
    let mut all: Vec<(String, u64)> = std::fs::read_dir(folder(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), size_of(&e.path())))
        .collect();
    all.sort_by_key(|(name, _)| name.to_lowercase());
    all
}

/// Whether the game is open, from the app or not: it holds the log it writes.
pub fn open(root: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const SHARING_VIOLATION: i32 = 32;
        let log = root.join("logs").join("play.log.err");
        std::fs::OpenOptions::new().read(true).share_mode(0).open(log).is_err_and(|e| e.raw_os_error() == Some(SHARING_VIOLATION))
    }
    #[cfg(not(windows))]
    {
        let _ = root;
        false
    }
}

/// Puts the game in play away under its name and begins one called `name`, with no saves. The backup made first.
pub fn begin(root: &Path, name: &str) -> Result<Option<PathBuf>> {
    let name = clean_name(name);
    if name.is_empty() {
        return Err(Error::new(ErrorKind::InvalidInput, "dê um nome para o jogo novo"));
    }
    let same = |other: &str| other.to_lowercase() == name.to_lowercase();
    if same(&current(root)) || others(root).iter().any(|(n, _)| same(n)) {
        return Err(Error::new(ErrorKind::AlreadyExists, "já existe um jogo com esse nome"));
    }
    change(root, &name, true)
}

/// Goes to the game `name`, which waits; the one in play waits in its place.
pub fn go_to(root: &Path, name: &str) -> Result<Option<PathBuf>> {
    if !folder(root).join(name).is_dir() {
        return Err(Error::new(ErrorKind::NotFound, "não achei esse jogo"));
    }
    change(root, name, false)
}

/// Whether every file of `from` is in `copy`, byte for byte.
fn holds(copy: &Path, from: &Path) -> Result<bool> {
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let there = copy.join(e.file_name());
        let same = if e.file_type()?.is_dir() { holds(&there, &e.path())? } else { std::fs::read(e.path())? == std::fs::read(there)? };
        if !same {
            return Ok(false);
        }
    }
    Ok(true)
}

fn change(root: &Path, name: &str, new: bool) -> Result<Option<PathBuf>> {
    let (data, all) = (title_data(root), folder(root));
    let away = all.join(current(root));
    if away.exists() {
        return Err(Error::new(ErrorKind::AlreadyExists, format!("a pasta data\\jogos\\{} já existe", current(root))));
    }
    let here: Vec<&str> = SAVED.into_iter().filter(|p| data.join(p).is_dir()).collect();
    let kept = if here.is_empty() { None } else { Some(backup(root, &format!(" antes de trocar - {}", current(root)))?) };
    if let Some(kept) = &kept {
        if !here.iter().all(|p| holds(&kept.join(p), &data.join(p)).unwrap_or(false)) {
            return Err(Error::other("o backup saiu incompleto; não mexi em nada"));
        }
    }
    std::fs::create_dir_all(&all)?;
    std::fs::create_dir_all(&data)?;
    // The title's own settings are the player's in every game.
    let settings = Path::new("storage").join("settings");
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut go = || -> Result<()> {
        let mut step = |from: PathBuf, to: PathBuf| -> Result<()> {
            std::fs::rename(&from, &to)?;
            moved.push((from, to));
            Ok(())
        };
        std::fs::create_dir(&away)?;
        for p in &here {
            step(data.join(p), away.join(p))?;
        }
        if !new {
            for p in SAVED {
                let from = all.join(name).join(p);
                if from.is_dir() {
                    step(from, data.join(p))?;
                }
            }
        }
        // The last step: from here on the name is the new one's.
        let file = all.join("atual.novo");
        std::fs::write(&file, name)?;
        std::fs::rename(&file, all.join("atual.txt"))
    };
    if let Err(e) = go() {
        // All back where it was, the last first.
        for (from, to) in moved.iter().rev() {
            std::fs::rename(to, from)?;
        }
        let _ = std::fs::remove_dir(&away);
        return Err(e);
    }
    if new {
        if away.join(&settings).is_dir() {
            let _ = copy_dir(&away.join(&settings), &data.join(&settings));
        }
    } else {
        // Empty now (remove_dir takes no other).
        let _ = std::fs::remove_dir(all.join(name));
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("lokes-jogos-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let data = title_data(&root);
        std::fs::create_dir_all(data.join("saves").join("a")).unwrap();
        std::fs::create_dir_all(data.join("storage").join("settings")).unwrap();
        std::fs::write(data.join("saves").join("a").join("slot"), "meu").unwrap();
        std::fs::write(data.join("storage").join("cloud"), "meu").unwrap();
        std::fs::write(data.join("storage").join("settings").join("settings.xml"), "som").unwrap();
        root
    }

    fn slot(root: &Path) -> Option<String> {
        std::fs::read_to_string(title_data(root).join("saves").join("a").join("slot")).ok()
    }

    #[test]
    fn a_new_game_and_back_with_both_whole() {
        let root = package("ida");
        let kept = begin(&root, "Do zero").unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(kept.join("saves").join("a").join("slot")).unwrap(), "meu");
        assert_eq!((current(&root).as_str(), slot(&root)), ("Do zero", None));
        assert!(!title_data(&root).join("storage").join("cloud").exists());
        assert!(title_data(&root).join("storage").join("settings").join("settings.xml").exists());
        assert_eq!(others(&root).iter().map(|o| o.0.as_str()).collect::<Vec<_>>(), ["Principal"]);
        // The new one is played, then left for the first.
        std::fs::create_dir_all(title_data(&root).join("saves").join("a")).unwrap();
        std::fs::write(title_data(&root).join("saves").join("a").join("slot"), "novo").unwrap();
        go_to(&root, "Principal").unwrap();
        assert_eq!((current(&root).as_str(), slot(&root).as_deref()), ("Principal", Some("meu")));
        assert_eq!(std::fs::read_to_string(title_data(&root).join("storage").join("cloud")).unwrap(), "meu");
        go_to(&root, "Do zero").unwrap();
        assert_eq!(slot(&root).as_deref(), Some("novo"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_copy_that_lacks_or_changes_a_file_is_told() {
        let root = package("copia");
        let from = title_data(&root).join("saves");
        let copy = backup(&root, "").unwrap().join("saves");
        assert!(holds(&copy, &from).unwrap());
        std::fs::write(copy.join("a").join("slot"), "mau").unwrap();
        assert!(!holds(&copy, &from).unwrap());
        std::fs::remove_file(copy.join("a").join("slot")).unwrap();
        assert!(holds(&copy, &from).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_name_taken_or_empty_changes_nothing() {
        let root = package("nome");
        for name in ["principal", "  ", "../.."] {
            assert!(begin(&root, name).is_err(), "{name}");
        }
        assert!(go_to(&root, "nenhum").is_err());
        assert_eq!(slot(&root).as_deref(), Some("meu"));
        assert!(!root.join("backups").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_change_that_fails_midway_is_undone() {
        let root = package("falha");
        // The name's file cannot be written over a folder: the very last step fails, everything has moved.
        std::fs::create_dir_all(folder(&root).join("Outro").join("saves").join("a")).unwrap();
        std::fs::write(folder(&root).join("Outro").join("saves").join("a").join("slot"), "outro").unwrap();
        std::fs::create_dir_all(folder(&root).join("atual.txt").join("x")).unwrap();
        assert!(go_to(&root, "Outro").is_err());
        assert_eq!(slot(&root).as_deref(), Some("meu"));
        assert!(folder(&root).join("Outro").join("saves").join("a").join("slot").exists());
        assert!(!folder(&root).join("Principal").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
