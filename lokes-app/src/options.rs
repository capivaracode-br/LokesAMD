//! options.ini: the keys launch.ps1 knows, their values, and a writer that
//! keeps every comment and line it does not change.

use std::path::Path;

/// How an option is chosen in the app.
pub enum Kind {
    /// One of these words.
    Choice(&'static [&'static str]),
    /// Free text (a number or a word), checked by launch.ps1 itself.
    Text,
}

pub struct Spec {
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: Kind,
    pub default: &'static str,
}

/// `s` as a search compares it: small letters, without accents.
fn plain(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            '_' => ' ',
            c => c,
        })
        .collect()
}

impl Spec {
    /// Whether every word of `search` is in the option's name, help, key or choices.
    pub fn matches(&self, search: &str) -> bool {
        let mut all = plain(&format!("{} {} {}", self.label, self.help, self.key));
        if let Kind::Choice(choices) = &self.kind {
            choices.iter().for_each(|c| all.push_str(&plain(&format!(" {}", shown(c)))));
        }
        plain(search).split_whitespace().all(|w| all.contains(w))
    }
}

/// A group of options on the Opções page.
pub struct Group {
    pub title: &'static str,
    pub specs: &'static [Spec],
}

const ON_OFF: &[&str] = &["off", "on"];

pub const GROUPS: &[Group] = &[
    Group {
        title: "Lokes",
        specs: &[
            Spec { key: "nitidez", label: "Nitidez (anti-ghosting)", help: "Nosso anti-ghosting na geração de quadros do FSR. Ligado é o normal.", kind: Kind::Choice(&["off", "on", "0.5", "0.7", "0.9", "debug"]), default: "on" },
            Spec { key: "ritmo", label: "Ritmo dos quadros gerados", help: "Ligado espalha os quadros de 3x a 6x por igual: mais fluido, com um pouco mais de atraso no controle.", kind: Kind::Choice(ON_OFF), default: "on" },
            Spec { key: "nitidez_vetores", label: "Vetores da Nitidez", help: "Troque para Invertido só se o ghosting piorar com a Nitidez ligada.", kind: Kind::Choice(&["normal", "invertido"]), default: "normal" },
            Spec { key: "vrs", label: "VRS (sombreamento variável)", help: "Pinta 2x2 pixels de uma vez onde a imagem é lisa ou se move rápido. Forte ganha mais e perde um pouco de nitidez.", kind: Kind::Choice(&["off", "on", "forte"]), default: "off" },
            Spec { key: "turbo", label: "Modo Turbo", help: "Segura o FPS real escolhido: liga o VRS (Ligado, depois Forte) quando cai e volta quando sobra. Também no F10.", kind: Kind::Choice(&["off", "25", "30", "40", "60"]), default: "off" },
            Spec { key: "resolucao_dinamica", label: "Resolução dinâmica", help: "Sobe a resolução interna quando sobra placa. O número é o fps alvo.", kind: Kind::Choice(&["off", "20", "25", "30"]), default: "off" },
            Spec { key: "chuva", label: "Chuva no mundo aberto", help: "Correção da chuva (VODKA / Enlil / KetcappDev).", kind: Kind::Choice(ON_OFF), default: "off" },
            Spec { key: "raio_x", label: "Raio-X (diagnóstico)", help: "Mede o tempo de cada etapa da placa e do processador e grava no log. Custa um pouco de fps.", kind: Kind::Choice(ON_OFF), default: "off" },
        ],
    },
    Group {
        title: "Imagem",
        specs: &[
            Spec { key: "upscaler_mode", label: "Modo do upscaler", help: "Menu do jogo deixa o F10 decidir.", kind: Kind::Choice(&["auto", "menu", "native", "ultra_quality", "quality", "balanced", "performance", "ultra_performance"]), default: "auto" },
            Spec { key: "frame_generation", label: "Geração de quadros", help: "Desligado mostra só quadros reais; 2x usa o FSR; 3x e 4x usam o MVFG. Mais que a taxa do monitor não aparece.", kind: Kind::Choice(&["auto", "menu", "off", "2x", "3x", "4x"]), default: "auto" },
            Spec { key: "frame_generator", label: "Gerador de quadros", help: "FSR: o da AMD, só 2x. MVFG: o do larp, até 6x em qualquer placa. Auto: FSR em 2x, MVFG acima.", kind: Kind::Choice(&["auto", "fsr", "mvfg"]), default: "auto" },
            Spec { key: "frame_generation_min", label: "FG só abaixo de", help: "Liga a geração de quadros só quando o fps cai abaixo deste número.", kind: Kind::Choice(&["off", "20", "25", "30"]), default: "off" },
            Spec { key: "perfil_grafico", label: "Perfil gráfico", help: "Leve: o recomendado abaixo de 10 GB. Console: sombras, reflexos e névoa como no Xbox.", kind: Kind::Choice(&["auto", "leve", "console", "menu"]), default: "auto" },
            Spec { key: "anisotropia", label: "Filtro anisotrópico", help: "Asfalto e chão nítidos ao longe. O jogo usa 4x. A primeira partida depois de ligar demora uns 20 minutos, uma vez só. Só AMD.", kind: Kind::Choice(&["jogo", "8", "16"]), default: "jogo" },
            Spec { key: "texture_detail", label: "Detalhe de textura", help: "1 e 2 descem níveis de textura para caber na VRAM.", kind: Kind::Choice(&["auto", "menu", "full", "1", "2"]), default: "auto" },
            Spec { key: "resolution", label: "Resolução", help: "A resolução em que o jogo desenha a tela.", kind: Kind::Choice(&["default", "720p", "936p", "1080p", "1440p", "4k"]), default: "default" },
            Spec { key: "frame_rate", label: "Limite de fps", help: "O limite do jogo.", kind: Kind::Choice(&["30", "40", "60"]), default: "60" },
            Spec { key: "antilag2", label: "AMD Anti-Lag 2", help: "Menos atraso do controle (só driver AMD).", kind: Kind::Choice(ON_OFF), default: "off" },
            Spec { key: "fsr_fg_version", label: "Versão do FSR FG", help: "Tente 3.1 se a imagem com geração de quadros ficar preta.", kind: Kind::Choice(&["default", "3.1", "4.0"]), default: "default" },
        ],
    },
    Group {
        title: "Memória",
        specs: &[
            Spec { key: "stream_budget", label: "Orçamento de streaming (MB)", help: "'auto' escolhe pela VRAM: 2500 em placas de 8 GB.", kind: Kind::Text, default: "auto" },
            Spec { key: "kept_mips_mb", label: "Mips guardados (MB)", help: "default, auto ou um número de MB.", kind: Kind::Text, default: "auto" },
            Spec { key: "stream_loan", label: "Empréstimo de streaming", help: "Correção trazida do Clancy.", kind: Kind::Choice(ON_OFF), default: "on" },
            Spec { key: "alias_reuse", label: "Reuso de memória (alias)", help: "Correção trazida do Clancy.", kind: Kind::Choice(ON_OFF), default: "on" },
            Spec { key: "dstorage_workers", label: "Threads do DirectStorage", help: "default, auto ou um número de 1 a 64.", kind: Kind::Text, default: "auto" },
            Spec { key: "dstorage_staging_mb", label: "Staging do DirectStorage (MB)", help: "default ou de 16 a 512.", kind: Kind::Text, default: "default" },
            Spec { key: "log_memoria", label: "Log de memória", help: "Só num Lokes.exe de diagnóstico.", kind: Kind::Choice(ON_OFF), default: "off" },
        ],
    },
    Group {
        title: "Processador",
        specs: &[
            Spec { key: "async_compute", label: "Async compute / gravação", help: "6 usa 6 threads de gravação (bom em 6 núcleos).", kind: Kind::Choice(&["off", "on", "6"]), default: "off" },
            Spec { key: "pipeline_workers", label: "Threads de pipelines", help: "Quantas threads montam os pipelines.", kind: Kind::Choice(&["default", "low", "medium", "high", "max"]), default: "default" },
            Spec { key: "wave_lanes", label: "Wave lanes", help: "O tamanho de onda dos shaders. Padrão deixa a placa escolher.", kind: Kind::Choice(&["default", "32", "64"]), default: "default" },
            Spec { key: "coherent_views", label: "Views coerentes", help: "Desligado compila mais rápido na AMD; Ligado corrige bocas de NPC.", kind: Kind::Choice(&["off", "on", "default"]), default: "off" },
        ],
    },
    Group {
        title: "Áudio e extras",
        specs: &[
            Spec { key: "audio_thread", label: "Thread de áudio", help: "Decodificação de áudio numa thread própria.", kind: Kind::Choice(ON_OFF), default: "on" },
            Spec { key: "audio_convolve", label: "Reverb (convolução)", help: "", kind: Kind::Choice(ON_OFF), default: "on" },
            Spec { key: "audio_gain", label: "Ganho de áudio", help: "default ou de 0 a 4 (ex.: 0.7).", kind: Kind::Text, default: "default" },
            Spec { key: "trainer", label: "Trainer", help: "", kind: Kind::Choice(ON_OFF), default: "on" },
            Spec { key: "diagnostico", label: "Diagnóstico", help: "", kind: Kind::Choice(ON_OFF), default: "off" },
            Spec { key: "gpu_debug", label: "Debug da GPU", help: "Só para investigar crash: deixa o jogo bem mais lento.", kind: Kind::Choice(ON_OFF), default: "off" },
        ],
    },
];

