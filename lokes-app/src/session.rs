//! How a session of the game went and how it ended, told from its log, and the list of the last ones
//! (logs\partidas.txt), so two of them can be compared after their logs are gone. launch.ps1 writes the options of each
//! beside its log (logs\play.opcoes): with them the list tells what each mode gave on this PC.

use crate::logs::Summary;
use crate::options;
use std::path::Path;

/// How many sessions the list keeps, and in how many points each one's frame rate.
const KEPT: usize = 60;
const POINTS: usize = 48;

/// How a log ends.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum End {
    /// The window was closed and the title ended.
    Normal,
    /// The card's driver stopped answering or was reset.
    Driver,
    /// The game or the layer broke.
    Broke,
    /// The log stops with nothing said: the PC went off, or the game was killed.
    #[default]
    Cut,
    /// As [`End::Cut`], and Windows says the PC went off with no shutdown after it.
    PowerLoss,
    /// Still being written.
    Open,
}

impl End {
    const ALL: [(End, &'static str); 6] = [
        (End::Normal, "normal"),
        (End::Driver, "driver"),
        (End::Broke, "erro"),
        (End::Cut, "cortado"),
        (End::PowerLoss, "energia"),
        (End::Open, "aberto"),
    ];

    fn word(self) -> &'static str {
        End::ALL.iter().find(|(e, _)| *e == self).map_or("cortado", |(_, w)| w)
    }

    fn of(word: &str) -> End {
        End::ALL.iter().find(|(_, w)| *w == word).map_or(End::Cut, |(e, _)| *e)
    }

    pub fn bad(self) -> bool {
        !matches!(self, End::Normal | End::Open)
    }

    /// In a few words.
    pub fn short(self) -> &'static str {
        match self {
            End::Normal => "Fechou normal",
            End::Driver => "O driver da placa caiu",
            End::Broke => "O jogo deu erro",
            End::Cut => "Parou de repente",
            End::PowerLoss => "O PC desligou",
            End::Open => "Ainda aberto",
        }
    }

    /// What it means, and what to do.
    pub fn advice(self) -> &'static str {
        match self {
            End::Normal => "",
            End::Driver => "A placa parou de responder e o Windows reiniciou o driver. Uma vez só pode ser azar. Se repetir, tire o overclock, atualize o driver e ligue o Debug da GPU nas Opções antes de abrir de novo.",
            End::Broke => "O erro está nos detalhes técnicos, no fim desta página. Se repetir no mesmo lugar, monte o zip em Ajuda e mande.",
            End::Cut => "O log acaba sem aviso. Ou o jogo foi fechado à força, ou o PC desligou.",
            End::PowerLoss => "O Windows anotou que o PC desligou sem aviso depois desta partida. Costuma ser queda de luz, fonte fraca ou calor, e não as opções do jogo.",
            End::Open => "",
        }
    }
}

/// Why the game broke, where its place is a known one (docs/troubleshooting-and-crashes.md), and what to do.
pub fn cause(log: &Summary) -> Option<&'static str> {
    if log.no_memory {
        return Some("Faltou memória virtual no Windows. A página Ajuda diz como resolver.");
    }
    let (_, module, place) = log.crash.as_ref()?;
    if module.starts_with("larp-image") {
        return Some(match place.as_str() {
            "3e42541" => "Falta um arquivo do jogo: data\\ttdb\\graphics\\ttdb_graphics.ttpf. Copie o jogo de novo para a pasta dele.",
            "2237178" | "2237320" => "O appdata0.rpf falta, está estragado ou não está junto do game_scarlett_master.exe. Confira a pasta do jogo.",
            "1ce6e13" | "29defb1" => "Um arquivo .rpf do jogo está estragado, mesmo que o tamanho pareça certo. Copie o jogo de novo.",
            "247af2d" => "O jogo não aceitou a resolução. Volte Resolução para o padrão nas Opções.",
            "2219650" => "No Series S o upscaler não pode ser Nativo. Troque para Qualidade nas Opções.",
            "2215c35" | "23cf683" => "O jogo ficou 30 segundos parado e se fechou, em geral preparando shaders. É só abrir de novo: o que já ficou pronto não se perde.",
            _ => return None,
        });
    }
    (module == "amdxc64.dll").then_some("Quem parou foi o driver da AMD. Atualize ou reinstale o driver.")
}

