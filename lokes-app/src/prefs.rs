//! What the launcher itself remembers: launcher.ini, `key = value` a line, beside options.ini (which is the game's).

use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    /// The hour the bay stays at, or none: the PC's own.
    pub hour: Option<f32>,
    /// The bay moves.
    pub moving: bool,
    /// The saves are copied before each game.
    pub backup: bool,
    /// The version whose news were seen.
    pub seen: String,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { hour: None, moving: true, backup: true, seen: String::new() }
    }
}

const FILE: &str = "launcher.ini";

impl Prefs {
    pub fn load(root: &Path) -> Prefs {
        std::fs::read(root.join(FILE)).map(|b| Prefs::parse(&String::from_utf8_lossy(&b))).unwrap_or_default()
    }

    fn parse(text: &str) -> Prefs {
        let mut p = Prefs::default();
        for line in text.lines() {
            let Some((k, v)) = line.split(';').next().and_then(|l| l.split_once('=')) else { continue };
            let v = v.trim();
            match k.trim() {
                "hora" => p.hour = v.parse().ok().filter(|h| (0.0..24.0).contains(h)),
                "movimento" => p.moving = v != "off",
                "backup" => p.backup = v != "off",
                "visto" => p.seen = v.to_owned(),
                _ => {}
            }
        }
        p
    }

    fn text(&self) -> String {
        let on = |b: bool| if b { "on" } else { "off" };
        let hour = self.hour.map_or("pc".to_owned(), |h| format!("{h:.2}"));
        format!(
            "; O que o launcher do Lokes lembra. As opcoes do jogo ficam no options.ini.\r\nhora = {hour}\r\nmovimento = {}\r\nbackup = {}\r\nvisto = {}\r\n",
            on(self.moving),
            on(self.backup),
            self.seen
        )
    }

    pub fn save(&self, root: &Path) {
        let (file, new) = (root.join(FILE), root.join("launcher.ini.novo"));
        if std::fs::write(&new, self.text()).is_ok() {
            let _ = std::fs::rename(&new, file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_saved_reads_back() {
        for p in [Prefs::default(), Prefs { hour: Some(18.25), moving: false, backup: false, seen: "1.1.0".into() }] {
            assert_eq!(Prefs::parse(&p.text()), p);
        }
        // A file by hand, or none: what is not understood stays as it comes.
        assert_eq!(Prefs::parse("hora = 99\nxis\nmovimento = talvez\n"), Prefs::default());
    }
}
