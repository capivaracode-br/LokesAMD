//! Where the shaders are kept: `cache\` in the package, or the folder cache-dir.txt names (bin\launch.ps1 reads the
//! same file), and the move from one to the other.

use crate::manage::size_of;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const FILE: &str = "cache-dir.txt";
/// The folder made inside the one picked: the shaders never mix with what is there.
const NAME: &str = "Lokes-cache";

/// How far a move is.
#[derive(Clone, Debug, PartialEq)]
pub enum Move {
    Copying { done: u64, of: u64 },
    Done,
    Failed(String),
}

pub type Moving = Arc<Mutex<Move>>;

/// The folder of the shaders.
pub fn folder(root: &Path) -> PathBuf {
    chosen(root).unwrap_or_else(|| root.join("cache"))
}

/// The one cache-dir.txt names, if it names one.
pub fn chosen(root: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(root.join(FILE)).ok()?;
    let path = text.lines().next()?.trim().trim_start_matches('\u{feff}').to_owned();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// Moves the shaders into `picked\Lokes-cache`, or back into the package (`None`), saying how far it is in `state`.
/// The ones there are now go only once every file of the copy is there and has its size.
pub fn go_to(root: &Path, picked: Option<&Path>, state: &Moving) -> Result<()> {
    let from = folder(root);
    let to = picked.map_or_else(|| root.join("cache"), |p| p.join(NAME));
    if to == from {
        return Err(Error::new(ErrorKind::InvalidInput, "eles já estão nessa pasta"));
    }
    if to.starts_with(&from) || from.starts_with(&to) {
        return Err(Error::new(ErrorKind::InvalidInput, "essa pasta fica dentro da pasta dos shaders"));
    }
    if to.exists() && std::fs::remove_dir(&to).is_err() {
        // (remove_dir takes only an empty one.)
        return Err(Error::new(ErrorKind::AlreadyExists, format!("{} já existe e tem coisa dentro", to.display())));
    }
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if !from.is_dir() {
        std::fs::create_dir_all(&to)?;
        return name(root, picked.map(|_| to.as_path()));
    }
    // On the same drive it is one step.
    if std::fs::rename(&from, &to).is_ok() {
        return name(root, picked.map(|_| to.as_path())).inspect_err(|_| {
            let _ = std::fs::rename(&to, &from);
        });
    }
    let of = size_of(&from);
    let part = to.with_file_name(format!("{NAME}-copiando"));
    if part.exists() {
        // Of a move cut short: ours alone.
        std::fs::remove_dir_all(&part)?;
    }
    let mut done = 0;
    let copied = copy(&from, &part, &mut done, of, state).and_then(|()| {
        if size_of(&part) != of {
            return Err(Error::other("a cópia saiu incompleta"));
        }
        std::fs::rename(&part, &to)
    });
    if let Err(e) = copied {
        let _ = std::fs::remove_dir_all(&part);
        return Err(e);
    }
    if let Err(e) = name(root, picked.map(|_| to.as_path())) {
        let _ = std::fs::remove_dir_all(&to);
        return Err(e);
    }
    // The copy is whole and in use. What of the old one does not go is only room taken.
    let _ = std::fs::remove_dir_all(&from);
    Ok(())
}

fn copy(from: &Path, to: &Path, done: &mut u64, of: u64, state: &Moving) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy(&e.path(), &target, done, of, state)?;
        } else {
            *done += std::fs::copy(e.path(), &target)?;
            *state.lock().unwrap() = Move::Copying { done: *done, of };
        }
    }
    Ok(())
}

/// Writes the folder in cache-dir.txt; none: the package's own.
fn name(root: &Path, to: Option<&Path>) -> Result<()> {
    let file = root.join(FILE);
    match to {
        Some(to) => {
            let new = root.join("cache-dir.novo");
            std::fs::write(&new, to.display().to_string())?;
            std::fs::rename(&new, &file)
        }
        None if file.exists() => std::fs::remove_file(&file),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(name: &str) -> (PathBuf, PathBuf) {
        let all = std::env::temp_dir().join(format!("lokes-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&all);
        let (root, other) = (all.join("lokes"), all.join("outro"));
        std::fs::create_dir_all(root.join("cache").join("blobs")).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(root.join("cache").join("blobs").join("um"), "receita").unwrap();
        (root, other)
    }

    #[test]
    fn there_and_back() {
        let (root, other) = package("ida");
        let state: Moving = Arc::new(Mutex::new(Move::Done));
        go_to(&root, Some(&other), &state).unwrap();
        assert_eq!(folder(&root), other.join(NAME));
        assert!(!root.join("cache").exists());
        assert_eq!(std::fs::read_to_string(folder(&root).join("blobs").join("um")).unwrap(), "receita");
        assert!(go_to(&root, Some(&other), &state).is_err());
        go_to(&root, None, &state).unwrap();
        assert_eq!((folder(&root), chosen(&root)), (root.join("cache"), None));
        assert!(root.join("cache").join("blobs").join("um").exists() && !other.join(NAME).exists());
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn a_folder_with_things_in_it_is_left_alone() {
        let (root, other) = package("cheia");
        let state: Moving = Arc::new(Mutex::new(Move::Done));
        std::fs::create_dir_all(other.join(NAME)).unwrap();
        std::fs::write(other.join(NAME).join("foto"), "x").unwrap();
        assert!(go_to(&root, Some(&other), &state).is_err());
        assert!(go_to(&root, Some(&root.join("cache")), &state).is_err());
        assert!(other.join(NAME).join("foto").exists() && root.join("cache").join("blobs").join("um").exists());
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn a_copy_says_how_far_it_is() {
        let (root, other) = package("copia");
        let state: Moving = Arc::new(Mutex::new(Move::Done));
        let mut done = 0;
        copy(&root.join("cache"), &other.join("x"), &mut done, 7, &state).unwrap();
        assert_eq!(*state.lock().unwrap(), Move::Copying { done: 7, of: 7 });
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }
}
