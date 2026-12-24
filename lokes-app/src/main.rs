//! Lokes: the launcher app of the AMD port of larp. It lives in the package's
//! folder (beside series-s.cmd) and does what the .cmd files and options.ini
//! do, in windows: play, change the options, run the VIrage benchmark and
//! compare runs, and read the last session's log.
//!
//! GPL-3.0-or-later, like larp. Credits in CREDITOS.txt.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod bench;
mod cachedir;
mod checkup;
mod games;
mod keys;
mod live;
mod logs;
mod manage;
mod options;
mod session;
mod system;
mod ui;

use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use live::{Doing, Live};
use ui::*;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

/// What [`Running`] says of the game.
const GAME: &str = "Jogo";

/// The room at the window's left, of the bars and the pages alike.
const MARGIN: f32 = 40.0;

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Jogar,
    Opcoes,
    Benchmark,
    Logs,
    Saves,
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
    running: Option<Running>,
    /// What the game being played is doing.
    live: Live,
    /// The open page and tab, and when they opened: a page fades in.
    opened: (Page, usize, Instant),
    /// When the animations' clock last moved.
    ticked: Instant,
    last_exit: Option<String>,
    series_s: bool,
    intro: bool,
    // Opções
    /// The tab open: 0 the presets and profiles, then options::GROUPS.
    tab: usize,
    search: String,
    ini: Option<options::Ini>,
    edits: Vec<(String, String)>,
    // Benchmark
    runs: Vec<bench::Run>,
    base: usize,
    compare: usize,
    // Logs
    log_name: &'static str,
    log: Option<logs::Summary>,
    /// The last sessions, the newest first (session.rs).
    sessions: Vec<session::Session>,
    /// The session whose log stops short that Windows is asked about, and its answer: whether the PC went off.
    asked: Option<String>,
    went_off: std::sync::Arc<std::sync::Mutex<Option<(session::Session, bool)>>>,
    ctx: egui::Context,
    // Jogar's steps
    /// The steps are open though all are done.
    steps: bool,
    game_dir: Option<String>,
    cache_bytes: u64,
    /// The shaders on their way to another folder.
    moving: Option<cachedir::Moving>,
    /// The folder picked for them.
    picked_cache: std::sync::Arc<std::sync::Mutex<Option<Option<PathBuf>>>>,
    /// The check-up's answers, once they are in, and whether it was asked for.
    checked: std::sync::Arc<std::sync::Mutex<Option<Vec<checkup::Item>>>>,
    checking: bool,
    keys: Vec<keys::Key>,
    /// When the message on screen came up.
    message_at: Option<(String, Instant)>,
    /// The scenery behind the window.
    art: Option<Scenery>,
    /// The logo, for the bar at the top.
    logo: Option<egui::TextureHandle>,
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
    fn new(egui_ctx: &egui::Context, root: PathBuf) -> App {
        theme(egui_ctx);
        let mut app = App {
            root,
            page: Page::Jogar,
            message: None,
            running: None,
            live: Live::start(PathBuf::new()),
            opened: (Page::Jogar, 0, Instant::now()),
            ticked: Instant::now(),
            last_exit: None,
            series_s: true,
            intro: false,
            tab: 0,
            search: String::new(),
            ini: None,
            edits: Vec::new(),
            runs: Vec::new(),
            base: 1,
            compare: 0,
            log_name: "play.log",
            log: None,
            sessions: Vec::new(),
            asked: None,
            went_off: Default::default(),
            ctx: egui_ctx.clone(),
            game_dir: None,
            cache_bytes: 0,
            moving: None,
            picked_cache: Default::default(),
            checked: Default::default(),
            checking: false,
            keys: Vec::new(),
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
            message_at: None,
            steps: false,
            art: scenery(egui_ctx),
            logo: eframe::icon_data::from_png_bytes(LOGO_PNG).ok().map(|icon| {
                let image = egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
                egui_ctx.load_texture("logo", image, egui::TextureOptions::LINEAR)
            }),
        };
        // LOKES_PAGE=opcoes|benchmark|logs|saves: open on that page (for a shortcut of its own).
        // "opcoes:2" opens the third tab.
        let page = std::env::var("LOKES_PAGE").unwrap_or_default();
        let (page, tab) = page.split_once(':').unwrap_or((&page, ""));
        app.tab = tab.parse::<usize>().unwrap_or(0).min(options::GROUPS.len());
        app.page = match page {
            "opcoes" => Page::Opcoes,
            "benchmark" => Page::Benchmark,
            "logs" => Page::Logs,
            "saves" => Page::Saves,
            "ajuda" => Page::Ajuda,
            _ => Page::Jogar,
        };
        app.reload_options();
        app.reload_runs();
        app.note_session("play-anterior.log", false);
        app.note_session("play.log", false);
        app.reload_log();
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

    fn reload_log(&mut self) {
        self.log = self.read_log(self.log_name);
    }

    fn sessions_file(&self) -> PathBuf {
        self.root.join("logs").join("partidas.txt")
    }

    /// Puts the session of the log `name` in the list of the last ones. `over`: the app saw the game end; else a log
    /// written to a moment ago may be of a game still open.
    fn note_session(&mut self, name: &'static str, over: bool) -> Option<session::Session> {
        let log = self.read_log(name)?;
        let mut s = session::Session::of(&log)?;
        let err = std::fs::metadata(self.root.join("logs").join("play.log.err")).and_then(|m| m.modified()).ok();
        let fresh = err.and_then(|t| t.elapsed().ok()).is_some_and(|age| age < Duration::from_secs(60));
        if s.end == session::End::Cut && name == "play.log" && !over && fresh {
            s.end = session::End::Open;
        }
        self.sessions = session::note(&self.sessions_file(), s.clone());
        s.end = self.end_of(&log);
        // Windows knows whether the PC went off; the answer takes a second or two.
        if s.end == session::End::Cut && self.asked.as_ref() != Some(&s.start) {
            self.asked = Some(s.start.clone());
            let (s, answer, ctx) = (s.clone(), self.went_off.clone(), self.ctx.clone());
            let last = log.last.clone().unwrap_or_default();
            std::thread::spawn(move || {
                let off = system::went_off_after(&last);
                *answer.lock().unwrap() = Some((s, off));
                ctx.request_repaint();
            });
        }
        Some(s)
    }

    /// How the session of `log` ended: what the list knows of it, which may be more than its log says.
    fn end_of(&self, log: &logs::Summary) -> session::End {
        self.sessions.iter().find(|s| Some(&s.start) == log.first.as_ref()).map_or(log.end, |s| s.end)
    }

    /// The minutes from UTC to the player's time.
    fn utc_offset(&self) -> i64 {
        self.found.lock().unwrap().pc.as_ref().map_or(0, |pc| pc.utc_offset)
    }

    /// The session on screen as text, on the clipboard.
    fn copy_report(&mut self) {
        let Some(log) = &self.log else { return };
        let card = self.found.lock().unwrap().pc.as_ref().map(|pc| pc.gpu.clone()).unwrap_or_default();
        let options = format!("{}, imagem {}, quadros gerados {}", self.preset().unwrap_or("Personalizado"), options::shown(&self.value("upscaler_mode")), options::shown(&self.value("frame_generation")));
        self.ctx.copy_text(session::report(log, self.end_of(log), &card, &options));
        self.message = Some(("Resumo copiado. É só colar no Discord. As opções são as de agora.".to_owned(), false));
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
                self.message = Some((format!("{what}: aberto numa janela do PowerShell."), false));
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
                let n = self.edits.len();
                self.reload_options();
                self.message = Some((format!("options.ini salvo ({n} mudança(s)); o anterior ficou como options.ini.antes-app."), false));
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
        if let Some(r) = &mut self.running {
            if let Ok(Some(status)) = r.child.try_wait() {
                let mins = r.since.elapsed().as_secs() / 60;
                self.last_exit = Some(format!("{} terminou ({} min), código {}", r.what, mins, status.code().unwrap_or(-1)));
                let was_bench = r.what == "Benchmark";
                let was_game = r.what == GAME;
                self.running = None;
                self.reload_setup();
                if was_bench {
                    self.reload_runs();
                } else {
                    self.log_name = "play.log";
                    self.reload_log();
                }
                if was_game {
                    if let Some(s) = self.note_session("play.log", true).filter(|s| s.end.bad()) {
                        let why = self.log.as_ref().and_then(session::cause).unwrap_or(s.end.advice());
                        self.message = Some((format!("{}. {why}", s.end.short()), true));
                    }
                }
            }
        }
    }

    // ---- the window's bars ----

    /// The bar at the top, which also moves the window: the logo, the pages, the version, the window's buttons.
    fn header(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let full = ui.max_rect();
        let drag = ui.interact(full, egui::Id::new("drag-top"), Sense::click_and_drag());
        if drag.double_clicked() {
            let maxed = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maxed));
        } else if drag.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        let middle = full.center().y;
        let mark = Rect::from_center_size(Pos2::new(full.left() + MARGIN + 19.0, middle), Vec2::splat(38.0));
        if let Some(logo) = &self.logo {
            egui::Image::new((logo.id(), mark.size())).corner_radius(CornerRadius::same(9)).paint_at(ui, mark);
        }
        let name = ui.painter().text(Pos2::new(mark.right() + 10.0, middle), egui::Align2::LEFT_CENTER, "LOKES", black(20.0), Color32::WHITE);
        // The pages; the line under the open one slides from one to the other.
        let pages = [(Page::Jogar, "Jogar"), (Page::Opcoes, "Opções"), (Page::Saves, "Saves"), (Page::Benchmark, "Benchmark"), (Page::Logs, "Logs"), (Page::Ajuda, "Ajuda")];
        let mut x = name.right() + 26.0;
        let mut under = None;
        for (page, label) in pages {
            let g = ui.painter().layout_no_wrap(label.to_owned(), semi(15.0), TEXT);
            let cell = Rect::from_min_max(Pos2::new(x, full.top()), Pos2::new(x + g.size().x + 28.0, full.bottom()));
            x = cell.right();
            let resp = ui.interact(cell, egui::Id::new(("nav", label)), Sense::click());
            let on = page == self.page;
            if on {
                under = Some(cell.shrink2(Vec2::new(14.0, 0.0)));
            }
            let t = ctx.animate_bool_responsive(resp.id, on || resp.hovered() || resp.has_focus());
            let at = Pos2::new(cell.left() + 14.0, middle - g.size().y / 2.0);
            ui.painter().galley_with_override_text_color(at, g, if on { Color32::WHITE } else { lerp(DIM, TEXT, t) });
            // A dot: options changed and not saved yet.
            if page == Page::Opcoes && !self.edits.is_empty() {
                ui.painter().circle_filled(Pos2::new(cell.right() - 8.0, middle - 7.0), 3.5, PINK);
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.page = page;
            }
        }
        if let Some(cell) = under {
            let l = ctx.animate_value_with_time(egui::Id::new("nav-l"), cell.left(), 0.16);
            let w = ctx.animate_value_with_time(egui::Id::new("nav-w"), cell.width(), 0.16);
            ui.painter().rect_filled(Rect::from_min_size(Pos2::new(l, full.bottom() - 3.0), Vec2::new(w, 3.0)), 1.5, PINK);
        }
        window_buttons(ui, full);
        let side = Rect::from_min_max(Pos2::new(x, full.top()), Pos2::new(full.right() - 146.0, full.bottom()));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(side).layout(egui::Layout::right_to_left(egui::Align::Center)));
        ui.spacing_mut().item_spacing.x = 4.0;
        let (update, zip) = {
            let found = self.found.lock().unwrap();
            (found.update.clone(), found.update_zip.clone())
        };
        match &update {
            Some(tag) => {
                let label = if self.confirm_update { "Confirmar".to_owned() } else { format!("{} {tag}", if zip.is_some() { "Atualizar" } else { "Baixar" }) };
                if main_button(&mut ui, None, &label, Vec2::new(134.0, 34.0), true) {
                    match &zip {
                        Some(zip) if self.confirm_update => self.update_now(tag, zip),
                        Some(_) => {
                            self.confirm_update = true;
                            self.message = Some((
                                format!("Atualizar para {tag}: o Lokes fecha, baixa e instala sozinho, e abre de novo. Saves, cache, logs e options.ini ficam. Clique em Confirmar."),
                                false,
                            ));
                        }
                        None => open(Path::new(system::RELEASES)),
                    }
                }
            }
            None => {
                if link(&mut ui, concat!("v", env!("CARGO_PKG_VERSION"))) {
                    open(Path::new(system::RELEASES));
                }
            }
        }
        // (A narrow window with an update to offer has no room for it.)
        if ui.available_width() > 84.0 && link(&mut ui, "Créditos") {
            open(&self.root.join("CREDITOS.txt"));
        }
    }

    /// The bar at the foot, the same on every page: what is going on, and the play button.
    fn footer(&mut self, ui: &mut egui::Ui) {
        let full = ui.max_rect();
        let busy = self.running.is_some() || self.moving.is_some();
        let doing = self.running.as_ref().filter(|r| r.what == GAME).map(|_| self.live.doing);
        // The pipelines made so far, along the bar's top edge.
        if let Some(Doing::Shaders { made, of, .. }) = doing {
            let part = ui.ctx().animate_value_with_time(egui::Id::new("made"), made as f32 / of.max(1) as f32, 0.8);
            progress(ui.painter(), Rect::from_min_size(full.min, Vec2::new(full.width(), 3.0)), part);
        }
        let (first, second) = match (&self.running, doing) {
            (Some(r), Some(d)) => {
                let (first, second) = said(d);
                (first, if second.is_empty() { format!("Aberto há {}", clock_of(r.since.elapsed())) } else { second })
            }
            (Some(r), None) => (format!("{} rodando", r.what), format!("Há {}", clock_of(r.since.elapsed()))),
            _ if self.moving.is_some() => ("Movendo os shaders".to_owned(), "Espere terminar para jogar.".to_owned()),
            _ if self.game_dir.is_none() => ("Falta a pasta do jogo".to_owned(), "Escolha na página Jogar.".to_owned()),
            _ if !self.edits.is_empty() => {
                let n = self.edits.len();
                (if n == 1 { "1 mudança não salva".to_owned() } else { format!("{n} mudanças não salvas") }, "Jogar também salva.".to_owned())
            }
            _ => {
                let console = if self.series_s { "Series S" } else { "Series X" };
                let shaders = if self.cache_bytes > SHADERS_READY { "Shaders prontos" } else { "Primeira vez: 20 a 60 min preparando os shaders" };
                (format!("{} · {console}", self.preset().unwrap_or("Personalizado")), shaders.to_owned())
            }
        };
        let row = Rect::from_min_max(full.min + Vec2::new(MARGIN, 0.0), full.max - Vec2::new(24.0, 0.0));
        let p = ui.painter();
        p.text(Pos2::new(row.left(), row.center().y - 1.0), egui::Align2::LEFT_BOTTOM, first, semi(15.5), TEXT);
        p.text(Pos2::new(row.left(), row.center().y + 2.0), egui::Align2::LEFT_TOP, second, egui::FontId::proportional(13.5), DIM);
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
        let label = match (busy, doing) {
            (true, Some(Doing::Playing(_))) => "Jogando",
            (true, _) if self.moving.is_some() => "Espere",
            (true, _) => "Aberto",
            _ => "Jogar",
        };
        if main_button(&mut ui, (!busy).then_some(Icon::Play), label, Vec2::new(190.0, 50.0), self.game_dir.is_some() && !busy) {
            let mut args = Vec::new();
            if self.series_s {
                args.push("-SeriesS");
            }
            if self.intro {
                args.push("-Intro");
            }
            self.live = Live::start(self.root.join("logs").join("play.log.err"));
            self.launch(GAME, &args);
        }
        if !busy && !self.edits.is_empty() {
            ui.add_space(4.0);
            if button(&mut ui, None, "Salvar") {
                self.save_options();
            }
            if link(&mut ui, "Desfazer") {
                self.edits.clear();
            }
        }
    }

    // ---- pages ----

    /// The page's title and the line under it.
    fn title(ui: &mut egui::Ui, title: &str, sub: &str) {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(heading(title, 38.0, Color32::WHITE));
        ui.add(egui::Label::new(text(sub, 15.0, DIM)).wrap());
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.add_space(14.0);
    }

    /// The last message, floating at the top right: a good one leaves by itself, an error stays until closed.
    fn toast(&mut self, ctx: &egui::Context) {
        let Some((msg, bad)) = self.message.clone() else {
            self.message_at = None;
            return;
        };
        if self.message_at.as_ref().is_none_or(|(m, _)| *m != msg) {
            self.message_at = Some((msg.clone(), Instant::now()));
        }
        let age = self.message_at.as_ref().map_or(Duration::ZERO, |(_, t)| t.elapsed());
        // Long enough to be read.
        let life = Duration::from_millis(4000 + msg.chars().count() as u64 * 60);
        if !bad && age > life {
            self.message = None;
            return;
        }
        if !bad {
            ctx.request_repaint_after(life - age.min(life) + Duration::from_millis(20));
        }
        let color = if bad { BAD } else { GOOD };
        let mut close = false;
        egui::Area::new(egui::Id::new("toast")).order(egui::Order::Foreground).anchor(egui::Align2::RIGHT_TOP, Vec2::new(-24.0, 76.0)).show(ctx, |ui| {
            let frame = egui::Frame::default()
                .fill(RAISED)
                .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.6)))
                .corner_radius(CornerRadius::same(12))
                .shadow(egui::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(150) })
                .inner_margin(Margin::symmetric(16, 12));
            frame.show(ui, |ui| {
                ui.horizontal(|ui| {
                    info_icon(ui, color);
                    ui.scope(|ui| {
                        ui.set_max_width(330.0);
                        ui.add(egui::Label::new(text(&msg, 13.5, TEXT)).wrap());
                    });
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                    icon(ui.painter(), Icon::Close, r.center(), 14.0, if resp.hovered() { TEXT } else { DIM });
                    close = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
                });
            });
        });
        if close {
            self.message = None;
        }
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

    /// One of the steps before the first game: its badge, title and line under it, and the control on the right.
    #[allow(clippy::too_many_arguments)]
    fn step(ui: &mut egui::Ui, n: usize, done: bool, next: bool, title: &str, sub: &str, right: f32, control: impl FnOnce(&mut egui::Ui)) {
        let rect = App::row(ui, 42.0, right, title, false, sub, control);
        badge(ui.painter(), Pos2::new(rect.left() + 13.0, rect.center().y), n, done, next);
        divider(ui);
    }

    /// The preset the options match now.
    fn preset(&self) -> Option<&'static str> {
        options::PRESETS.iter().find(|p| p.values.iter().all(|(k, v)| self.value(k) == *v)).map(|p| p.name)
    }

    fn page_jogar(&mut self, ui: &mut egui::Ui) {
        if self.running.as_ref().is_some_and(|r| r.what == GAME) {
            self.now(ui);
        } else if self.all_set() && !self.steps {
            self.home(ui);
        } else {
            self.setup(ui);
        }
    }

    /// Whether every step before the first game is done.
    fn all_set(&self) -> bool {
        self.game_dir.is_some() && self.cache_bytes > SHADERS_READY
    }

    /// Jogar while the game is open: how far its shaders are, then its frame rate.
    fn now(&mut self, ui: &mut egui::Ui) {
        let open = self.running.as_ref().map_or(Duration::ZERO, |r| r.since.elapsed());
        match self.live.doing {
            Doing::Opening => numbers(ui, &[("aberto há", clock_of(open), TEXT)]),
            Doing::Shaders { made, of, left, .. } => {
                let part = made as f32 / of.max(1) as f32;
                ui.label(heading(format!("{:.0}%", (part * 100.0).floor()), 72.0, Color32::WHITE));
                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::hover());
                progress(ui.painter(), rect, part);
                ui.add_space(20.0);
                numbers(
                    ui,
                    &[
                        ("falta", left.map_or("calculando".to_owned(), live::wait), TEXT),
                        ("prontos", thousands(made), TEXT),
                        ("no total", thousands(of), TEXT),
                    ],
                );
            }
            Doing::Playing(fps) => {
                numbers(ui, &[("fps reais agora", fps.map_or("—".to_owned(), |f| format!("{f:.0}")), PINK), ("aberto há", clock_of(open), TEXT)]);
            }
        }
    }

    /// Jogar with everything ready: the modes, the console, the last session.
    fn home(&mut self, ui: &mut egui::Ui) {
        let best = self.recommended().map(|(_, r)| r.preset);
        let current = self.preset();
        ui.spacing_mut().item_spacing.y = 4.0;
        for preset in options::PRESETS {
            let (ic, about) = match preset.name {
                "Desempenho" => (Icon::Bolt, "Mais fps, imagem mais simples"),
                "Qualidade" => (Icon::Gem, "A imagem mais fiel ao Xbox, menos fps"),
                _ => (Icon::Scale, "O meio-termo entre os dois"),
            };
            let on = current == Some(preset.name);
            if choice(ui, ic, preset.name, about, (best == Some(preset.name)).then_some("pro teu PC"), on) && !on {
                self.use_preset(preset);
            }
        }
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let mut v = if self.series_s { "Series S" } else { "Series X" }.to_owned();
            if pills(ui, &["Series S", "Series X"], &mut v, |c| c.to_owned()) {
                self.series_s = v == "Series S";
            }
            ui.add_space(12.0);
            switch(ui, &mut self.intro);
            ui.label(text("Vídeo de abertura", 14.0, TEXT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if link(ui, "Configuração") {
                    self.steps = true;
                }
            });
        });
        // The last session, where the window has room for it.
        let Some((avg, low, _)) = self.log.as_ref().and_then(|l| l.fps_stats()) else { return };
        let Some(log) = self.log.as_ref().filter(|_| ui.available_height() > 116.0) else { return };
        // It stands on the bar at the foot.
        ui.add_space(ui.available_height() - 108.0);
        let end = self.end_of(log);
        let when = log.first.as_ref().map(|f| session::when(f, self.utc_offset())).unwrap_or_default();
        let (mut copy, mut more) = (false, false);
        ui.horizontal(|ui| {
            ended(ui, end);
            ui.label(text(format!("{when} · {} jogados", session::lasted(log.played())), 13.5, DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                more = link(ui, "Detalhes");
                copy = link(ui, "Copiar resumo");
            });
        });
        let first = if self.log_name == "play.log" { "fps na última sessão" } else { "fps na sessão anterior" };
        let mut all = vec![(first, format!("{avg:.0}"), PINK)];
        if let Some(shown) = log.shown() {
            all.push(("fps na tela", format!("{shown:.0}"), TEXT));
        }
        all.extend([
            ("pior trecho", format!("{low:.0}"), TEXT),
            ("tempo a 30+", format!("{:.0}%", log.share_at_least(29.5) * 100.0), TEXT),
            ("travadas", log.hitches.len().to_string(), TEXT),
        ]);
        numbers(ui, &all);
        if copy {
            self.copy_report();
        }
        if more {
            self.page = Page::Logs;
        }
    }

    fn use_preset(&mut self, preset: &options::Preset) {
        for (k, v) in preset.values {
            self.set(k, (*v).to_owned());
        }
    }

    /// The steps before the first game, one by one.
    fn setup(&mut self, ui: &mut egui::Ui) {
        let found = self.game_dir.is_some();
        let shaders = self.cache_bytes > SHADERS_READY;
        let rec = self.recommended();
        let on_rec = rec.as_ref().is_some_and(|(_, r)| self.is_recommended(r));
        divider(ui);
        let dir = self.game_dir.clone().unwrap_or_default();
        let (name, sub) = if found { ("Pasta do jogo", dir.as_str()) } else { ("Escolha a pasta do jogo", "A que tem o game_scarlett_master.exe.") };
        App::step(ui, 1, found, !found, name, sub, 160.0, |ui| {
            let clicked = if found { button(ui, None, "Trocar") } else { main_button(ui, None, if self.picking { "Escolhendo…" } else { "Escolher pasta" }, Vec2::new(150.0, 38.0), !self.picking) };
            if clicked {
                self.pick_folder();
            }
        });
        let console = if self.series_s { "Series S" } else { "Series X" };
        let sub = if self.series_s { "O certo para placas de 8 GB." } else { "Pede 12 GB de VRAM ou mais." };
        App::step(ui, 2, found, false, "Versão do Xbox", sub, 190.0, |ui| {
            let mut v = console.to_owned();
            if pills(ui, &["Series S", "Series X"], &mut v, |c| c.to_owned()) {
                self.series_s = v == "Series S";
            }
        });
        let sub = match (&rec, self.preset()) {
            (Some(_), _) if on_rec => "As recomendadas pro teu PC.".to_owned(),
            (Some((_, r)), Some(name)) if name == r.preset => format!("{name}, com ajustes teus."),
            (Some((_, r)), Some(name)) => format!("{name}. Pro teu PC: {}.", r.preset),
            (Some((_, r)), None) => format!("Personalizadas. Pro teu PC: {}.", r.preset),
            (None, name) => name.unwrap_or("Personalizadas").to_owned(),
        };
        let offer = rec.as_ref().filter(|_| !on_rec);
        App::step(ui, 3, found, false, "Opções", &sub, if offer.is_some() { 260.0 } else { 80.0 }, |ui| {
            if link(ui, "Ver") {
                self.page = Page::Opcoes;
            }
            if let Some((_, r)) = offer {
                if button(ui, None, "Usar recomendadas") {
                    self.apply_recommended(r);
                }
            }
        });
        let (name, sub) = if shaders {
            ("Shaders prontos", format!("{} no cache: os próximos inícios são rápidos.", human_bytes(self.cache_bytes)))
        } else {
            ("Prepare os shaders", "Aperte Jogar e deixe rodar: leva de 20 a 60 min, uma vez só.".to_owned())
        };
        App::step(ui, 4, shaders, found && !shaders, name, &sub, 0.0, |_| {});
        if self.all_set() {
            ui.add_space(12.0);
            if button(ui, None, "Voltar") {
                self.steps = false;
            }
        }
    }

    fn page_opcoes(&mut self, ui: &mut egui::Ui) {
        // The search, over the whole file.
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 200.0).min(520.0);
            let field = egui::TextEdit::singleline(&mut self.search)
                .hint_text(text("Buscar uma opção", 14.5, DIM))
                .desired_width(width)
                .margin(Margin { left: 38, right: 34, top: 9, bottom: 9 })
                .background_color(BG);
            let r = ui.add(field).rect;
            // (The rect is the text's, without the margin.)
            icon(ui.painter(), Icon::Search, Pos2::new(r.left() - 18.0, r.center().y), 15.0, DIM);
            if !self.search.is_empty() {
                let c = Pos2::new(r.right() + 16.0, r.center().y);
                let resp = ui.interact(Rect::from_center_size(c, Vec2::splat(26.0)), egui::Id::new("search-clear"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                icon(ui.painter(), Icon::Close, c, 11.0, if resp.hovered() { TEXT } else { DIM });
                if resp.clicked() {
                    self.search.clear();
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if link(ui, "Recarregar do arquivo") {
                    self.reload_options();
                }
            });
        });
        ui.add_space(8.0);
        let searching = !self.search.trim().is_empty();
        ui.horizontal_top(|ui| {
            let height = ui.available_height();
            ui.allocate_ui_with_layout(Vec2::new(178.0, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(178.0);
                self.categories(ui, searching);
            });
            ui.add_space(26.0);
            ui.vertical(|ui| {
                let id = if searching { "busca".to_owned() } else { format!("opcoes-{}", self.tab) };
                egui::ScrollArea::vertical().id_salt(id).max_height(height).auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(ui.available_width() - 16.0);
                    match self.tab.checked_sub(1).and_then(|g| options::GROUPS.get(g)) {
                        _ if searching => self.options_found(ui),
                        Some(group) => self.options_rows(ui, group.specs.iter()),
                        None => self.options_main(ui),
                    }
                    ui.add_space(16.0);
                });
            });
        });
    }

    /// The options' groups, down the side: the open one has the pink mark, and those changed say how many.
    fn categories(&mut self, ui: &mut egui::Ui, searching: bool) {
        ui.spacing_mut().item_spacing.y = 2.0;
        for (i, name) in ["Predefinições"].into_iter().chain(options::GROUPS.iter().map(|g| g.title)).enumerate() {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(178.0, 38.0), Sense::click());
            let on = i == self.tab && !searching;
            let t = ui.ctx().animate_bool_responsive(resp.id, on || resp.hovered() || resp.has_focus());
            let p = ui.painter();
            if on {
                p.rect_filled(rect, 8.0, RAISED);
                p.rect_filled(Rect::from_center_size(Pos2::new(rect.left() + 1.5, rect.center().y), Vec2::new(3.0, 20.0)), 1.5, PINK);
            }
            p.text(Pos2::new(rect.left() + 14.0, rect.center().y), egui::Align2::LEFT_CENTER, name, semi(14.5), lerp(DIM, TEXT, t));
            let changed = i.checked_sub(1).and_then(|g| options::GROUPS.get(g)).map_or(0, |g| g.specs.iter().filter(|s| self.edits.iter().any(|(k, _)| k == s.key)).count());
            if changed > 0 {
                p.text(Pos2::new(rect.right() - 14.0, rect.center().y), egui::Align2::RIGHT_CENTER, changed.to_string(), bold(13.5), PINK);
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.tab = i;
                self.search.clear();
            }
        }
    }

    /// What the search finds, under each group's name.
    fn options_found(&mut self, ui: &mut egui::Ui) {
        let mut none = true;
        for group in options::GROUPS {
            let hits: Vec<_> = group.specs.iter().filter(|s| s.matches(&self.search)).collect();
            if !hits.is_empty() {
                if !none {
                    ui.add_space(14.0);
                }
                none = false;
                ui.label(strong(group.title, 13.0, DIM));
                self.options_rows(ui, hits.into_iter());
            }
        }
        if none {
            ui.add_space(8.0);
            ui.label(strong("Nada com esse nome", 15.0, TEXT));
            ui.label(text("Tente a palavra que aparece no options.ini, como vrs ou turbo.", 13.5, DIM));
        }
    }

    /// Options, a line each.
    fn options_rows(&mut self, ui: &mut egui::Ui, specs: impl Iterator<Item = &'static options::Spec>) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let right = (ui.available_width() * 0.56).min(420.0);
        for spec in specs {
            let current = self.value(spec.key);
            let changed = self.edits.iter().any(|(k, _)| k == spec.key);
            let mut next = current.clone();
            App::row(ui, 0.0, right, spec.label, changed, spec.help, |ui| {
                match &spec.kind {
                    options::Kind::Choice(choices)
                        if choices.len() == 2 && choices.contains(&"on") && choices.contains(&"off") && (current == "on" || current == "off") =>
                    {
                        let mut on = current == "on";
                        if switch(ui, &mut on).changed() {
                            next = if on { "on" } else { "off" }.to_owned();
                        }
                    }
                    options::Kind::Choice(choices)
                        if choices.contains(&current.as_str())
                            && pills_width(ui, &choices.iter().map(|c| options::shown(c)).collect::<Vec<_>>()) <= right - 40.0 =>
                    {
                        pills(ui, choices, &mut next, options::shown);
                    }
                    options::Kind::Choice(choices) => {
                        egui::ComboBox::from_id_salt(spec.key).selected_text(options::shown(&current)).width(200.0).height(420.0).show_ui(ui, |ui| {
                            for c in choices.iter() {
                                ui.selectable_value(&mut next, (*c).to_owned(), options::shown(c));
                            }
                            if !choices.contains(&current.as_str()) {
                                ui.selectable_value(&mut next, current.clone(), current.as_str());
                            }
                        });
                    }
                    options::Kind::Text => {
                        ui.add(egui::TextEdit::singleline(&mut next).desired_width(140.0).margin(Margin::symmetric(12, 8)));
                    }
                }
                // Back to the default, where it is another value.
                if current != spec.default {
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                    icon(ui.painter(), Icon::Reload, r.center(), 13.0, if resp.hovered() || resp.has_focus() { TEXT } else { DIM });
                    let tip = format!("Voltar ao padrão ({})", options::shown(spec.default));
                    if resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        next = spec.default.to_owned();
                    }
                }
            });
            divider(ui);
            if next != current {
                self.set(spec.key, next.trim().to_ascii_lowercase());
            }
        }
    }

    /// The first group: the presets, what this PC is and what Lokes recommends for it, the profiles.
    fn options_main(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 4.0;
        let rec = self.recommended();
        let best = rec.as_ref().map(|(_, r)| r.preset);
        let current = self.preset();
        for p in options::PRESETS {
            let ic = match p.name {
                "Desempenho" => Icon::Bolt,
                "Qualidade" => Icon::Gem,
                _ => Icon::Scale,
            };
            if choice(ui, ic, p.name, p.help, (best == Some(p.name)).then_some("pro teu PC"), current == Some(p.name)) {
                self.use_preset(p);
            }
        }
        if current.is_none() {
            ui.add_space(4.0);
            ui.label(text("Agora está personalizado: não bate com nenhuma das três.", 13.0, DIM));
        }
        if let Some((pc, r)) = rec {
            section(ui, "Teu PC", "");
            divider(ui);
            let on = self.is_recommended(&r);
            let sub = format!("{:.0} GB de VRAM · {} GB de RAM · {} threads\n{}", pc.vram_mb as f64 / 1024.0, pc.ram_gb, pc.threads, r.why);
            App::row(ui, 0.0, 180.0, &pc.gpu, false, &sub, |ui| {
                if on {
                    ui.label(strong("Tudo no recomendado", 13.5, GOOD));
                } else if button(ui, None, "Usar recomendadas") {
                    self.apply_recommended(&r);
                }
            });
            divider(ui);
        }
        section(ui, "Perfis", "Guarde as opções de agora com um nome e troque num clique.");
        self.profiles_list(ui);
    }

    /// Profiles: the options saved under a name ("Benchmark", "Bonito", "Leve") and put back in a click.
    fn profiles_list(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.profile_name)
                    .hint_text(text("Nome do perfil", 14.0, DIM))
                    .desired_width(240.0)
                    .background_color(BG)
                    .margin(Margin::symmetric(12, 9)),
            );
            if button(ui, None, "Salvar perfil") {
                // What the page shows is what goes in: save first, then copy.
                self.save_options();
                match manage::save_profile(&self.root, &self.profile_name) {
                    Ok(path) => {
                        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                        self.message = Some((format!("Perfil \"{name}\" salvo."), false));
                        self.profile_name.clear();
                    }
                    Err(e) => self.message = Some((format!("Não salvei o perfil: {e}"), true)),
                }
                self.profiles = manage::profiles(&self.root);
            }
        });
        ui.add_space(6.0);
        let mut apply = None;
        let mut remove = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        for p in &self.profiles {
            divider(ui);
            App::row(ui, 0.0, 170.0, &p.name, false, "", |ui| {
                if button(ui, None, "Usar") {
                    apply = Some((p.name.clone(), p.path.clone()));
                }
                if link(ui, "Apagar") {
                    remove = Some(p.path.clone());
                }
            });
        }
        if let Some((name, path)) = apply {
            match manage::apply_profile(&self.root, &path) {
                Ok(()) => {
                    self.reload_options();
                    self.message = Some((format!("Perfil \"{name}\" em uso. O options.ini anterior ficou como options.ini.antes-perfil."), false));
                }
                Err(e) => self.message = Some((format!("Não apliquei o perfil: {e}"), true)),
            }
        }
        if let Some(path) = remove {
            // Deleting may be refused (no permission); then it says so.
            match std::fs::remove_file(&path) {
                Ok(()) => self.message = Some(("Perfil apagado.".to_owned(), false)),
                Err(e) => self.message = Some((format!("Não apaguei o perfil: {e}"), true)),
            }
            self.profiles = manage::profiles(&self.root);
        }
    }

    /// Saves: backups of the title's saves, put back with a backup of the ones there now first.
    fn page_saves(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 16.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            let data = manage::title_data(&self.root);
            let here = manage::size_of(&data.join("saves"));
            divider(ui);
            let sub = if here > 0 { format!("{} em data\\7952987A\\saves", human_bytes(here)) } else { "Nenhum ainda: jogue e salve uma vez.".to_owned() };
            App::row(ui, 0.0, 300.0, "Saves de agora", false, &sub, |ui| {
                if here > 0 && button(ui, Some(Icon::Disk), "Fazer backup") {
                    match manage::backup(&self.root, "") {
                        Ok(to) => {
                            let name = to.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                            self.message = Some((format!("Backup feito: backups\\{name}"), false));
                        }
                        Err(e) => self.message = Some((format!("Não fiz o backup: {e}"), true)),
                    }
                    self.backups = manage::backups(&self.root);
                }
                if link(ui, "Abrir pasta") {
                    open(&data.join("saves"));
                }
            });
            divider(ui);
            self.games_list(ui);
            section(ui, "Backups", "Feche o jogo antes de restaurar. Eles ficam na pasta backups, ao lado do Lokes.");
            ui.spacing_mut().item_spacing.y = 0.0;
            divider(ui);
            if self.backups.is_empty() {
                App::row(ui, 0.0, 0.0, "Nenhum backup ainda", false, "Faça um antes de testar uma versão nova ou mexer nas opções.", |_| {});
            }
            let mut restore = None;
            for b in &self.backups {
                let asked = self.confirm_restore.as_deref() == Some(b.path.as_path());
                let sub = if asked { "Os saves de agora vão antes para um backup próprio. Clique em Confirmar.".to_owned() } else { human_bytes(b.bytes) };
                App::row(ui, 0.0, 220.0, &b.name, false, &sub, |ui| {
                    let clicked = if asked { main_button(ui, None, "Confirmar", Vec2::new(112.0, 36.0), true) } else { button(ui, None, "Restaurar") };
                    if clicked {
                        restore = Some((b.path.clone(), asked));
                    }
                    if link(ui, "Abrir") {
                        open(&b.path);
                    }
                });
                divider(ui);
            }
            match restore {
                Some(_) if self.running.is_some() || games::open(&self.root) => {
                    self.confirm_restore = None;
                    self.message = Some(("Feche o jogo antes de restaurar.".to_owned(), true));
                }
                Some((path, true)) => {
                    self.confirm_restore = None;
                    match manage::restore(&self.root, &path) {
                        Ok(kept) => {
                            let name = kept.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                            self.message = Some((format!("Saves restaurados. Os de antes estão em backups\\{name}."), false));
                        }
                        Err(e) => self.message = Some((format!("Não restaurei: {e}"), true)),
                    }
                    self.backups = manage::backups(&self.root);
                }
                Some((path, false)) => self.confirm_restore = Some(path),
                None => {}
            }
        });
    }

    /// The game in play, the ones that wait, and a new one.
    fn games_list(&mut self, ui: &mut egui::Ui) {
        section(ui, "Seus jogos", "Comece do zero sem perder o de agora. Cada jogo guarda os saves dele, e trocar faz um backup antes.");
        ui.spacing_mut().item_spacing.y = 0.0;
        divider(ui);
        let current = games::current(&self.root);
        App::row(ui, 0.0, 120.0, &current, false, "É o que abre quando você aperta Jogar.", |ui| {
            ui.label(ui::strong("Em uso", 14.0, GOOD));
        });
        let mut asked = None;
        for (name, bytes) in &self.others {
            divider(ui);
            let sure = self.confirm_game == Some(Change::GoTo(name.clone()));
            let sub = if sure { format!("\"{current}\" fica guardado. Clique em Confirmar.") } else { human_bytes(*bytes) };
            App::row(ui, 0.0, 220.0, name, false, &sub, |ui| {
                let clicked = if sure { main_button(ui, None, "Confirmar", Vec2::new(112.0, 36.0), true) } else { button(ui, None, "Jogar este") };
                if clicked {
                    asked = Some((Change::GoTo(name.clone()), sure));
                }
            });
        }
        divider(ui);
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.game_name)
                    .hint_text(text("Nome do jogo novo", 14.0, DIM))
                    .desired_width(240.0)
                    .background_color(BG)
                    .margin(Margin::symmetric(12, 9)),
            );
            if field.changed() {
                self.confirm_game = None;
            }
            let sure = self.confirm_game == Some(Change::Begin);
            let clicked = if sure { main_button(ui, None, "Confirmar", Vec2::new(112.0, 36.0), true) } else { button(ui, None, "Começar do zero") };
            if clicked {
                asked = Some((Change::Begin, sure));
            }
            if sure {
                ui.label(text(format!("\"{current}\" fica guardado."), 13.5, DIM));
            }
        });
        let Some((change, sure)) = asked else { return };
        if self.running.is_some() || games::open(&self.root) {
            self.confirm_game = None;
            self.message = Some(("Feche o jogo antes de trocar.".to_owned(), true));
        } else if !sure {
            self.confirm_game = Some(change);
        } else {
            self.confirm_game = None;
            let done = match &change {
                Change::Begin => games::begin(&self.root, &self.game_name),
                Change::GoTo(name) => games::go_to(&self.root, name),
            };
            self.message = Some(match done {
                Ok(_) => {
                    self.game_name.clear();
                    (format!("Pronto: agora é \"{}\". \"{current}\" está guardado, e tem um backup dele.", games::current(&self.root)), false)
                }
                Err(e) => (format!("Não troquei: {e}"), true),
            });
            self.reload_setup();
        }
    }

    /// Asks for the check-up, on a thread: Windows takes a second or two to answer.
    fn check(&mut self) {
        if self.checking {
            return;
        }
        self.checking = true;
        let (root, game, ready) = (self.root.clone(), self.game_dir.clone().map(PathBuf::from), self.cache_bytes > SHADERS_READY);
        let (answer, ctx) = (self.checked.clone(), self.ctx.clone());
        *answer.lock().unwrap() = None;
        std::thread::spawn(move || {
            let cache = cachedir::folder(&root);
            let mut letters: Vec<char> = [Some('C'), checkup::letter(&cache), game.as_deref().and_then(checkup::letter)].into_iter().flatten().collect();
            letters.sort_unstable();
            letters.dedup();
            let windows = system::check(&letters);
            *answer.lock().unwrap() = Some(checkup::look(&root, game.as_deref(), &cache, ready, &windows));
            ctx.request_repaint();
        });
    }

    fn page_ajuda(&mut self, ui: &mut egui::Ui) {
        let answer = self.checked.lock().unwrap().clone();
        if answer.is_some() {
            self.checking = false;
        } else {
            self.check();
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 16.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            match &answer {
                None => {
                    divider(ui);
                    App::row(ui, 0.0, 0.0, "Checando o PC…", false, "", |_| {});
                }
                Some(all) => {
                    for i in all {
                        divider(ui);
                        let rect = App::row(ui, 24.0, 0.0, &i.name, false, &i.text, |_| {});
                        let color = match i.how {
                            checkup::How::Good => GOOD,
                            checkup::How::Watch => WARN,
                            checkup::How::Bad => BAD,
                        };
                        ui.painter().circle_filled(Pos2::new(rect.left() + 6.0, rect.center().y), 4.5, color);
                    }
                }
            }
            divider(ui);
            ui.add_space(12.0);
            if answer.is_some() && button(ui, Some(Icon::Reload), "Checar de novo") {
                *self.checked.lock().unwrap() = None;
            }
            self.cache_row(ui);
            section(ui, "O jogo pediu um botão?", "Ele mostra os do controle de Xbox. No teclado, aperte estas teclas. Para trocar: F10 no jogo, Controles.");
            ui.spacing_mut().item_spacing.y = 0.0;
            for k in &self.keys {
                divider(ui);
                let rect = App::row(ui, 110.0, 0.0, &k.press, false, k.does, |_| {});
                let g = ui.painter().layout_no_wrap(k.button.to_owned(), semi(14.0), TEXT);
                let cap = Rect::from_min_size(Pos2::new(rect.left(), rect.center().y - 15.0), Vec2::new((g.size().x + 20.0).max(34.0), 30.0));
                ui.painter().rect_filled(cap, 8.0, RAISED_HI);
                ui.painter().galley(cap.center() - g.size() / 2.0, g, TEXT);
            }
            divider(ui);
            ui.add_space(16.0);
        });
    }

    /// Where the shaders are, and their move to another drive.
    fn cache_row(&mut self, ui: &mut egui::Ui) {
        section(ui, "Pasta dos shaders", "O disco está cheio? Passe eles para outro. Nada é refeito.");
        ui.spacing_mut().item_spacing.y = 0.0;
        divider(ui);
        let state = self.moving.as_ref().map(|m| m.lock().unwrap().clone());
        let here = cachedir::folder(&self.root).display().to_string();
        let sub = match &state {
            Some(cachedir::Move::Copying { done, of }) if *of > 0 => format!("Copiando: {} de {}. Não feche o Lokes.", human_bytes(*done), human_bytes(*of)),
            Some(_) => "Movendo…".to_owned(),
            None => human_bytes(self.cache_bytes),
        };
        let (mut change, mut back) = (false, false);
        let away = cachedir::chosen(&self.root).is_some();
        let rect = App::row(ui, 0.0, 290.0, &here, false, &sub, |ui| {
            if state.is_none() {
                change = button(ui, None, "Mudar de disco");
                back = away && link(ui, "Voltar ao padrão");
            }
        });
        if let Some(cachedir::Move::Copying { done, of }) = state {
            let bar = Rect::from_min_size(Pos2::new(rect.left(), rect.bottom() - 3.0), Vec2::new(rect.width(), 3.0));
            progress(ui.painter(), bar, done as f32 / of.max(1) as f32);
        }
        divider(ui);
        if (change || back) && (self.running.is_some() || games::open(&self.root)) {
            self.message = Some(("Feche o jogo antes de mover os shaders.".to_owned(), true));
        } else if back {
            self.move_cache(None);
        } else if change {
            #[cfg(windows)]
            {
                let picked = self.picked_cache.clone();
                let ctx = self.ctx.clone();
                std::thread::spawn(move || {
                    let dir = rfd::FileDialog::new().set_title("Onde guardar os shaders (o Lokes cria a pasta Lokes-cache aí)").pick_folder();
                    *picked.lock().unwrap() = Some(dir);
                    ctx.request_repaint();
                });
            }
            // (No dialog on the Linux this is tested on: LOKES_PICK stands for it.)
            #[cfg(not(windows))]
            {
                *self.picked_cache.lock().unwrap() = Some(std::env::var_os("LOKES_PICK").map(PathBuf::from));
            }
        }
    }

    fn move_cache(&mut self, to: Option<PathBuf>) {
        if self.moving.is_some() || self.running.is_some() || games::open(&self.root) {
            return;
        }
        let state: cachedir::Moving = std::sync::Arc::new(std::sync::Mutex::new(cachedir::Move::Copying { done: 0, of: 0 }));
        self.moving = Some(state.clone());
        let (root, ctx) = (self.root.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let end = match cachedir::go_to(&root, to.as_deref(), &state) {
                Ok(()) => cachedir::Move::Done,
                Err(e) => cachedir::Move::Failed(e.to_string()),
            };
            *state.lock().unwrap() = end;
            ctx.request_repaint();
        });
    }

    /// The folder picked for the shaders, and the end of their move.
    fn poll_cache(&mut self) {
        let picked = self.picked_cache.lock().unwrap().take().flatten();
        if let Some(dir) = picked {
            self.move_cache(Some(dir));
        }
        let Some(state) = self.moving.as_ref().map(|m| m.lock().unwrap().clone()) else { return };
        self.message = match state {
            cachedir::Move::Copying { .. } => {
                self.ctx.request_repaint_after(Duration::from_millis(300));
                return;
            }
            cachedir::Move::Done => Some((format!("Pronto: os shaders estão em {}.", cachedir::folder(&self.root).display()), false)),
            cachedir::Move::Failed(e) => Some((format!("Não movi os shaders: {e}. Eles continuam onde estavam."), true)),
        };
        self.moving = None;
        self.reload_setup();
        // The drives have changed.
        *self.checked.lock().unwrap() = None;
    }

    fn page_benchmark(&mut self, ui: &mut egui::Ui) {
        let ok = self.root.join("virage").join("record.py").exists();
        ui.spacing_mut().item_spacing.y = 0.0;
        divider(ui);
        let help = if ok {
            "6 trechos, uns 10 min. Feche o Chrome e o Gerenciador de Tarefas, e não mexa no mouse."
        } else {
            "Falta o VIrage: ele vai na pasta virage\\, ao lado do Lokes."
        };
        App::row(ui, 0.0, 330.0, "Rodar a rota", false, help, |ui| {
            let busy = self.running.is_some();
            if ok && !busy && button(ui, Some(Icon::Timer), "Rodar") {
                let mut args = vec!["-Bench", "virage-reference"];
                if self.series_s {
                    args.push("-SeriesS");
                }
                self.launch("Benchmark", &args);
            }
            if link(ui, "Abrir pasta") {
                open(&self.root.join("bench"));
            }
            if link(ui, "Atualizar lista") {
                self.reload_runs();
            }
        });
        divider(ui);
        if self.runs.is_empty() {
            App::row(ui, 0.0, 0.0, "Nenhum teste ainda", false, "Rode o primeiro e ele aparece aqui.", |_| {});
            return;
        }
        let label = |r: &bench::Run| format!("{} · {}", bench::when(&r.name), r.fps.map_or("—".to_owned(), |f| format!("{f:.1} fps")));
        let names: Vec<String> = self.runs.iter().map(label).collect();
        section(ui, "Comparar dois testes", "");
        ui.columns(2, |cols| {
            for (col, (tag, which, id, color)) in cols.iter_mut().zip([("Antes", self.base, "base", DIM), ("Depois", self.compare, "compare", PINK)]) {
                let mut pick = which;
                let ui = col;
                ui.label(strong(tag, 13.0, color));
                egui::ComboBox::from_id_salt(id).selected_text(names.get(pick).cloned().unwrap_or_default()).width(ui.available_width()).show_ui(ui, |ui| {
                    for (i, n) in names.iter().enumerate() {
                        ui.selectable_value(&mut pick, i, n);
                    }
                });
                if let Some(r) = self.runs.get(pick) {
                    let (s, c) = match (&r.failure, r.status.as_str()) {
                        (Some(f), _) => (format!("não terminou ({f})"), BAD),
                        (None, "complete") => ("completo".to_owned(), DIM),
                        (None, s) => (s.to_owned(), DIM),
                    };
                    ui.add(egui::Label::new(text(format!("{s} · exe {}", r.exe_sha.get(..8).unwrap_or("")), 12.5, c)).truncate());
                }
                if id == "base" {
                    self.base = pick;
                } else {
                    self.compare = pick;
                }
            }
        });
        let (Some(a), Some(b)) = (self.runs.get(self.base), self.runs.get(self.compare)) else { return };
        // The totals, then pass by pass.
        ui.add_space(20.0);
        let (fa, fb) = (a.fps.unwrap_or(0.0), b.fps.unwrap_or(0.0));
        let diff = if fa > 0.0 { (fb / fa - 1.0) * 100.0 } else { 0.0 };
        let color = if diff > 1.0 { GOOD } else if diff < -1.0 { BAD } else { TEXT };
        numbers(ui, &[("fps médio antes", format!("{fa:.1}"), DIM), ("fps médio depois", format!("{fb:.1}"), TEXT), ("diferença", format!("{diff:+.1}%"), color)]);
        section(ui, "Trecho a trecho", "Cinza é antes, rosa é depois. O traço marca 30 fps, e o 1% é o pior momento.");
        {
            let top = b.passes.iter().chain(a.passes.iter()).filter_map(|p| p.fps).fold(30.0_f64, f64::max) * 1.15;
            for (i, pb) in b.passes.iter().enumerate() {
                let pa = a.passes.get(i);
                let fa = pa.and_then(|p| p.fps);
                let clean = pb.status == "complete" || pb.status.is_empty();
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(Vec2::new(170.0, 34.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(170.0);
                        ui.label(strong(bench::part_name(&pb.part), 13.5, TEXT));
                        if !clean {
                            ui.label(text("não terminou limpo", 11.0, BAD));
                        }
                    });
                    let w = (ui.available_width() - 170.0).max(60.0);
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(rect, 6.0, BG);
                    let bar = |v: f64, y: f32, h: f32| Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new((v / top) as f32 * rect.width(), h));
                    if let Some(v) = fa {
                        p.rect_filled(bar(v, rect.top() + 3.0, 10.0), 4.0, DIM.gamma_multiply(0.6));
                    }
                    if let Some(v) = pb.fps {
                        let r = bar(v, rect.top() + 15.0, 12.0);
                        p.rect_filled(r, 4.0, PINK);
                        p.text(r.right_center() + Vec2::new(6.0, 0.0), egui::Align2::LEFT_CENTER, format!("{v:.1}"), semi(12.0), TEXT);
                    }
                    let x30 = rect.left() + (30.0 / top) as f32 * rect.width();
                    p.line_segment([Pos2::new(x30, rect.top()), Pos2::new(x30, rect.bottom())], Stroke::new(1.0_f32, TEXT.gamma_multiply(0.45)));
                    ui.allocate_ui_with_layout(Vec2::new(160.0, 30.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        match (fa, pb.fps) {
                            (Some(x), Some(y)) if x > 0.0 => {
                                let d = (y / x - 1.0) * 100.0;
                                let c = if d > 1.0 { GOOD } else if d < -1.0 { BAD } else { DIM };
                                ui.label(strong(format!("{d:+.0}%"), 14.0, c));
                            }
                            _ => {
                                ui.label(text("—", 14.0, DIM));
                            }
                        }
                        let low = |v: Option<f64>| v.map_or("—".to_owned(), |m| format!("{:.0}", 1000.0 / m));
                        ui.label(text(format!("1%: {} → {}", low(pa.and_then(|p| p.p99_ms)), low(pb.p99_ms)), 12.0, DIM));
                    });
                });
            }
        }
    }

    fn page_logs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let mut name = self.log_name.to_owned();
            if pills(ui, &["play.log", "play-anterior.log"], &mut name, |c| if c == "play.log" { "Última sessão".into() } else { "Sessão anterior".into() }) {
                self.log_name = if name == "play.log" { "play.log" } else { "play-anterior.log" };
                self.reload_log();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if link(ui, "Abrir pasta") {
                    open(&self.root.join("logs"));
                }
                if link(ui, "Recarregar") {
                    self.reload_log();
                }
                if self.log.is_some() && link(ui, "Copiar resumo") {
                    self.copy_report();
                }
            });
        });
        ui.add_space(10.0);
        let offset = self.utc_offset();
        let Some(log) = &self.log else {
            ui.label(text(format!("Não há logs\\{} ainda: jogue uma vez.", self.log_name), 14.0, DIM));
            return;
        };
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 16.0);
            let end = self.end_of(log);
            let when = log.first.as_ref().map(|f| session::when(f, offset)).unwrap_or_default();
            ui.horizontal(|ui| {
                ended(ui, end);
                ui.label(text(format!("{when} · {} jogados", session::lasted(log.played())), 13.5, DIM));
            });
            let why = session::cause(log).filter(|_| end.bad()).unwrap_or(end.advice());
            if !why.is_empty() {
                ui.add(egui::Label::new(text(why, 13.5, TEXT)).wrap());
            }
            ui.add_space(12.0);
            let mut stats: Vec<(&str, String, Color32)> = Vec::new();
            if let Some((avg, min, _)) = log.fps_stats() {
                stats.push(("fps médio", format!("{avg:.1}"), PINK));
                if let Some(shown) = log.shown() {
                    stats.push(("fps na tela", format!("{shown:.0}"), TEXT));
                }
                stats.push(("pior trecho", format!("{min:.1}"), TEXT));
                stats.push(("tempo a 30+ fps", format!("{:.0}%", log.share_at_least(29.5) * 100.0), TEXT));
            }
            stats.push(("travadas", log.hitches.len().to_string(), if log.hitches.len() > 10 { BAD } else { TEXT }));
            if let Some(late) = log.late() {
                stats.push(("atrasados", format!("{}%", session::dec(late * 100.0)), TEXT));
            }
            if let Some((used, budget)) = log.memory {
                stats.push(("VRAM, GB", format!("{:.1} / {:.1}", used as f64 / 1024.0, budget as f64 / 1024.0), if used > budget { BAD } else { TEXT }));
            }
            numbers(ui, &stats);
            section(ui, "fps na sessão", "");
            fps_chart(ui, &log.samples);
            ui.horizontal(|ui| {
                legend(ui, PINK, "no mundo");
                legend(ui, DIM.gamma_multiply(0.6), "menus e carregando");
            });
            if self.sessions.len() > 1 {
                section(ui, "Últimas partidas", "Só compare as que têm as mesmas opções e o mesmo lugar do mapa.");
                sessions_list(ui, &self.sessions, offset);
            }
            if let Some(line) = &log.raio_x_cpu {
                section(ui, "Raio-X do processador", "Onde o envio de comandos gasta tempo, em ms por quadro.");
                let stages = logs::raio_x_stages(line);
                let top = stages.iter().map(|s| s.1).fold(0.0_f64, f64::max).max(0.001);
                for (name, ms) in stages.iter().take(10) {
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(Vec2::new(250.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_width(250.0);
                            ui.add(egui::Label::new(text(name, 13.0, TEXT)).truncate());
                        });
                        let full = (ui.available_width() - 60.0).max(10.0);
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(full, 6.0), Sense::hover());
                        progress(ui.painter(), rect, (*ms / top) as f32);
                        ui.label(strong(format!("{ms:.2}"), 13.0, TEXT));
                    });
                }
            }
            if !log.errors.is_empty() {
                section(ui, "Erros no log", "");
                for e in &log.errors {
                    ui.label(RichText::new(e).size(12.5).monospace().color(BAD));
                }
            }
            ui.add_space(10.0);
        });
    }
}

