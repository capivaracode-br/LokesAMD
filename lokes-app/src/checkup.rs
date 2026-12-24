//! A look at what stops the game or makes it stutter before it is opened: the game's files, the room on the drives,
//! and Windows' virtual memory. It reads and changes nothing.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How {
    Good,
    Watch,
    Bad,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub how: How,
    pub name: String,
    pub text: String,
}

fn item(how: How, name: &str, text: impl Into<String>) -> Item {
    Item { how, name: name.to_owned(), text: text.into() }
}

/// What Windows says: the drives by letter (free bytes, and whether it is a hard disk), whether it sizes the page
/// file itself, and all the memory it can give out (RAM and page file), bytes.
#[derive(Default, Debug, PartialEq)]
pub struct Windows {
    pub drives: Vec<(char, u64, bool)>,
    pub page_auto: Option<bool>,
    pub commit: u64,
}

/// Lines: `disk|D|bytes|HDD`, `page|True`, `commit|KB`.
pub fn script(letters: &[char]) -> String {
    let list = letters.iter().map(|l| format!("'{l}'")).collect::<Vec<_>>().join(",");
    format!(
        "foreach ($l in @({list})) {{ $k = ''; \
         try {{ $k = (Get-Partition -DriveLetter $l -ErrorAction Stop | Get-Disk | Get-PhysicalDisk -ErrorAction Stop | Select-Object -First 1).MediaType }} catch {{ }}; \
         try {{ \"disk|$l|$(([IO.DriveInfo]::new($l)).AvailableFreeSpace)|$k\" }} catch {{ }} }}; \
         \"page|$((Get-CimInstance Win32_ComputerSystem).AutomaticManagedPagefile)\"; \
         \"commit|$((Get-CimInstance Win32_OperatingSystem).TotalVirtualMemorySize)\""
    )
}

pub fn parse(text: &str) -> Windows {
    let mut w = Windows::default();
    for line in text.lines() {
        match line.trim().split('|').collect::<Vec<_>>().as_slice() {
            ["disk", l, free, kind] => {
                if let (Some(l), Ok(free)) = (l.chars().next(), free.parse()) {
                    w.drives.push((l.to_ascii_uppercase(), free, *kind == "HDD"));
                }
            }
            ["page", auto] => w.page_auto = Some(auto.eq_ignore_ascii_case("true")),
            ["commit", kb] => w.commit = kb.parse::<u64>().unwrap_or(0) * 1024,
            _ => {}
        }
    }
    w
}

/// The drive's letter of a Windows path.
pub fn letter(path: &Path) -> Option<char> {
    let s = path.to_string_lossy();
    let mut c = s.chars();
    let l = c.next().filter(char::is_ascii_alphabetic)?;
    (c.next() == Some(':')).then(|| l.to_ascii_uppercase())
}

const GB: u64 = 1 << 30;

/// Everything looked at, what is wrong first.
pub fn look(root: &Path, game: Option<&Path>, cache: &Path, ready: bool, w: &Windows) -> Vec<Item> {
    let mut all = vec![files(game), package(root)];
    let free = |l: char| w.drives.iter().find(|d| d.0 == l);
    if let Some(&(l, bytes, hdd)) = letter(cache).and_then(free) {
        // The translated shaders are some GB; the first time they are all still to be written.
        let need = if ready { 5 * GB } else { 20 * GB };
        let gb = bytes / GB;
        all.push(if bytes < need {
            item(How::Bad, "Espaço para os shaders", format!("Só {gb} GB livres no {l}:. Libere espaço ou passe os shaders para outro disco."))
        } else if hdd {
            item(How::Watch, "Espaço para os shaders", format!("{gb} GB livres, mas o {l}: é um HD. Num SSD o jogo abre mais rápido e trava menos."))
        } else {
            item(How::Good, "Espaço para os shaders", format!("{gb} GB livres no {l}:."))
        });
    }
    if let Some(&(l, _, true)) = game.and_then(letter).and_then(free) {
        all.push(item(How::Watch, "Disco do jogo", format!("O jogo está no {l}:, que é um HD. As texturas chegam atrasadas; num SSD melhora muito.")));
    }
    if let Some(&(_, bytes, _)) = free('C') {
        let gb = bytes / GB;
        all.push(if bytes < 15 * GB {
            item(How::Watch, "Espaço no C:", format!("Só {gb} GB livres. O driver da placa e o Windows também usam o C: enquanto você joga."))
        } else {
            item(How::Good, "Espaço no C:", format!("{gb} GB livres."))
        });
    }
    if let Some(auto) = w.page_auto {
        let gb = w.commit / GB;
        all.push(if auto {
            item(How::Good, "Memória virtual", "O Windows cuida do tamanho sozinho.")
        } else if w.commit < 24 * GB {
            item(How::Bad, "Memória virtual", format!("RAM e memória virtual somam só {gb} GB, com tamanho fixo. Preparar os shaders pode fechar o jogo. Aperte Win+R, abra SystemPropertiesPerformance, aba Avançado, Alterar, e marque para o Windows gerenciar."))
        } else {
            item(How::Good, "Memória virtual", format!("Tamanho fixo, e chega: {gb} GB com a RAM."))
        });
    }
    all.sort_by_key(|i| match i.how {
        How::Bad => 0,
        How::Watch => 1,
        How::Good => 2,
    });
    all
}