/// One line of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    /// The log's first time, UTC: `2026-12-24T01:15:13`. What tells one session from another.
    pub start: String,
    /// Seconds in the world.
    pub played: f64,
    pub fps: f64,
    /// Pictures a second on the screen, with frame generation on.
    pub shown: Option<f64>,
    /// The share of the pictures that came late.
    pub late: Option<f64>,
    pub end: End,
    /// options.ini's own words: the options it was played with, without those at their defaults. `serie` (S or X) is
    /// always there; nothing is, where they are not known.
    pub options: Vec<(String, String)>,
    /// Its frame rate in the world, from its start to its end.
    pub line: Vec<f32>,
}

/// `key=value` pairs, one after another.
pub fn pairs(text: &str) -> Vec<(String, String)> {
    let part = |p: &str| p.split_once('=').map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_owned()));
    text.split([';', '\n']).filter_map(part).filter(|(k, v)| !k.is_empty() && !v.is_empty()).collect()
}

impl Session {
    /// Of a log and the options beside it, unless nothing was played and nothing went wrong.
    pub fn of(log: &Summary, options: Vec<(String, String)>) -> Option<Session> {
        let start = log.first.clone()?;
        let fps = log.fps_stats().map(|s| s.0);
        if fps.is_none() && !matches!(log.end, End::Driver | End::Broke) {
            return None;
        }
        Some(Session { start, played: log.played(), fps: fps.unwrap_or(0.0), shown: log.shown(), late: log.late(), end: log.end, options, line: log.line(POINTS) })
    }

    fn line(&self) -> String {
        let opt = |v: Option<f64>, n: usize| v.map_or("-".to_owned(), |v| format!("{v:.n$}"));
        let or = |s: String| if s.is_empty() { "-".to_owned() } else { s };
        let options = or(self.options.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(";"));
        let points = or(self.line.iter().map(|v| format!("{v:.0}")).collect::<Vec<_>>().join(","));
        format!("{}\t{:.0}\t{:.2}\t{}\t{}\t{}\t{options}\t{points}", self.start, self.played, self.fps, opt(self.shown, 1), opt(self.late, 4), self.end.word())
    }

    fn read(line: &str) -> Option<Session> {
        let f: Vec<&str> = line.trim().split('\t').collect();
        // (The last two came later than the others.)
        let [start, played, fps, shown, late, end, more @ ..] = f.as_slice() else { return None };
        epoch(start)?;
        Some(Session {
            start: (*start).to_owned(),
            played: played.parse().ok()?,
            fps: fps.parse().ok()?,
            shown: shown.parse().ok(),
            late: late.parse().ok(),
            end: End::of(end),
            options: more.first().map(|o| pairs(o)).unwrap_or_default(),
            line: more.get(1).map(|l| l.split(',').filter_map(|v| v.parse().ok()).collect()).unwrap_or_default(),
        })
    }

    /// The value `key` had, where the options are known.
    pub fn value(&self, key: &str) -> Option<&str> {
        let own = self.options.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        own.or_else(|| options::spec(key).filter(|_| !self.options.is_empty()).map(|s| s.default))
    }

    /// The mode it was played in: one of options::PRESETS.
    pub fn mode(&self) -> Option<&'static str> {
        options::PRESETS.iter().find(|p| p.values.iter().all(|(k, v)| self.value(k) == Some(*v))).map(|p| p.name)
    }
}

/// What a mode gave on this PC as Series S or X: the mean frame rate of its last five sessions of two minutes or more,
/// the longer ones counting more, and how many they are.
pub fn gave(all: &[Session], mode: &str, series_s: bool) -> Option<(f64, usize)> {
    let serie = if series_s { "S" } else { "X" };
    let of: Vec<&Session> = all.iter().filter(|s| s.played >= 120.0 && s.fps > 0.0 && s.value("serie") == Some(serie) && s.mode() == Some(mode)).take(5).collect();
    let time: f64 = of.iter().map(|s| s.played).sum();
    (time > 0.0).then(|| (of.iter().map(|s| s.fps * s.played).sum::<f64>() / time, of.len()))
}

/// The options that are not the same in two sessions: each one's name, what it was in `before` and what it is in
/// `after`. None where either's are not known.
pub fn changes(before: &Session, after: &Session) -> Option<Vec<(String, String, String)>> {
    if before.options.is_empty() || after.options.is_empty() {
        return None;
    }
    let mut keys: Vec<&str> = before.options.iter().chain(&after.options).map(|(k, _)| k.as_str()).collect();
    keys.sort_unstable();
    keys.dedup();
    let name = |k: &str| match k {
        "serie" => "Xbox".to_owned(),
        _ => options::spec(k).map_or(k.to_owned(), |s| s.label.to_owned()),
    };
    let say = |k: &str, v: Option<&str>| match (k, v) {
        ("serie", Some(v)) => format!("Series {v}"),
        (_, v) => options::shown(v.unwrap_or("-")),
    };
    Some(keys.into_iter().map(|k| (k, before.value(k), after.value(k))).filter(|(_, a, b)| a != b).map(|(k, a, b)| (name(k), say(k, a), say(k, b))).collect())
}

