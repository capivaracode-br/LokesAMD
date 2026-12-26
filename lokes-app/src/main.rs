//! Lokes: the launcher app of the AMD port of larp. It lives in the package's
//! folder (beside series-s.cmd) and does what the .cmd files and options.ini
//! do, in windows: play, change the options, run the VIrage benchmark and
//! compare runs, and read the last session's log.
//!
//! GPL-3.0-or-later, like larp. Credits in CREDITOS.txt.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod bench;
mod cachedir;
mod cena;
mod checkup;
mod games;
mod keys;
mod live;
mod logs;
mod manage;
mod options;
mod pack;
mod page_bench;
mod page_help;
mod page_news;
mod page_options;
mod page_play;
mod page_saves;
mod page_sessions;
mod prefs;
mod session;
mod sketch;
mod system;
mod ui;
mod window;

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Vec2};
use live::{Doing, Live};
use ui::*;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

/// What [`Running`] says of the game, and the window's name.
const GAME: &str = "Jogo";
const LOGO_NAME: &str = "Lokes";

/// The room at the window's left, of the bars and the pages alike.
const MARGIN: f32 = 40.0;
/// And over each page.
const TOP: f32 = 30.0;

/// Seconds since 1970 on the PC's clock, and the days of them.
fn today() -> i64 {
    system::local_seconds().div_euclid(86_400)
}

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Jogar,
    Opcoes,
    Partidas,
    Saves,
    Benchmark,
    Ajuda,
}

/// A program the app started: the game or the benchmark, in its own console.
struct Running {
    what: &'static str,
    child: Child,
    since: Instant,
}

/// A change of game asked for.
#[derive(Clone, PartialEq)]
enum Change {
    Begin,
    GoTo(String),
}

struct App {
    root: PathBuf,
    page: Page,
    message: Option<(String, bool)>,
    /// When the message on screen came up.
    message_at: Option<(String, Instant)>,
    running: Option<Running>,
    /// What the game being played is doing.
    live: Live,
    prefs: prefs::Prefs,
    /// The open page and tab, and when they opened: a page fades in.
    opened: (Page, usize, Instant),
    /// When the animations' clock last moved.
    ticked: Instant,
    /// The share of the shaders the window's name says.
    told: Option<u64>,
    /// The bay behind the window, and its hour (window.rs).
    bay: cena::Bay,
    sky: window::Sky,
    /// The logo, for the bar at the top.
    logo: Option<egui::TextureHandle>,
    ctx: egui::Context,
    series_s: bool,
    intro: bool,
    /// The news are open over the page (page_news.rs).
    news: bool,
    // Opções
    /// The tab open: 0 the modes and profiles, then options::GROUPS, then the launcher's own.
    tab: usize,
    search: String,
    ini: Option<options::Ini>,
    edits: Vec<(String, String)>,
    /// The option explained at the side.
    about: Option<&'static str>,
    // Benchmark
    runs: Vec<bench::Run>,
    base: usize,
    compare: usize,
    // Partidas
    /// The log of the last game and of the one before it, and when each began.
    logs: [Option<logs::Summary>; 2],
    /// The last sessions, the newest first (session.rs).
    sessions: Vec<session::Session>,
    /// The session open, and the one drawn behind it, by when they began.
    open_session: Option<String>,
    beside: Option<String>,
    technical: bool,
    /// The session whose log stops short that Windows is asked about, and its answer: whether the PC went off.
    asked: Option<String>,
    went_off: std::sync::Arc<std::sync::Mutex<Option<(session::Session, bool)>>>,
    // What is needed to play
    game_dir: Option<String>,
    cache_bytes: u64,
    /// The shaders on their way to another folder.
    moving: Option<cachedir::Moving>,
    /// The folder picked for them.
    picked_cache: std::sync::Arc<std::sync::Mutex<Option<Option<PathBuf>>>>,
    // Ajuda
    /// The check-up's answers, once they are in, and whether it was asked for.
    checked: std::sync::Arc<std::sync::Mutex<Option<Vec<checkup::Item>>>>,
    checking: bool,
    all_checks: bool,
    keys: Vec<keys::Key>,
    /// The file to send for help, being made and then where it is.
    packing: std::sync::Arc<std::sync::Mutex<Option<Result<PathBuf, String>>>>,
    packed: bool,
    /// This PC and the newest release, as the background lookups find them.
    found: system::Shared,
    /// The folder the picker returned (Some(None): cancelled), while it is open.
    picked: std::sync::Arc<std::sync::Mutex<Option<Option<PathBuf>>>>,
    picking: bool,
    // Saves and profiles (manage.rs)
    backups: Vec<manage::Entry>,
    profiles: Vec<manage::Entry>,
    profile_name: String,
    /// The games that wait, and the one to begin or go to once confirmed (games.rs).
    others: Vec<(String, u64)>,
    game_name: String,
    confirm_game: Option<Change>,
    /// A restore asked for, waiting for its confirmation.
    confirm_restore: Option<PathBuf>,
    /// The update asked for once: the next click installs it.
    confirm_update: bool,
    /// The app closes (the update runs).
    closing: bool,
}