/// The game's folder: the files whose lack closes the game (docs/troubleshooting-and-crashes.md), copies with a
/// `(1)` in the name, and archives with nothing in them.
fn files(game: Option<&Path>) -> Item {
    const NAME: &str = "Arquivos do jogo";
    let Some(game) = game else { return item(How::Bad, NAME, "Escolha a pasta do jogo em Jogar.") };
    let mut wrong: Vec<String> = Vec::new();
    let ttpf: PathBuf = ["data", "ttdb", "graphics", "ttdb_graphics.ttpf"].iter().collect();
    for file in [Path::new("game_scarlett_master.exe"), Path::new("appdata0.rpf"), &ttpf] {
        if !game.join(file).is_file() {
            wrong.push(format!("falta {}", file.display()));
        }
    }
    archives(game, game, 6, &mut wrong);
    if wrong.is_empty() {
        return item(How::Good, NAME, "Os principais estão aí. Um arquivo estragado por dentro esta checagem não vê.");
    }
    let more = wrong.len().saturating_sub(4);
    let mut text = wrong.iter().take(4).cloned().collect::<Vec<_>>().join("; ");
    if more > 0 {
        text.push_str(&format!("; e mais {more}"));
    }
    item(How::Bad, NAME, format!("{}. Copie o jogo de novo para a pasta dele.", capital(&text)))
}

fn archives(top: &Path, dir: &Path, depth: u32, wrong: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (path, Ok(kind)) = (e.path(), e.file_type()) else { continue };
        if kind.is_dir() {
            if depth > 0 {
                archives(top, &path, depth - 1, wrong);
            }
        } else if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("rpf")) {
            let shown = path.strip_prefix(top).unwrap_or(&path).display().to_string();
            let copy = path.file_stem().is_some_and(|s| {
                let s = s.to_string_lossy();
                s.strip_suffix(')').and_then(|s| s.rsplit_once(" (")).is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            });
            if copy {
                wrong.push(format!("{shown} tem nome de cópia"));
            } else if blank(&path) {
                wrong.push(format!("{shown} está vazio"));
            }
        }
    }
}

/// Whether a file has nothing in its beginning: no bytes, or zeros alone.
fn blank(path: &Path) -> bool {
    use std::io::Read;
    let mut head = Vec::new();
    match std::fs::File::open(path).and_then(|f| f.take(4096).read_to_end(&mut head)) {
        Ok(_) => head.iter().all(|&b| b == 0),
        Err(_) => false,
    }
}

fn package(root: &Path) -> Item {
    let bin = root.join("bin");
    let lacks: Vec<&str> = ["Lokes.exe", "launch.ps1"].into_iter().filter(|f| !bin.join(f).is_file() && !(*f == "Lokes.exe" && bin.join("larp.exe").is_file())).collect();
    if lacks.is_empty() {
        item(How::Good, "Pasta do Lokes", "Completa.")
    } else {
        item(How::Bad, "Pasta do Lokes", format!("Falta em bin: {}. Veja se o antivírus não tirou, e extraia o zip de novo.", lacks.join(", ")))
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_windows_says() {
        let w = parse("disk|C|10737418240|SSD\r\ndisk|d|536870912000|HDD\r\npage|False\r\ncommit|17039360\r\n");
        assert_eq!(w, Windows { drives: vec![('C', 10 * GB, false), ('D', 500 * GB, true)], page_auto: Some(false), commit: 17039360 * 1024 });
        let all = look(Path::new("/x"), None, Path::new("D:\\Lokes\\cache"), true, &w);
        let how = |name: &str| all.iter().find(|i| i.name == name).unwrap().how;
        assert_eq!((how("Memória virtual"), how("Espaço no C:"), how("Espaço para os shaders")), (How::Bad, How::Watch, How::Watch));
        assert_eq!(all[0].how, How::Bad);
        assert_eq!((letter(Path::new("f:\\x")), letter(Path::new("/x"))), (Some('F'), None));
    }

    #[test]
    fn finds_what_the_game_lacks() {
        let game = std::env::temp_dir().join(format!("lokes-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&game);
        let ttdb = game.join("data").join("ttdb").join("graphics");
        std::fs::create_dir_all(&ttdb).unwrap();
        std::fs::create_dir_all(game.join("pack")).unwrap();
        for f in [game.join("game_scarlett_master.exe"), game.join("appdata0.rpf"), ttdb.join("ttdb_graphics.ttpf"), game.join("pack").join("a.rpf")] {
            std::fs::write(f, "RPF8").unwrap();
        }
        assert_eq!(files(Some(&game)).how, How::Good);
        std::fs::write(game.join("pack").join("a.rpf"), [0u8; 5000]).unwrap();
        std::fs::rename(game.join("appdata0.rpf"), game.join("appdata0 (1).rpf")).unwrap();
        let bad = files(Some(&game));
        assert_eq!(bad.how, How::Bad);
        for part in ["Falta appdata0.rpf", "appdata0 (1).rpf tem nome de cópia", "a.rpf está vazio"] {
            assert!(bad.text.contains(part), "{}", bad.text);
        }
        let _ = std::fs::remove_dir_all(&game);
    }
}