/// How a session ended, with its dot.
fn ended(ui: &mut egui::Ui, end: session::End) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.5, if end.bad() { BAD } else { GOOD });
    ui.label(ui::strong(end.short(), 14.0, TEXT));
}

/// The last sessions, a line each: when, how long, the frame rates, how it ended. What has no room is left out.
fn sessions_list(ui: &mut egui::Ui, all: &[session::Session], offset: i64) {
    const COLUMNS: [(&str, f32); 5] = [("quando", 150.0), ("jogado", 90.0), ("fps reais", 90.0), ("na tela", 80.0), ("atrasados", 100.0)];
    let line = |ui: &mut egui::Ui, cells: [String; 5], color: Color32| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::hover());
        let mut x = rect.left();
        for (cell, (_, w)) in cells.into_iter().zip(COLUMNS) {
            ui.painter().text(Pos2::new(x, rect.center().y), egui::Align2::LEFT_CENTER, cell, egui::FontId::proportional(13.5), color);
            x += w;
        }
        Pos2::new(x, rect.center().y)
    };
    line(ui, COLUMNS.map(|(name, _)| name.to_owned()), DIM);
    for s in all.iter().take(10) {
        divider(ui);
        let opt = |v: Option<String>| v.unwrap_or("—".to_owned());
        let cells = [
            session::when(&s.start, offset),
            session::lasted(s.played),
            if s.fps > 0.0 { session::dec(s.fps) } else { "—".to_owned() },
            opt(s.shown.map(|v| format!("{v:.0}"))),
            opt(s.late.map(|v| format!("{}%", session::dec(v * 100.0)))),
        ];
        let at = line(ui, cells, TEXT);
        ui.painter().circle_filled(at + Vec2::new(5.0, 0.0), 4.0, if s.end.bad() { BAD } else { GOOD });
        ui.painter().text(at + Vec2::new(18.0, 0.0), egui::Align2::LEFT_CENTER, s.end.short(), egui::FontId::proportional(13.5), if s.end.bad() { TEXT } else { DIM });
    }
}