/// The package's folder: the app's own when it has bin\launch.ps1, its parent when the app is in bin\,
/// or the folder given as the first argument.
fn find_root() -> PathBuf {
    if let Some(arg) = std::env::args_os().nth(1) {
        return PathBuf::from(arg);
    }
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_owned)).unwrap_or_else(|| PathBuf::from("."));
    if exe_dir.join("bin").join("launch.ps1").exists() {
        exe_dir
    } else if exe_dir.join("launch.ps1").exists() {
        exe_dir.parent().map(Path::to_owned).unwrap_or(exe_dir)
    } else {
        exe_dir
    }
}

impl App {
    fn new(cc: &eframe::CreationContext, root: PathBuf) -> App {
        let egui_ctx = &cc.egui_ctx;
        theme(egui_ctx);
        let prefs = prefs::Prefs::load(&root);
        let bay = cena::Bay::new(egui_ctx, cc.gl.as_ref());
        if let Some(why) = &bay.failed {
            let _ = std::fs::write(root.join("logs").join("lokes-cenario.txt"), format!("Lokes {}: {why}\r\n", env!("CARGO_PKG_VERSION")));
        }
        let mut app = App {
            sky: window::Sky::new(&prefs),
            prefs,
            bay,
            page: Page::Jogar,
            message: None,
            message_at: None,
            running: None,
            live: Live::start(PathBuf::new()),
            opened: (Page::Jogar, 0, Instant::now()),
            ticked: Instant::now(),
            told: None,
            logo: eframe::icon_data::from_png_bytes(LOGO_PNG).ok().map(|icon| {
                let image = egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
                egui_ctx.load_texture("logo", image, egui::TextureOptions::LINEAR)
            }),
            ctx: egui_ctx.clone(),
            series_s: true,
            intro: false,
            news: false,
            tab: 0,
            search: String::new(),
            ini: None,
            edits: Vec::new(),
            about: None,
            runs: Vec::new(),
            base: 1,
            compare: 0,
            logs: [None, None],
            sessions: session::list(&root.join("logs").join("partidas.txt")),
            open_session: None,
            beside: None,
            technical: false,
            asked: None,
            went_off: Default::default(),
            game_dir: None,
            cache_bytes: 0,
            moving: None,
            picked_cache: Default::default(),
            checked: Default::default(),
            checking: false,
            all_checks: false,
            keys: Vec::new(),
            packing: Default::default(),
            packed: false,
            found: system::start({
                let ctx = egui_ctx.clone();
                move || ctx.request_repaint()
            }),
            picked: Default::default(),
            picking: false,
            backups: Vec::new(),
            profiles: Vec::new(),
            profile_name: String::new(),
            others: Vec::new(),
            game_name: String::new(),
            confirm_game: None,
            confirm_restore: None,
            confirm_update: false,
            closing: false,
            root,
        };
        // LOKES_PAGE=opcoes|partidas|saves|benchmark|ajuda|novidades: open on that page (for a shortcut of its own).
        // "opcoes:2" opens the third tab.
        let page = std::env::var("LOKES_PAGE").unwrap_or_default();
        let (page, tab) = page.split_once(':').unwrap_or((&page, ""));
        app.tab = tab.parse::<usize>().unwrap_or(0).min(options::GROUPS.len() + 1);
        app.news = page == "novidades";
        app.page = match page {
            "opcoes" => Page::Opcoes,
            "partidas" | "logs" => Page::Partidas,
            "saves" => Page::Saves,
            "benchmark" => Page::Benchmark,
            "ajuda" => Page::Ajuda,
            _ => Page::Jogar,
        };
        app.reload_options();
        app.reload_runs();
        app.reload_logs(false);
        app.reload_setup();
        if !app.root.join("bin").join("launch.ps1").exists() {
            app.message = Some((
                format!("Não achei bin\\launch.ps1 em {}. Coloque o Lokes.exe na pasta do pacote (ao lado do series-s.cmd).", app.root.display()),
                true,
            ));
        }
        app
    }