/// The presets at the top of the Opções page: the options each one sets.
pub struct Preset {
    pub name: &'static str,
    pub help: &'static str,
    pub values: &'static [(&'static str, &'static str)],
}

pub const PRESETS: &[Preset] = &[
    Preset {
        name: "Desempenho",
        help: "FSR desempenho, VRS forte, perfil leve: o máximo de fps numa placa de 8 GB.",
        values: &[("upscaler_mode", "performance"), ("vrs", "forte"), ("perfil_grafico", "leve"), ("texture_detail", "auto")],
    },
    Preset {
        name: "Equilibrado",
        help: "FSR equilibrado, VRS ligado, perfil leve: o recomendado do Lokes.",
        values: &[("upscaler_mode", "balanced"), ("vrs", "on"), ("perfil_grafico", "leve"), ("texture_detail", "auto")],
    },
    Preset {
        name: "Qualidade",
        help: "FSR qualidade, sem VRS, gráficos como no Xbox: a imagem mais fiel, menos fps.",
        values: &[("upscaler_mode", "quality"), ("vrs", "off"), ("perfil_grafico", "console"), ("texture_detail", "auto")],
    },
];

/// A value as the page shows it ("ultra_quality": "Ultra qualidade"); the file keeps the word itself.
pub fn shown(value: &str) -> String {
    let name = match value {
        "off" => "Desligado",
        "on" => "Ligado",
        "auto" => "Auto",
        "menu" => "Menu do jogo",
        "default" => "Padrão",
        "native" => "Nativo",
        "ultra_quality" => "Ultra qualidade",
        "quality" => "Qualidade",
        "balanced" => "Equilibrado",
        "performance" => "Desempenho",
        "ultra_performance" => "Ultra desempenho",
        "low" => "Baixo",
        "medium" => "Médio",
        "high" => "Alto",
        "max" => "Máx",
        "full" => "Cheio",
        "fsr" => "FSR",
        "mvfg" => "MVFG",
        "jogo" => "Do jogo",
        "forte" => "Forte",
        "leve" => "Leve",
        "console" => "Console",
        "normal" => "Normal",
        "invertido" => "Invertido",
        "debug" => "Debug",
        other => other,
    };
    name.to_owned()
}