/// What is said of the game while it is open: a line, and one under it (empty: how long it has been open).
fn said(doing: Doing) -> (String, String) {
    match doing {
        Doing::Opening => ("Abrindo o jogo".to_owned(), String::new()),
        Doing::Shaders { made, of, left, new } => {
            let name = if new { "Preparando" } else { "Carregando" };
            let part = made * 100 / of.max(1);
            let left = left.map_or("calculando o tempo".to_owned(), |s| format!("falta {}", live::wait(s)));
            (format!("{name} os shaders · {part}%"), format!("{} de {} · {left}", thousands(made), thousands(of)))
        }
        Doing::Playing(Some(fps)) => (format!("Jogando · {fps:.0} fps reais"), String::new()),
        Doing::Playing(None) => ("Jogando".to_owned(), String::new()),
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
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// A colored dot and its name, for a chart's legend.
fn legend(ui: &mut egui::Ui, color: Color32, name: &str) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.5, color);
    ui.label(text(name, 12.5, DIM));
    ui.add_space(8.0);
}

/// The frame lines' fps over the session: a filled area under the line, gridlines, and the 30 fps line.
fn fps_chart(ui: &mut egui::Ui, samples: &[logs::Sample]) {
    let (outer, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 200.0), Sense::hover());
    let p = ui.painter_at(outer);
    p.rect_filled(outer, 10.0, BG);
    let rect = outer.shrink2(Vec2::new(30.0, 14.0)).translate(Vec2::new(10.0, 0.0));
    if samples.len() < 2 {
        p.text(outer.center(), egui::Align2::CENTER_CENTER, "sem dados", egui::FontId::proportional(14.0), DIM);
        return;
    }
    let t_max = samples.last().map_or(1.0, |s| s.t).max(1.0);
    let top = 60.0_f64;
    let at = |t: f64, fps: f64| Pos2::new(rect.left() + (t / t_max) as f32 * rect.width(), rect.bottom() - (fps.min(top) / top) as f32 * rect.height());
    for g in [0.0, 15.0, 45.0, 60.0] {
        let y = at(0.0, g).y;
        p.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0_f32, LINE.gamma_multiply(0.7)));
        p.text(Pos2::new(rect.left() - 8.0, y), egui::Align2::RIGHT_CENTER, format!("{g:.0}"), egui::FontId::proportional(11.0), DIM);
    }
    // The area under the line, in the world only.
    let mut mesh = egui::Mesh::default();
    for w in samples.windows(2) {
        if w[1].draws <= 500 {
            continue;
        }
        let (a, b) = (at(w[0].t, w[0].fps), at(w[1].t, w[1].fps));
        let i = mesh.vertices.len() as u32;
        let top_c = PINK.gamma_multiply(0.35);
        let bottom_c = PINK.gamma_multiply(0.0);
        mesh.colored_vertex(a, top_c);
        mesh.colored_vertex(b, top_c);
        mesh.colored_vertex(Pos2::new(a.x, rect.bottom()), bottom_c);
        mesh.colored_vertex(Pos2::new(b.x, rect.bottom()), bottom_c);
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 2, i + 3);
    }
    p.add(egui::Shape::mesh(mesh));
    let y30 = at(0.0, 30.0).y;
    p.line_segment([Pos2::new(rect.left(), y30), Pos2::new(rect.right(), y30)], Stroke::new(1.0_f32, TEXT.gamma_multiply(0.45)));
    p.text(Pos2::new(rect.left() - 8.0, y30), egui::Align2::RIGHT_CENTER, "30", semi(11.5), TEXT);
    for w in samples.windows(2) {
        let world = w[1].draws > 500;
        let color = if world { PINK } else { DIM.gamma_multiply(0.45) };
        p.line_segment([at(w[0].t, w[0].fps), at(w[1].t, w[1].fps)], Stroke::new(if world { 2.0_f32 } else { 1.5 }, color));
    }
    let mins = t_max / 60.0;
    p.text(Pos2::new(rect.left(), outer.bottom() - 2.0), egui::Align2::LEFT_BOTTOM, "0", egui::FontId::proportional(11.0), DIM);
    p.text(Pos2::new(rect.right(), outer.bottom() - 2.0), egui::Align2::RIGHT_BOTTOM, format!("{mins:.0} min"), egui::FontId::proportional(11.0), DIM);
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