    fn ini_path(&self) -> PathBuf {
        self.root.join("options.ini")
    }

    fn reload_options(&mut self) {
        self.ini = options::Ini::load(&self.ini_path()).ok();
        self.edits.clear();
    }

    fn reload_runs(&mut self) {
        self.runs = bench::list(&self.root.join("bench"));
        self.compare = 0;
        self.base = usize::from(self.runs.len() > 1);
    }

    /// The game's folder from game-dir.txt, and how much of the shader cache there is.
    fn reload_setup(&mut self) {
        self.game_dir = std::fs::read_to_string(self.root.join("game-dir.txt"))
            .ok()
            .map(|s| s.trim().trim_start_matches('\u{feff}').to_owned())
            .filter(|s| !s.is_empty());
        self.cache_bytes = dir_size(&cachedir::folder(&self.root), 3);
        self.keys = keys::read(&self.root);
        self.backups = manage::backups(&self.root);
        self.profiles = manage::profiles(&self.root);
        self.others = games::others(&self.root);
    }

    /// The game's folder from Windows' own folder dialog, on a thread so the app keeps drawing; where it has
    /// no dialog (the Linux this is tested on), configure.cmd.
    fn pick_folder(&mut self) {
        #[cfg(windows)]
        {
            if self.picking {
                return;
            }
            self.picking = true;
            let picked = self.picked.clone();
            std::thread::spawn(move || {
                let dir = rfd::FileDialog::new().set_title("Pasta do jogo (a que tem o game_scarlett_master.exe)").pick_folder();
                *picked.lock().unwrap() = Some(dir);
            });
        }
        #[cfg(not(windows))]
        self.configure();
    }

    /// What the folder dialog returned: the game's folder written to game-dir.txt, as configure.cmd does.
    fn poll_picked(&mut self) {
        let Some(dir) = self.picked.lock().unwrap().take() else { return };
        self.picking = false;
        let Some(dir) = dir else { return };
        match game_folder(&dir) {
            Some(game) => match std::fs::write(self.root.join("game-dir.txt"), game.display().to_string()) {
                Ok(()) => {
                    self.message = Some((format!("Pasta do jogo: {}", game.display()), false));
                    self.reload_setup();
                }
                Err(e) => self.message = Some((format!("Não consegui gravar o game-dir.txt: {e}"), true)),
            },
            None => self.message = Some((format!("Não achei o game_scarlett_master.exe em {} (nem nas pastas logo abaixo).", dir.display()), true)),
        }
    }

    /// The recommended settings for this PC, once it is known.
    fn recommended(&self) -> Option<(system::Pc, system::Recommended)> {
        let pc = self.found.lock().unwrap().pc.clone()?;
        let r = system::recommend(&pc);
        Some((pc, r))
    }

    /// Whether the options are the recommended ones now.
    fn is_recommended(&self, r: &system::Recommended) -> bool {
        let preset = options::PRESETS.iter().find(|p| p.name == r.preset);
        self.series_s == r.series_s
            && preset.is_some_and(|p| p.values.iter().all(|(k, v)| self.value(k) == *v))
            && r.extra.iter().all(|(k, v)| self.value(k) == *v)
    }

    fn apply_recommended(&mut self, r: &system::Recommended) {
        if let Some(p) = options::PRESETS.iter().find(|p| p.name == r.preset) {
            for (k, v) in p.values {
                self.set(k, (*v).to_owned());
            }
        }
        for (k, v) in &r.extra {
            self.set(k, (*v).to_owned());
        }
        self.series_s = r.series_s;
        self.message = Some((format!("Recomendado aplicado: {} no {}. Salve nas Opções ou é salvo ao jogar.", r.preset, if r.series_s { "Series S" } else { "Series X" }), false));
    }

