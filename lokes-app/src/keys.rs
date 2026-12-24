//! The keys that stand for the pad's buttons, from controls.ini or the layout the game starts with: what to press
//! when the game shows a button.

use std::collections::HashMap;
use std::path::Path;

/// A button: as the game names it, what it does on foot in the game's Default layout, the names controls.ini
/// gives it (each group's first one found counts), what the mouse does too, and how it is used.
type Button = (&'static str, &'static str, &'static [&'static [&'static str]], &'static str);

const BUTTONS: &[Button] = &[
    ("X", "Bater. Nas lutas, aperte várias vezes seguidas", &[&["x", "jump"], &["melee"]], ""),
    ("A", "Pular, escalar e confirmar", &[&["a", "sprint"], &["confirm"]], ""),
    ("B", "Agachar e voltar", &[&["b", "reload"], &["cancel"]], ""),
    ("Y", "Interagir, entrar e sair do carro", &[&["y", "enter_vehicle"]], ""),
    ("LB", "Roda de armas (segure)", &[&["lb", "weapon_wheel"]], ""),
    ("RB", "Cobertura", &[&["rb", "cover"]], ""),
    ("LT", "Mirar e frear", &[&["aim_key"]], "botão direito do mouse"),
    ("RT", "Atirar e acelerar", &[&["shoot_key"]], "botão esquerdo do mouse"),
    ("LS", "Correr (apertar o analógico esquerdo)", &[&["ls", "crouch"]], ""),
    ("RS", "Olhar para trás (apertar o analógico direito)", &[&["rs", "look_behind"]], ""),
    ("LS + RS", "Foco, a habilidade especial", &[&["focus"]], ""),
    ("L", "Mexer o analógico esquerdo nos quebra-cabeças", &[&["left_stick_drag"]], "segure e mexa o mouse"),
    ("R", "Mexer o analógico direito nos quebra-cabeças", &[&["right_stick_drag"], &["rightstickmouse", "right_stick_mouse"]], "segure e mexa o mouse"),
    ("Cima", "Celular (direcional para cima)", &[&["dpadup", "dpad_up"]], ""),
    ("View", "Mapa", &[&["view", "back", "select"]], ""),
    ("Menu", "Pausar", &[&["menu", "start"], &["pause"]], ""),
];

/// The layout the game starts with (Classic PC).
const CLASSIC: &[(&str, &str)] = &[
    ("jump", "B"),
    ("sprint", "SPACE"),
    ("confirm", "ENTER"),
    ("reload", "CTRL"),
    ("cancel", "BACKSPACE"),
    ("enter_vehicle", "F, E"),
    ("weapon_wheel", "TAB"),
    ("cover", "Q, MOUSE3"),
    ("aim_key", "Z"),
    ("shoot_key", "X"),
    ("crouch", "SHIFT"),
    ("look_behind", "C"),
    ("focus", "CAPSLOCK"),
    ("left_stick_drag", "MOUSE4"),
    ("right_stick_drag", "R, MOUSE5"),
    ("right_stick_mouse", "ALT"),
    ("dpad_up", "UP, T"),
    ("view", "V, M"),
    ("menu", "ESC"),
    ("pause", "P"),
];

/// What a key left out of any other file is.
const MODERN: &[(&str, &str)] = &[
    ("jump", "SPACE"),
    ("sprint", "SHIFT"),
    ("confirm", "ENTER"),
    ("reload", "R"),
    ("cancel", "BACKSPACE"),
    ("enter_vehicle", "F"),
    ("weapon_wheel", "TAB"),
    ("cover", "Q"),
    ("crouch", "CTRL"),
    ("look_behind", "C"),
    ("focus", "CAPSLOCK"),
    ("aim_key", "Z"),
    ("shoot_key", "X"),
    ("right_stick_mouse", "ALT"),
    ("dpad_up", "UP"),
    ("view", "V"),
    ("menu", "ESC"),
    // (M is Menu there while no `map` is named.)
    ("pause", "P, M"),
];

/// A button the game shows, what it does, and what to press for it.
#[derive(Debug, PartialEq)]
pub struct Key {
    pub button: &'static str,
    pub does: &'static str,
    pub press: String,
}

/// The keys of the package at `root`.
pub fn read(root: &Path) -> Vec<Key> {
    let text = std::fs::read(root.join("controls.ini")).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
    keys(text.as_deref())
}

fn keys(ini: Option<&str>) -> Vec<Key> {
    let mut file: HashMap<String, String> = HashMap::new();
    for line in ini.unwrap_or("profile = classic").trim_start_matches('\u{feff}').lines() {
        let line = line.split([';', '#']).next().unwrap_or("");
        if let Some((k, v)) = line.split_once('=') {
            file.insert(k.trim().to_lowercase(), v.trim().to_owned());
        }
    }
    let classic = file.get("profile").is_some_and(|p| p.eq_ignore_ascii_case("classic"));
    let base: HashMap<&str, &str> = if classic { CLASSIC } else { MODERN }.iter().copied().collect();
    BUTTONS
        .iter()
        .map(|&(button, does, groups, mouse)| {
            let mut press: Vec<String> = Vec::new();
            for names in groups {
                let raw = names.iter().find_map(|n| file.get(*n).map(String::as_str)).or_else(|| names.iter().find_map(|n| base.get(n).copied()));
                for key in raw.unwrap_or("none").split(',').map(str::trim) {
                    if !key.is_empty() && !key.eq_ignore_ascii_case("none") && !key.eq_ignore_ascii_case("unbound") {
                        press.push(name(key));
                    }
                }
            }
            let mut press = press.join(" ou ");
            if mouse.starts_with("segure") {
                press = if press.is_empty() { "sem tecla".to_owned() } else { format!("{press}: {mouse}") };
            } else if !mouse.is_empty() {
                press = if press.is_empty() { mouse.to_owned() } else { format!("{mouse} ou {press}") };
            } else if press.is_empty() {
                press = "sem tecla".to_owned();
            }
            Key { button, does, press }
        })
        .collect()
}

/// A key as people call it here.
fn name(key: &str) -> String {
    let up = key.to_uppercase();
    match up.as_str() {
        "SPACE" => "Espaço",
        "BACKSPACE" => "Backspace",
        "ENTER" => "Enter",
        "SHIFT" => "Shift",
        "CTRL" | "CONTROL" => "Ctrl",
        "ALT" => "Alt",
        "TAB" => "Tab",
        "ESC" | "ESCAPE" => "Esc",
        "CAPSLOCK" => "Caps Lock",
        "UP" => "seta para cima",
        "DOWN" => "seta para baixo",
        "LEFT" => "seta para a esquerda",
        "RIGHT" => "seta para a direita",
        "MOUSE1" => "botão esquerdo do mouse",
        "MOUSE2" => "botão direito do mouse",
        "MOUSE3" => "clique da rodinha",
        "MOUSE4" => "botão lateral do mouse (voltar)",
        "MOUSE5" => "botão lateral do mouse (avançar)",
        _ => return up,
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(ini: Option<&str>, button: &str) -> String {
        keys(ini).into_iter().find(|k| k.button == button).unwrap().press
    }

    #[test]
    fn the_layout_it_starts_with() {
        assert_eq!(press(None, "X"), "B");
        assert_eq!(press(None, "A"), "Espaço ou Enter");
        assert_eq!(press(None, "R"), "R ou botão lateral do mouse (avançar) ou Alt: segure e mexa o mouse");
        assert_eq!(press(None, "RT"), "botão esquerdo do mouse ou X");
    }

    #[test]
    fn the_modern_layout() {
        let ini = Some("# F10\nprofile = modern\nkeyboard_driving = 1\n");
        assert_eq!(["X", "A", "B", "LS", "LS + RS", "R", "L"].map(|b| press(ini, b)), ["Espaço", "Shift ou Enter", "R ou Backspace", "Ctrl", "Caps Lock", "Alt: segure e mexa o mouse", "sem tecla"]);
    }

    #[test]
    fn a_file_of_the_players() {
        let ini = "profile = custom\n; jump = Z\njump = J, MOUSE4 ; soco\ncover = none\n";
        assert_eq!(press(Some(ini), "X"), "J ou botão lateral do mouse (voltar)");
        assert_eq!(press(Some(ini), "RB"), "sem tecla");
        // What it leaves out is the other layout's.
        assert_eq!(press(Some(ini), "B"), "R ou Backspace");
    }

    #[test]
    fn the_classic_layout_is_the_one_of_the_example() {
        // Copied from the engine: its example file says the same.
        let example = include_str!("../../pacote/controls.example.ini");
        for (key, value) in CLASSIC {
            let line = example.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == *key).map(|(_, v)| v.trim());
            assert_eq!(line, Some(*value), "{key}");
        }
    }
}