/// The list, the newest first.
pub fn list(file: &Path) -> Vec<Session> {
    let text = std::fs::read(file).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let mut all: Vec<Session> = text.lines().filter_map(Session::read).collect();
    all.sort_by(|a, b| b.start.cmp(&a.start));
    all
}

/// Puts `s` in the list, over what it said of the same session, and gives the list back. A session known to have
/// ended by a power loss stays so when its log is read again.
pub fn note(file: &Path, mut s: Session) -> Vec<Session> {
    let mut all = list(file);
    if let Some(at) = all.iter().position(|o| o.start == s.start) {
        if all[at].end == End::PowerLoss && s.end == End::Cut {
            s.end = End::PowerLoss;
        }
        if s.options.is_empty() {
            s.options = all[at].options.clone();
        }
        if all[at].line() == s.line() {
            return all;
        }
        all.remove(at);
    }
    all.push(s);
    all.sort_by(|a, b| b.start.cmp(&a.start));
    all.truncate(KEPT);
    let text: String = all.iter().map(|s| s.line() + "\n").collect();
    // Beside it and then over it: a power loss midway leaves the old list whole.
    let new = file.with_extension("novo");
    if std::fs::write(&new, text).is_ok() {
        let _ = std::fs::rename(&new, file);
    }
    all
}

/// Seconds since 1970 of `2026-12-24T01:15:13`.
fn epoch(stamp: &str) -> Option<i64> {
    let n = |r: std::ops::Range<usize>| stamp.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    Some(crate::manage::days(y, m, d) * 86_400 + n(11..13)? * 3600 + n(14..16)? * 60 + n(17..19)?)
}

/// "hoje às 22:15", "ontem às 22:15", "23/12 às 22:15" of a log's UTC time, `offset` minutes from it, seen on `today`
/// (days since 1970).
pub fn when(stamp: &str, offset: i64, today: i64) -> String {
    let Some(t) = epoch(stamp).map(|t| t + offset * 60) else { return stamp.to_owned() };
    let (days, s) = (t.div_euclid(86_400), t.rem_euclid(86_400));
    let day = match today - days {
        0 => "hoje".to_owned(),
        1 => "ontem".to_owned(),
        _ => {
            let (_, m, d) = crate::manage::civil(days);
            format!("{d:02}/{m:02}")
        }
    };
    format!("{day} às {:02}:{:02}", s / 3600, s / 60 % 60)
}

/// "21 min", "1 h 05", "40 s".
pub fn lasted(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    match s {
        0..=59 => format!("{s} s"),
        60..=3599 => format!("{} min", s / 60),
        _ => format!("{} h {:02}", s / 3600, s / 60 % 60),
    }
}

/// "26,3".
pub fn dec(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}

/// The options of a session in words: its mode, the Xbox, and what is not the mode's.
fn options_said(s: &Session) -> String {
    let mode = s.mode();
    let mut out = vec![mode.unwrap_or("Personalizado").to_owned()];
    out.extend(s.value("serie").map(|v| format!("Series {v}")));
    let of_mode = |k: &str| mode.is_some() && options::PRESETS[0].values.iter().any(|(p, _)| *p == k);
    let rest = s.options.iter().filter(|(k, _)| k != "serie" && !of_mode(k));
    out.extend(rest.map(|(k, v)| format!("{}: {}", options::spec(k).map_or(k.as_str(), |s| s.label), options::shown(v))));
    out.join(", ")
}