    /// The update in one click: the script next to the app, run in a console of its own; the app closes so
    /// that its files can be replaced.
    fn update_now(&mut self, tag: &str, zip: &str) {
        let script = manage::update_script(&self.root, zip, tag, std::process::id());
        let path = self.root.join("lokes-update.ps1");
        if let Err(e) = std::fs::write(&path, script) {
            self.message = Some((format!("Não consegui escrever o script de atualização: {e}"), true));
            return;
        }
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(&path).current_dir(&self.root);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0000_0010);
        }
        match cmd.spawn() {
            Ok(_) => self.closing = true,
            Err(e) => self.message = Some((format!("Não consegui abrir a atualização: {e}"), true)),
        }
    }

    /// configure.cmd in a console of its own, to choose the game's folder: where there is no folder
    /// dialog ([`Self::pick_folder`]; on Windows the dialog is used).
    #[cfg_attr(windows, allow(dead_code))]
    fn configure(&mut self) {
        let mut cmd = Command::new("cmd");
        cmd.args(["/c", "configure.cmd"]).current_dir(&self.root);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0000_0010);
        }
        match cmd.spawn() {
            Ok(child) => self.running = Some(Running { what: "Configuração", child, since: Instant::now() }),
            Err(e) => self.message = Some((format!("Não consegui abrir o configure.cmd: {e}"), true)),
        }
    }

    /// Reads the two logs there are, and puts their sessions in the list. `over`: the app saw the game end.
    fn reload_logs(&mut self, over: bool) -> Option<session::Session> {
        for (i, name) in ["play.log", "play-anterior.log"].into_iter().enumerate() {
            self.logs[i] = self.read_log(name);
        }
        self.note_session(1, true);
        self.note_session(0, over)
    }

    fn sessions_file(&self) -> PathBuf {
        self.root.join("logs").join("partidas.txt")
    }

    /// Puts the session of a log (0 the last one, 1 the one before) in the list. `over`: it is known to have ended; else a
    /// log written to a moment ago may be of a game still open.
    fn note_session(&mut self, which: usize, over: bool) -> Option<session::Session> {
        let log = self.logs[which].as_ref()?;
        let beside = ["play.opcoes", "play-anterior.opcoes"][which];
        let options = std::fs::read_to_string(self.root.join("logs").join(beside)).map(|t| session::pairs(&t)).unwrap_or_default();
        let last = log.last.clone().unwrap_or_default();
        let mut s = session::Session::of(log, options)?;
        let err = std::fs::metadata(self.root.join("logs").join("play.log.err")).and_then(|m| m.modified()).ok();
        let fresh = err.and_then(|t| t.elapsed().ok()).is_some_and(|age| age < Duration::from_secs(60));
        if s.end == session::End::Cut && !over && fresh {
            s.end = session::End::Open;
        }
        self.sessions = session::note(&self.sessions_file(), s.clone());
        if let Some(known) = self.sessions.iter().find(|k| k.start == s.start) {
            s = known.clone();
        }
        // Windows knows whether the PC went off; the answer takes a second or two.
        if s.end == session::End::Cut && self.asked.as_ref() != Some(&s.start) {
            self.asked = Some(s.start.clone());
            let (s, answer, ctx) = (s.clone(), self.went_off.clone(), self.ctx.clone());
            std::thread::spawn(move || {
                let off = system::went_off_after(&last);
                *answer.lock().unwrap() = Some((s, off));
                ctx.request_repaint();
            });
        }
        Some(s)
    }

    /// The log of a session, while it is still there.
    fn log_of(&self, start: &str) -> Option<&logs::Summary> {
        self.logs.iter().flatten().find(|l| l.first.as_deref() == Some(start))
    }

    /// A session as text, on the clipboard.
    fn copy_report(&mut self, s: &session::Session) {
        let card = self.found.lock().unwrap().pc.as_ref().map(|pc| pc.gpu.clone()).unwrap_or_default();
        self.ctx.copy_text(session::report(s, self.log_of(&s.start), &card));
        self.message = Some(("Resumo copiado. É só colar no Discord.".to_owned(), false));
    }

    fn read_log(&self, name: &str) -> Option<logs::Summary> {
        let path = self.root.join("logs").join(name);
        // A session whose console was closed first left its lines in the .err beside it (launch.ps1 joins them at the end).
        let rest = if name == "play.log" { "play.log.err" } else { "play-anterior.err" };
        std::fs::read(&path).ok().map(|mut b| {
            b.extend(std::fs::read(path.with_file_name(rest)).unwrap_or_default());
            logs::parse(&String::from_utf8_lossy(&b))
        })
    }

    /// Value shown for `key`: the edit, else the file's, else the default.
    fn value(&self, key: &str) -> String {
        if let Some((_, v)) = self.edits.iter().find(|(k, _)| k == key) {
            return v.clone();
        }
        self.ini.as_ref().map(|i| i.value(key)).unwrap_or_else(|| options::spec(key).map(|s| s.default.to_owned()).unwrap_or_default())
    }

    fn set(&mut self, key: &str, value: String) {
        let file = self.ini.as_ref().map(|i| i.value(key)).unwrap_or_default();
        self.edits.retain(|(k, _)| k != key);
        if value != file {
            self.edits.push((key.to_owned(), value));
        }
    }

    fn launch(&mut self, what: &'static str, extra: &[&str]) {
        if self.running.is_some() || self.moving.is_some() {
            return;
        }
        if !self.edits.is_empty() {
            self.save_options();
        }
        if what == GAME && self.prefs.backup {
            // (No saves yet, or a full disk: no reason not to play.)
            let _ = manage::auto_backup(&self.root);
            self.backups = manage::backups(&self.root);
        }
        let script = self.root.join("bin").join("launch.ps1");
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(&script).args(extra).current_dir(&self.root);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
            cmd.creation_flags(CREATE_NEW_CONSOLE);
        }
        match cmd.spawn() {
            Ok(child) => {
                self.running = Some(Running { what, child, since: Instant::now() });
            }
            Err(e) => self.message = Some((format!("Não consegui abrir o PowerShell: {e}"), true)),
        }
    }

    fn save_options(&mut self) {
        let path = self.ini_path();
        let result = match &self.ini {
            Some(ini) => ini.save(&path, &self.edits),
            None => options::Ini::parse("").save(&path, &self.edits),
        };
        match result {
            Ok(()) => {
                self.reload_options();
                self.message = Some(("Opções salvas. Elas valem na próxima vez que o jogo abrir.".to_owned(), false));
            }
            Err(e) => self.message = Some((format!("Não consegui salvar o options.ini: {e}"), true)),
        }
    }

    fn poll(&mut self) {
        if self.running.as_ref().is_some_and(|r| r.what == GAME) {
            self.live.look();
        }
        let answer = self.went_off.lock().unwrap().take();
        if let Some((s, true)) = answer {
            self.sessions = session::note(&self.sessions_file(), session::Session { end: session::End::PowerLoss, ..s });
        }
        let Some(r) = &mut self.running else { return };
        let Ok(Some(status)) = r.child.try_wait() else { return };
        let (what, lasted, code) = (r.what, r.since.elapsed(), status.code().unwrap_or(-1));
        self.running = None;
        self.reload_setup();
        if what == "Benchmark" {
            self.reload_runs();
            return;
        }
        let ended = self.reload_logs(true);
        if what != GAME {
            return;
        }
        self.open_session = ended.as_ref().map(|s| s.start.clone());
        if let Some(s) = ended.filter(|s| s.end.bad()) {
            let why = self.log_of(&s.start).and_then(session::cause).unwrap_or(s.end.advice());
            self.message = Some((format!("{}. {why}", s.end.short()), true));
        } else if code != 0 && lasted < Duration::from_secs(20) {
            // The launch script says why in its own window, which is gone by now.
            self.message = Some(("O jogo não chegou a abrir. A página Ajuda checa o PC. Para ler o motivo, abra pelo series-s.cmd.".to_owned(), true));
        }
    }

    /// The preset the options match now.
    fn preset(&self) -> Option<&'static str> {
        options::PRESETS.iter().find(|p| p.values.iter().all(|(k, v)| self.value(k) == *v)).map(|p| p.name)
    }

    fn use_preset(&mut self, preset: &options::Preset) {
        for (k, v) in preset.values {
            self.set(k, (*v).to_owned());
        }
    }

    /// Whether every step before the first game is done.
    fn all_set(&self) -> bool {
        self.game_dir.is_some() && self.cache_bytes > SHADERS_READY
    }

    /// What the game being played is doing, while it is open.
    fn doing(&self) -> Option<Doing> {
        self.running.as_ref().filter(|r| r.what == GAME).map(|_| self.live.doing)
    }

    fn play(&mut self) {
        let mut args = Vec::new();
        if self.series_s {
            args.push("-SeriesS");
        }
        if self.intro {
            args.push("-Intro");
        }
        self.live = Live::start(self.root.join("logs").join("play.log.err"));
        self.launch(GAME, &args);
        self.page = Page::Jogar;
    }

    /// The page's title and the line under it.
    fn title(ui: &mut egui::Ui, title: &str, sub: &str) {
        ui.add_space(TOP);
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.label(heading(title, 40.0, Color32::WHITE));
        ui.add(egui::Label::new(text(sub, 15.0, DIM)).wrap());
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.add_space(18.0);
    }

    /// A line of a page: `lead` wide free on the left (its rect is returned), name and help, and its control,
    /// centred, in the `right` pixels on the right.
    fn row(ui: &mut egui::Ui, lead: f32, right: f32, name: &str, changed: bool, help: &str, control: impl FnOnce(&mut egui::Ui)) -> Rect {
        let width = ui.available_width();
        let room = (width - lead - right - 24.0).max(80.0);
        let title = ui.painter().layout(name.to_owned(), semi(15.0), TEXT, room);
        let sub = (!help.is_empty()).then(|| ui.painter().layout(help.to_owned(), egui::FontId::proportional(13.0), DIM, room));
        let words = title.size().y + sub.as_ref().map_or(0.0, |g| g.size().y + 2.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, words.max(36.0) + 20.0), Sense::hover());
        let at = Pos2::new(rect.left() + lead, rect.center().y - words / 2.0);
        let end = title.size();
        ui.painter().galley(at, title, TEXT);
        if changed {
            ui.painter().circle_filled(Pos2::new(at.x + end.x + 10.0, at.y + end.y / 2.0 + 1.0), 3.5, PINK);
        }
        if let Some(sub) = sub {
            ui.painter().galley(at + Vec2::new(0.0, end.y + 2.0), sub, DIM);
        }
        let side = Rect::from_min_max(Pos2::new(rect.right() - right, rect.top()), rect.max);
        control(&mut ui.new_child(egui::UiBuilder::new().max_rect(side).layout(egui::Layout::right_to_left(egui::Align::Center))));
        rect
    }

}