/// The window's own buttons (the window has no frame of Windows'): minimize, maximize, close.
fn window_buttons(ui: &mut egui::Ui, area: Rect) {
    let ctx = ui.ctx().clone();
    let maxed = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let size = Vec2::new(46.0, 34.0);
    for (i, kind) in ["close", "max", "min"].iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(area.right() - size.x * (i as f32 + 1.0), area.top()), size);
        let resp = ui.interact(r, egui::Id::new(("win", *kind)), Sense::click());
        let p = ui.painter();
        if resp.hovered() {
            p.rect_filled(r, 0.0, if *kind == "close" { Color32::from_rgb(0xc4, 0x2b, 0x1c) } else { Color32::from_white_alpha(18) });
        }
        let c = r.center();
        let stroke = Stroke::new(1.2_f32, if resp.hovered() { Color32::WHITE } else { DIM });
        match *kind {
            "close" => {
                p.line_segment([c + Vec2::new(-5.0, -5.0), c + Vec2::new(5.0, 5.0)], stroke);
                p.line_segment([c + Vec2::new(5.0, -5.0), c + Vec2::new(-5.0, 5.0)], stroke);
            }
            "max" => {
                p.rect_stroke(Rect::from_center_size(c, Vec2::splat(10.0)), 1.0, stroke, egui::StrokeKind::Inside);
            }
            _ => {
                p.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(5.0, 0.0)], stroke);
            }
        }
        if resp.clicked() {
            match *kind {
                "close" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                "max" => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maxed)),
                _ => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.show(ctx);
    }
}

