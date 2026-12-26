//! The file to send for help: the logs, the options and what the check-up said, in one zip small enough for Discord. The
//! Windows user's name, which is in every folder's path, is taken out of all of it.

use crate::checkup::{How, Item};
use crate::session::{self, Session};
use crate::{logs, manage};
use std::io::Result;
use std::path::{Path, PathBuf};

/// Said at the top of the zip, for people: the last session, the ones before it and the PC.
pub fn notes(sessions: &[Session], log: Option<&logs::Summary>, card: &str, checked: &[Item]) -> String {
    let mut out = String::new();
    if let Some(s) = sessions.first() {
        out += &session::report(s, log.filter(|l| l.first.as_deref() == Some(s.start.as_str())), card);
    }
    out += "\n\nO PC:\n";
    for i in checked {
        let how = match i.how {
            How::Good => "ok",
            How::Watch => "atenção",
            How::Bad => "problema",
        };
        out += &format!("[{how}] {}: {}\n", i.name.trim_end_matches(':'), i.text);
    }
    out
}

/// `text` without the user's name: in `...\Users\<name>\...`, and wherever else `name` is.
fn hide(text: &str, name: Option<&str>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("Users\\").or_else(|| rest.find("Users/")).into_iter().chain(rest.find("Users/")).min() {
        let start = at + "Users/".len();
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find(['\\', '/', '"', '\n', '\r', ';', '|', '<']).unwrap_or(rest.len());
        if end > 0 {
            out.push_str("...");
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    match name.filter(|n| n.chars().count() > 2) {
        Some(n) => out.replace(n, "..."),
        None => out,
    }
}

/// Writes `logs\lokes-ajuda-<time>.zip`.
pub fn make(root: &Path, notes: &str) -> Result<PathBuf> {
    let user = std::env::var("USERNAME").ok();
    let clean = |t: &str| hide(t, user.as_deref()).into_bytes();
    let mut files = vec![("resumo.txt".to_owned(), clean(&format!("\u{feff}{}", notes.replace('\n', "\r\n"))))];
    let logs = root.join("logs");
    let wanted = [
        (root, "options.ini"),
        (root, "controls.ini"),
        (&logs, "play.log"),
        (&logs, "play.log.err"),
        (&logs, "play.opcoes"),
        (&logs, "play-anterior.log"),
        (&logs, "play-anterior.opcoes"),
        (&logs, "partidas.txt"),
        (&logs, "lokes-erro.txt"),
        (&logs, "lokes-cenario.txt"),
    ];
    for (dir, name) in wanted {
        if let Ok(b) = std::fs::read(dir.join(name)) {
            files.push((name.to_owned(), clean(&String::from_utf8_lossy(&b))));
        }
    }
    std::fs::create_dir_all(&logs)?;
    let to = logs.join(format!("lokes-ajuda-{}.zip", manage::stamp_now().replace(' ', "-")));
    std::fs::write(&to, zip(&files))?;
    Ok(to)
}

fn crc(bytes: &[u8]) -> u32 {
    let mut table = [0_u32; 256];
    for (i, t) in table.iter_mut().enumerate() {
        *t = (0..8).fold(i as u32, |c, _| if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 });
    }
    !bytes.iter().fold(!0, |c, b| table[((c ^ u32::from(*b)) & 255) as usize] ^ (c >> 8))
}

/// A zip of `files`, by name.
fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for (name, bytes) in files {
        let at = out.len() as u32;
        let small = miniz_oxide::deflate::compress_to_vec(bytes, 6);
        // What the file's own header and its line in the list say alike: UTF-8 names, deflate, 1980-01-01.
        let mut same = Vec::new();
        for v in [20_u16, 0x0800, 8, 0, 0x0021] {
            same.extend(v.to_le_bytes());
        }
        for v in [crc(bytes), small.len() as u32, bytes.len() as u32] {
            same.extend(v.to_le_bytes());
        }
        same.extend((name.len() as u16).to_le_bytes());
        same.extend(0_u16.to_le_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&same);
        out.extend(name.as_bytes());
        out.extend(&small);
        list.extend(b"PK\x01\x02");
        list.extend(20_u16.to_le_bytes());
        list.extend(&same);
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let at = out.len() as u32;
    out.extend(&list);
    out.extend(b"PK\x05\x06");
    out.extend([0; 4]);
    for _ in 0..2 {
        out.extend((files.len() as u16).to_le_bytes());
    }
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0; 2]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_users_name_does_not_go() {
        let log = "title C:\\Users\\MARIA SILVA\\Lokes\\data, storage C:/Users/MARIA SILVA/x; by MARIA SILVA\nD:\\Jogos\\Users\\\n";
        let clean = hide(log, Some("MARIA SILVA"));
        assert_eq!(clean, "title C:\\Users\\...\\Lokes\\data, storage C:/Users/.../x; by ...\nD:\\Jogos\\Users\\\n");
        // Another's log, or a name too short to look for.
        assert_eq!(hide("C:\\Users\\Zé\\a", Some("a")), "C:\\Users\\...\\a");
    }

    #[test]
    fn the_zip_opens_and_gives_back_what_went_in() {
        assert_eq!(crc(b"123456789"), 0xcbf4_3926);
        let root = std::env::temp_dir().join(format!("lokes-pack-{}", std::process::id()));
        std::fs::create_dir_all(root.join("logs")).unwrap();
        let log = "linha de log\r\n".repeat(20_000);
        std::fs::write(root.join("logs").join("play.log"), &log).unwrap();
        std::fs::write(root.join("options.ini"), "vrs = on\r\n").unwrap();
        let to = make(&root, "tudo certo").unwrap();
        let bytes = std::fs::read(&to).unwrap();
        assert!(bytes.len() < log.len() / 50, "{}", bytes.len());
        // (Where there is an unzip, it says too.)
        if let Ok(out) = std::process::Command::new("unzip").arg("-p").arg(&to).arg("play.log").output() {
            assert!(out.status.success() && out.stdout == log.as_bytes());
            let all = std::process::Command::new("unzip").arg("-t").arg(&to).output().unwrap();
            assert!(String::from_utf8_lossy(&all.stdout).contains("No errors detected"), "{}", String::from_utf8_lossy(&all.stdout));
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