/// "12:31", "1:02:09".
fn clock_of(t: Duration) -> String {
    let s = t.as_secs();
    if s < 3600 { format!("{}:{:02}", s / 60, s % 60) } else { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }
}

/// "89.834".
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// The logo (assets/lokes-128.png): the window's icon and the sidebar's mark.
const LOGO_PNG: &[u8] = include_bytes!("../assets/lokes-128.png");

/// `dir` when it holds game_scarlett_master.exe, else the folder right under it that does.
fn game_folder(dir: &Path) -> Option<PathBuf> {
    const EXE: &str = "game_scarlett_master.exe";
    if dir.join(EXE).is_file() {
        return Some(dir.to_owned());
    }
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.join(EXE).is_file())
}

/// The bytes of the files under `dir`, `depth` folders down.
/// "1,4 GB", "820 KB": bytes for people.
fn human_bytes(b: u64) -> String {
    let b = b as f64;
    if b >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} GB", b / (1024.0 * 1024.0 * 1024.0)).replace('.', ",")
    } else if b >= 1024.0 * 1024.0 {
        format!("{:.1} MB", b / (1024.0 * 1024.0)).replace('.', ",")
    } else {
        format!("{:.0} KB", (b / 1024.0).max(1.0))
    }
}

fn dir_size(dir: &Path, depth: u32) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() && depth > 0 => dir_size(&e.path(), depth - 1),
            Ok(m) if m.is_file() => m.len(),
            _ => 0,
        })
        .sum()
}

/// A folder, file or web address, in Explorer or the browser.
fn open(path: &Path) {
    let _ = Command::new("explorer").arg(path).spawn();
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        set_glass(ctx, self.bay.glass(frame));
        self.show(ctx);
    }
}

/// The cache size from which the shaders count as translated.
const SHADERS_READY: u64 = 512 * 1024 * 1024;

/// A crash of the app writes what it was in logs\\lokes-erro.txt (the app has no console to say it in).
fn note_crashes(root: PathBuf) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let text = format!("Lokes {}\r\n{info}\r\n{}\r\n", env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture());
        let _ = std::fs::write(root.join("logs").join("lokes-erro.txt"), text);
        before(info);
    }));
}

fn main() -> eframe::Result {
    note_crashes(find_root());
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Lokes")
            .with_decorations(false)
            .with_icon(std::sync::Arc::new(eframe::icon_data::from_png_bytes(LOGO_PNG).unwrap_or_default()))
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([900.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native("Lokes", options, Box::new(|cc| Ok(Box::new(App::new(cc, find_root())))))
}