impl App {
    /// One frame of the window.
    fn show(&mut self, ctx: &egui::Context) {
        if self.closing {
            // The update script waits for this process to end before it replaces the files.
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.poll();
        self.poll_picked();
        self.poll_cache();
        if self.running.is_some() {
            // Once a second, for the clock: the game has the card to itself.
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        // Only Jogar moves, at 30 frames a second, and only while the window is in front and nothing runs.
        let step = std::mem::replace(&mut self.ticked, Instant::now()).elapsed().min(Duration::from_millis(100)).as_secs_f32();
        let lively = self.page == Page::Jogar && self.running.is_none() && ctx.input(|i| i.focused && !i.viewport().minimized.unwrap_or(false));
        let now = clock(ctx) + if lively { step } else { 0.0 };
        set_clock(ctx, now);
        if lively {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        if (self.opened.0, self.opened.1) != (self.page, self.tab) {
            self.opened = (self.page, self.tab, Instant::now());
        }
        // The scenery is Jogar's; it leans a little to the pointer.
        let screen = ctx.screen_rect();
        let gone = ctx.animate_value_with_time(egui::Id::new("gone"), if self.page == Page::Jogar { 0.0 } else { 1.0 }, 0.22);
        let lean = ctx.pointer_latest_pos().filter(|_| screen.is_positive() && lively).map_or(Vec2::ZERO, |p| (p - screen.center()) / screen.size() * 2.0);
        let shift = Vec2::new(
            ctx.animate_value_with_time(egui::Id::new("lean-x"), lean.x, 0.35),
            ctx.animate_value_with_time(egui::Id::new("lean-y"), lean.y, 0.35),
        );
        backdrop(&ctx.layer_painter(egui::LayerId::background()), screen, self.art.as_ref(), shift, gone, now);
        let bar = egui::Frame::default().fill(Color32::from_rgba_unmultiplied(BG.r(), BG.g(), BG.b(), (205.0 + 50.0 * gone) as u8));
        egui::TopBottomPanel::top("header").exact_height(62.0).show_separator_line(false).frame(bar).show(ctx, |ui| self.header(ui));
        egui::TopBottomPanel::bottom("footer").exact_height(82.0).show_separator_line(false).frame(bar).show(ctx, |ui| self.footer(ui));
        egui::CentralPanel::default().frame(egui::Frame::default().inner_margin(Margin { left: MARGIN as i8, right: 28, top: 28, bottom: 0 })).show(ctx, |ui| {
            // Pages stay readable on a wide window.
            let full = ui.available_width();
            let w = if self.page == Page::Jogar { (full * 0.58).min(560.0) } else { full.min(1140.0) };
            ui.allocate_ui_with_layout(Vec2::new(w, ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(w);
                let doing = self.running.as_ref().filter(|r| r.what == GAME).map(|_| self.live.doing);
                let (title, sub) = match self.page {
                    Page::Jogar => match doing {
                        Some(Doing::Shaders { new: true, .. }) => ("Preparando os shaders", "É uma vez só. Pode minimizar e fazer outra coisa."),
                        Some(Doing::Shaders { .. }) => ("Carregando os shaders", "Eles já estão prontos: é rápido."),
                        Some(Doing::Opening) => ("Abrindo o jogo", "Ele aparece em outra janela."),
                        Some(Doing::Playing(_)) => ("Bom jogo", "O Lokes fica quieto até tu voltar."),
                        None if self.all_set() && !self.steps => ("Bora jogar?", "Escolha o modo e aperte Jogar."),
                        None if self.all_set() => ("Configuração", "Tudo pronto."),
                        None => ("Antes de jogar", "Faltam só os passos acesos."),
                    },
                    Page::Opcoes => ("Opções", "Tudo do options.ini, sem abrir o arquivo."),
                    Page::Benchmark => ("Benchmark", "A mesma rota do VIrage toda vez, pra comparar versões e configurações."),
                    Page::Logs => ("Logs", "Como foi a última sessão: fps, travadas e VRAM."),
                    Page::Ajuda => ("Ajuda", "O PC, as teclas e onde ficam os shaders."),
                    Page::Saves => ("Saves", "Faça um backup antes de testar algo novo, e volte num clique."),
                };
                App::title(ui, title, sub);
                const FADE: f32 = 0.16;
                let shown = (self.opened.2.elapsed().as_secs_f32() / FADE).min(1.0);
                if shown < 1.0 {
                    ctx.request_repaint();
                    ui.set_opacity(0.25 + 0.75 * shown);
                }
                // Ids of its own for each page and tab, so that no state goes from one to another.
                ui.push_id(("page", self.page as u8, self.tab), |ui| match self.page {
                    Page::Jogar => self.page_jogar(ui),
                    Page::Opcoes => self.page_opcoes(ui),
                    Page::Benchmark => {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                            ui.set_width(ui.available_width() - 16.0);
                            self.page_benchmark(ui);
                            ui.add_space(16.0);
                        });
                    }
                    Page::Logs => self.page_logs(ui),
                    Page::Saves => self.page_saves(ui),
                    Page::Ajuda => self.page_ajuda(ui),
                });
            });
        });
        self.toast(ctx);
        // The window's own edge.
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("edge"))).rect_stroke(screen, 0.0, Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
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
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([900.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native("Lokes", options, Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx, find_root())))))
}