/// The session as text, to be pasted where help is asked for: no folder, no user's name. `log`: while it is there.
pub fn report(s: &Session, log: Option<&Summary>, card: &str) -> String {
    let mut out = vec![format!("Lokes v{}", env!("CARGO_PKG_VERSION"))];
    if !card.is_empty() {
        out.push(format!("Placa: {card}"));
    }
    if !s.options.is_empty() {
        out.push(format!("Opções: {}", options_said(s)));
    }
    if let Some((drawn, shown)) = log.and_then(|l| l.drawn.as_ref()) {
        out.push(format!("Imagem: {drawn} para {shown}"));
    }
    if s.fps > 0.0 {
        out.push(format!("Jogado: {}", lasted(s.played)));
        let low = log.and_then(|l| l.fps_stats()).map_or(String::new(), |f| format!(" (pior trecho {})", dec(f.1)));
        out.push(format!("fps reais: {}{low}", dec(s.fps)));
    }
    if let Some(shown) = s.shown {
        let late = s.late.map_or(String::new(), |l| format!(" ({}% atrasados)", dec(l * 100.0)));
        out.push(format!("fps na tela: {shown:.0}{late}"));
    }
    if let Some(log) = log {
        if let Some((used, budget)) = log.memory {
            out.push(format!("Memória da placa: até {} de {} GB", dec(f64::from(used) / 1024.0), dec(f64::from(budget) / 1024.0)));
        }
        out.push(format!("Travadas: {}", log.world_hitches().len()));
    }
    out.push(format!("Fim: {}", s.end.short()));
    if let Some((code, module, place)) = log.and_then(|l| l.crash.as_ref()) {
        out.push(format!("Erro: {code} em {module}+0x{place}"));
    }
    if let Some(why) = log.and_then(cause) {
        out.push(format!("Motivo provável: {why}"));
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logs::parse;

    const PLAYED: &str = "2026-12-24T01:15:13.2Z  INFO larp_gpu::host: 26.0 fps, 40.1 ms/frame (8.9 ms preparing), 5858 draws/frame\n\
        2026-12-24T01:15:13.3Z  INFO larp_gpu::host:   card memory, the system's count: the card's own in use 6435 MB of a budget of 7068 MB, the PC's\n\
        2026-12-24T01:15:14.2Z  INFO larp_gpu::dlssfg: frame generation shown: 90.0 pictures/s (285 generated, 100 the title's, 15 late and left out); between\n\
        2026-12-24T01:15:18.2Z  INFO larp_gpu::host: 28.0 fps, 40.1 ms/frame (8.9 ms preparing), 5858 draws/frame\n";
    const CLOSED: &str = "2026-12-24T01:20:03.5Z  INFO larp_hle::modules::lifecycle: title: constraining then suspending (window closed)\n";
    const REMOVED: &str = "2026-12-23T21:40:20.5Z ERROR larp_gpu::host: host GPU device removed after 11 submissions\n";

    #[test]
    fn tells_how_it_ended() {
        assert_eq!(parse(PLAYED).end, End::Cut);
        assert_eq!(parse(&format!("{PLAYED}{CLOSED}")).end, End::Normal);
        assert_eq!(parse(&format!("{PLAYED}{REMOVED}{CLOSED}")).end, End::Driver);
        assert_eq!(parse(&format!("{PLAYED}thread 'main' panicked at x.rs:1\n")).end, End::Broke);
        // Something broke and was got over: the player closed it.
        assert_eq!(parse(&format!("{PLAYED}thread 'x' panicked at x.rs:1\n{CLOSED}")).end, End::Normal);
    }

    #[test]
    fn a_known_place_says_why_it_broke() {
        let log = parse(&format!("{PLAYED}larp: unhandled exception 0x80000003 at larp-image-b99f876b74d4a77f.dll+0x3e42541\n"));
        assert_eq!(log.end, End::Broke);
        assert!(cause(&log).unwrap().contains("ttdb_graphics.ttpf"));
        let s = Session::of(&log, vec![]).unwrap();
        assert!(report(&s, Some(&log), "").contains("Erro: 0x80000003 em larp-image-b99f876b74d4a77f.dll+0x3e42541"));
        let other = parse(&format!("{PLAYED}larp: unhandled exception 0xc0000005 at larp-image-b99f.dll+0x1234, thread 3\n"));
        assert_eq!((cause(&other), other.crash.unwrap().2.as_str()), (None, "1234"));
        assert!(cause(&parse(&format!("{PLAYED}x: O arquivo de paginação é muito pequeno (os error 1455)\n"))).unwrap().contains("memória virtual"));
    }

    #[test]
    fn a_session_is_measured_in_the_world() {
        let s = Session::of(&parse(PLAYED), vec![]).unwrap();
        assert_eq!((s.fps, s.shown, s.late, s.played), (27.0, Some(90.0), Some(0.0375), 5.0));
        assert_eq!(parse(PLAYED).memory, Some((6435, 7068)));
        // The menu alone is no session; a crash in it is.
        assert_eq!(Session::of(&parse(CLOSED), vec![]), None);
        assert_eq!(Session::of(&parse(REMOVED), vec![]).unwrap().end, End::Driver);
    }

    #[test]
    fn the_list_keeps_one_line_a_session() {
        let dir = std::env::temp_dir().join(format!("lokes-partidas-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("partidas.txt");
        let s = Session::of(&parse(PLAYED), vec![]).unwrap();
        note(&file, Session { end: End::PowerLoss, ..s.clone() });
        note(&file, Session { start: "2026-12-25T00:00:00".into(), ..s.clone() });
        // Read again from its log, which cannot tell.
        let all = note(&file, s.clone());
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].start.as_str(), all[1].end), ("2026-12-25T00:00:00", End::PowerLoss));
        assert_eq!(list(&file), all);
        // A list from before it had options and points.
        std::fs::write(&file, "2026-12-23T22:57:30\t2060\t26.20\t92.1\t0.0290\tenergia\n").unwrap();
        let old = list(&file);
        assert_eq!((old.len(), old[0].end, old[0].options.len(), old[0].line.len(), old[0].mode()), (1, End::PowerLoss, 0, 0, None));
        // What it was played with is kept when its log is read again without it.
        note(&file, Session { options: pairs("serie=S;vrs=on"), ..s.clone() });
        let all = note(&file, Session { fps: 28.0, ..s });
        assert_eq!((all[0].fps, all[0].value("vrs"), all[0].value("nitidez"), all[0].value("x")), (28.0, Some("on"), Some("on"), None));
        assert_eq!(list(&file), all);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn each_mode_says_what_it_gave() {
        let s = |start: u32, played: f64, fps: f64, options: &str| Session { start: format!("2026-12-{start:02}T00:00:00"), played, fps, shown: None, late: None, end: End::Normal, options: pairs(options), line: vec![] };
        const EVEN: &str = "serie=S;upscaler_mode=balanced;vrs=on;perfil_grafico=leve";
        let all = [
            s(20, 300.0, 30.0, EVEN),
            s(19, 900.0, 26.0, EVEN),
            s(18, 50.0, 99.0, EVEN),
            s(17, 600.0, 22.0, "serie=S;upscaler_mode=quality;perfil_grafico=console"),
            s(16, 600.0, 18.0, "serie=X;upscaler_mode=balanced;vrs=on;perfil_grafico=leve"),
            s(15, 600.0, 40.0, ""),
        ];
        assert_eq!(all.iter().map(Session::mode).collect::<Vec<_>>(), [Some("Equilibrado"), Some("Equilibrado"), Some("Equilibrado"), Some("Qualidade"), Some("Equilibrado"), None]);
        assert_eq!(gave(&all, "Equilibrado", true), Some((27.0, 2)));
        assert_eq!(gave(&all, "Equilibrado", false), Some((18.0, 1)));
        assert_eq!(gave(&all, "Desempenho", true), None);
        let said: Vec<String> = changes(&all[3], &all[4]).unwrap().into_iter().map(|(n, a, b)| format!("{n}: {a}, {b}")).collect();
        assert_eq!(said, ["Perfil gráfico: Console, Leve", "Xbox: Series S, Series X", "Modo do upscaler: Qualidade, Equilibrado", "VRS (sombreamento variável): Desligado, Ligado"]);
        assert_eq!(changes(&all[3], &all[5]), None);
        assert_eq!(changes(&all[0], &all[1]), Some(vec![]));
    }

    #[test]
    fn times_are_the_players() {
        let new_year = crate::manage::days(2027, 1, 1);
        assert_eq!(when("2026-12-24T01:15:13", -180, new_year), "23/12 às 22:15");
        assert_eq!(when("2027-01-01T02:00:00", -180, new_year), "ontem às 23:00");
        assert_eq!(when("2027-01-01T04:05:00", -180, new_year), "hoje às 01:05");
        assert_eq!([lasted(40.0), lasted(1300.0), lasted(3900.0)], ["40 s", "21 min", "1 h 05"]);
    }

    #[test]
    fn the_report_is_ready_to_paste() {
        let log = parse(PLAYED);
        let s = Session::of(&log, pairs("serie=S;upscaler_mode=quality;perfil_grafico=console;frame_generation=4x")).unwrap();
        let r = report(&s, Some(&log), "RX 7600");
        assert!(r.contains("Opções: Qualidade, Series S, Geração de quadros: 4x\n"), "{r}");
        assert!(r.contains("fps reais: 27,0 (pior trecho 26,0)") && r.contains("fps na tela: 90 (3,8% atrasados)") && r.contains("até 6,3 de 6,9 GB"), "{r}");
    }
}
