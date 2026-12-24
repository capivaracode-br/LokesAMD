//! How a session of the game went and how it ended, told from its log, and the list of the last ones
//! (logs\partidas.txt), so two of them can be compared after their logs are gone.

use crate::logs::Summary;
use std::path::Path;

/// How many sessions the list keeps.
const KEPT: usize = 40;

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
            End::Broke => "O erro está no fim desta página. Se repetir no mesmo lugar, mande o resumo e o log.",
            End::Cut => "O log acaba sem aviso. Ou o jogo foi fechado à força, ou o PC desligou.",
            End::PowerLoss => "O Windows anotou que o PC desligou sem aviso depois desta partida. Costuma ser queda de luz, fonte fraca ou calor, e não as opções do jogo.",
            End::Open => "",
        }
    }
}

/// Why the game broke, where its place is a known one (docs/troubleshooting-and-crashes.md), and what to do.
pub fn cause(log: &Summary) -> Option<&'static str> {
    if log.no_memory {
        return Some("Faltou memória virtual no Windows. Veja em Ajuda, Checar o PC.");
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
}

impl Session {
    /// Of a log, unless nothing was played and nothing went wrong.
    pub fn of(log: &Summary) -> Option<Session> {
        let start = log.first.clone()?;
        let fps = log.fps_stats().map(|s| s.0);
        if fps.is_none() && !matches!(log.end, End::Driver | End::Broke) {
            return None;
        }
        Some(Session { start, played: log.played(), fps: fps.unwrap_or(0.0), shown: log.shown(), late: log.late(), end: log.end })
    }

    fn line(&self) -> String {
        let opt = |v: Option<f64>, n: usize| v.map_or("-".to_owned(), |v| format!("{v:.n$}"));
        format!("{}\t{:.0}\t{:.2}\t{}\t{}\t{}", self.start, self.played, self.fps, opt(self.shown, 1), opt(self.late, 4), self.end.word())
    }

    fn read(line: &str) -> Option<Session> {
        let f: Vec<&str> = line.trim().split('\t').collect();
        let [start, played, fps, shown, late, end] = f.as_slice() else { return None };
        epoch(start)?;
        Some(Session {
            start: (*start).to_owned(),
            played: played.parse().ok()?,
            fps: fps.parse().ok()?,
            shown: shown.parse().ok(),
            late: late.parse().ok(),
            end: End::of(end),
        })
    }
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
    let y = if m <= 2 { y - 1 } else { y };
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let days = y.div_euclid(400) * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    Some(days * 86_400 + n(11..13)? * 3600 + n(14..16)? * 60 + n(17..19)?)
}

/// "23/12 às 22:15" of a log's UTC time, `offset` minutes from it.
pub fn when(stamp: &str, offset: i64) -> String {
    let Some(t) = epoch(stamp).map(|t| t + offset * 60) else { return stamp.to_owned() };
    let (_, m, d) = crate::manage::civil(t.div_euclid(86_400));
    let s = t.rem_euclid(86_400);
    format!("{d:02}/{m:02} às {:02}:{:02}", s / 3600, s / 60 % 60)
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

/// The session as text, to be pasted where help is asked for: no folder, no user's name.
pub fn report(log: &Summary, end: End, card: &str, options: &str) -> String {
    let mut out = vec![format!("Lokes v{}", env!("CARGO_PKG_VERSION"))];
    if !card.is_empty() {
        out.push(format!("Placa: {card}"));
    }
    out.push(format!("Opções: {options}"));
    if let Some((avg, low, _)) = log.fps_stats() {
        out.push(format!("Jogado: {}", lasted(log.played())));
        out.push(format!("fps reais: {} (pior trecho {})", dec(avg), dec(low)));
    }
    if let Some(shown) = log.shown() {
        let late = log.late().map_or(String::new(), |l| format!(" ({}% atrasados)", dec(l * 100.0)));
        out.push(format!("fps na tela: {shown:.0}{late}"));
    }
    if let Some((used, budget)) = log.memory {
        out.push(format!("Memória da placa: até {} de {} GB", dec(f64::from(used) / 1024.0), dec(f64::from(budget) / 1024.0)));
    }
    out.push(format!("Travadas: {}", log.hitches.len()));
    out.push(format!("Fim: {}", end.short()));
    if let Some((code, module, place)) = &log.crash {
        out.push(format!("Erro: {code} em {module}+0x{place}"));
    }
    if let Some(why) = cause(log) {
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
        assert!(report(&log, log.end, "", "").contains("Erro: 0x80000003 em larp-image-b99f876b74d4a77f.dll+0x3e42541"));
        let other = parse(&format!("{PLAYED}larp: unhandled exception 0xc0000005 at larp-image-b99f.dll+0x1234, thread 3\n"));
        assert_eq!((cause(&other), other.crash.unwrap().2.as_str()), (None, "1234"));
        assert!(cause(&parse(&format!("{PLAYED}x: O arquivo de paginação é muito pequeno (os error 1455)\n"))).unwrap().contains("memória virtual"));
    }

    #[test]
    fn a_session_is_measured_in_the_world() {
        let s = Session::of(&parse(PLAYED)).unwrap();
        assert_eq!((s.fps, s.shown, s.late, s.played), (27.0, Some(90.0), Some(0.0375), 5.0));
        assert_eq!(parse(PLAYED).memory, Some((6435, 7068)));
        // The menu alone is no session; a crash in it is.
        assert_eq!(Session::of(&parse(CLOSED)), None);
        assert_eq!(Session::of(&parse(REMOVED)).unwrap().end, End::Driver);
    }

    #[test]
    fn the_list_keeps_one_line_a_session() {
        let dir = std::env::temp_dir().join(format!("lokes-partidas-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("partidas.txt");
        let s = Session::of(&parse(PLAYED)).unwrap();
        note(&file, Session { end: End::PowerLoss, ..s.clone() });
        note(&file, Session { start: "2026-12-25T00:00:00".into(), ..s.clone() });
        // Read again from its log, which cannot tell.
        let all = note(&file, s);
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].start.as_str(), all[1].end), ("2026-12-25T00:00:00", End::PowerLoss));
        assert_eq!(list(&file), all);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn times_are_the_players() {
        assert_eq!(when("2026-12-24T01:15:13", -180), "23/12 às 22:15");
        assert_eq!(when("2027-01-01T02:00:00", -180), "31/12 às 23:00");
        assert_eq!([lasted(40.0), lasted(1300.0), lasted(3900.0)], ["40 s", "21 min", "1 h 05"]);
    }

    #[test]
    fn the_report_is_ready_to_paste() {
        let log = parse(PLAYED);
        let r = report(&log, log.end, "RX 7600", "Qualidade");
        assert!(r.contains("fps reais: 27,0 (pior trecho 26,0)") && r.contains("fps na tela: 90 (3,8% atrasados)") && r.contains("até 6,3 de 6,9 GB"), "{r}");
    }
}