pub fn spec(key: &str) -> Option<&'static Spec> {
    GROUPS.iter().flat_map(|g| g.specs.iter()).find(|s| s.key == key)
}

/// options.ini as read: its lines, and the value of each key found.
pub struct Ini {
    lines: Vec<String>,
    pub values: Vec<(String, String)>,
}

/// The key and value of a `key = value` line, comments taken off.
fn key_value(line: &str) -> Option<(String, String)> {
    let bare = line.split([';', '#']).next().unwrap_or("").trim();
    let (k, v) = bare.split_once('=')?;
    let k = k.trim().to_ascii_lowercase();
    (!k.is_empty()).then(|| (k, v.trim().to_ascii_lowercase()))
}

impl Ini {
    pub fn parse(text: &str) -> Ini {
        let lines: Vec<String> = text.lines().map(str::to_owned).collect();
        let values = lines.iter().filter_map(|l| key_value(l)).collect();
        Ini { lines, values }
    }

    pub fn load(path: &Path) -> std::io::Result<Ini> {
        let bytes = std::fs::read(path)?;
        Ok(Ini::parse(&String::from_utf8_lossy(&bytes)))
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// The value the launcher uses: the file's, or its default.
    pub fn value(&self, key: &str) -> String {
        self.get(key).map(str::to_owned).or_else(|| spec(key).map(|s| s.default.to_owned())).unwrap_or_default()
    }

    /// The text with `changes` put in: a key's line keeps its place and its comment,
    /// a key not in the file is added at the end.
    pub fn render(&self, changes: &[(String, String)]) -> String {
        let mut out = Vec::with_capacity(self.lines.len() + changes.len());
        let mut done = vec![false; changes.len()];
        for line in &self.lines {
            let Some((key, _)) = key_value(line) else {
                out.push(line.clone());
                continue;
            };
            match changes.iter().position(|(k, _)| *k == key) {
                Some(i) => {
                    let comment = line.find([';', '#']).map(|at| format!(" {}", &line[at..])).unwrap_or_default();
                    out.push(format!("{key} = {}{comment}", changes[i].1));
                    done[i] = true;
                }
                None => out.push(line.clone()),
            }
        }
        for (i, (k, v)) in changes.iter().enumerate() {
            if !done[i] {
                out.push(format!("{k} = {v}"));
            }
        }
        let mut text = out.join("\r\n");
        text.push_str("\r\n");
        text
    }

    /// Writes the file with `changes`, keeping a copy of the one before as options.ini.antes-app.
    pub fn save(&self, path: &Path, changes: &[(String, String)]) -> std::io::Result<()> {
        if path.exists() {
            let _ = std::fs::copy(path, path.with_extension("ini.antes-app"));
        }
        let tmp = path.with_extension("ini.novo");
        std::fs::write(&tmp, self.render(changes))?;
        std::fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_comments_and_adds_missing_keys() {
        let ini = Ini::parse("; cabecalho\nvrs = off ; liga o VRS\n\nnitidez=on\n");
        assert_eq!(ini.get("vrs"), Some("off"));
        assert_eq!(ini.value("chuva"), "off");
        let text = ini.render(&[("vrs".into(), "on".into()), ("chuva".into(), "on".into())]);
        assert_eq!(text, "; cabecalho\r\nvrs = on ; liga o VRS\r\n\r\nnitidez=on\r\nchuva = on\r\n");
    }

    #[test]
    fn a_search_finds_with_no_accents_and_by_any_word() {
        let hits = |q: &str| GROUPS.iter().flat_map(|g| g.specs).filter(|s| s.matches(q)).map(|s| s.key).collect::<Vec<_>>();
        assert!(hits("geracao de quadros").contains(&"frame_generation"));
        assert!(hits("VRS").contains(&"vrs"));
        assert_eq!(hits("stream_budget"), ["stream_budget"]);
        assert!(hits("batata").is_empty());
    }

    #[test]
    fn every_key_is_one_launch_ps1_knows() {
        let known = "frame_rate stream_budget wave_lanes kept_mips_mb resolution antilag2 fsr_fg_version audio_gain \
                     audio_convolve upscaler_mode frame_generation frame_generator texture_detail coherent_views alias_reuse stream_loan \
                     audio_thread nitidez ritmo nitidez_vetores vrs turbo resolucao_dinamica raio_x chuva frame_generation_min \
                     perfil_grafico anisotropia trainer gpu_debug dstorage_workers dstorage_staging_mb pipeline_workers async_compute \
                     diagnostico log_memoria";
        for g in GROUPS {
            for s in g.specs {
                assert!(known.split_whitespace().any(|k| k == s.key), "{}", s.key);
            }
        }
    }
}
