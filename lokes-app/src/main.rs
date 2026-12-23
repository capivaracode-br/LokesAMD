//! Lokes: the launcher app of the AMD port of larp. It lives in the package's
//! folder (beside series-s.cmd) and does what the .cmd files and options.ini
//! do, in windows: play, change the options, run the VIrage benchmark and
//! compare runs, and read the last session's log.
//!
//! GPL-3.0-or-later, like larp. Credits in CREDITOS.txt.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod bench;
mod logs;
mod manage;
mod options;
mod system;
mod ui;

use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use ui::*;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Jogar,
    Opcoes,
    Benchmark,
    Logs,
    Saves,
}

/// A program the app started: the game or the benchmark, in its own console.
struct Running {
    what: &'static str,
    child: Child,
    since: Instant,
}

struct App {
    root: PathBuf,
    page: Page,
    message: Option<(String, bool)>,
    running: Option<Running>,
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
    ini: Option<options::Ini>,
    edits: Vec<(String, String)>,
    // Benchmark
    runs: Vec<bench::Run>,
    base: usize,
    compare: usize,
    // Logs
    log_name: &'static str,
    log: Option<logs::Summary>,
    // Jogar's steps
    /// The steps are open though all are done.
    steps: bool,
    game_dir: Option<String>,
    cache_bytes: u64,
    /// When the message on screen came up.
    message_at: Option<(String, Instant)>,
    /// The scenery behind the window.
    art: Option<Scenery>,
    /// The logo, for the sidebar.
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
            opened: (Page::Jogar, 0, Instant::now()),
            ticked: Instant::now(),
            last_exit: None,
            series_s: true,
            intro: false,
            tab: 0,
            ini: None,
            edits: Vec::new(),
            runs: Vec::new(),
            base: 1,
            compare: 0,
            log_name: "play.log",
            log: None,
            game_dir: None,
            cache_bytes: 0,
            found: system::start({
                let ctx = egui_ctx.clone();
                move || ctx.request_repaint()
            }),
            picked: Default::default(),
            picking: false,
            backups: Vec::new(),
            profiles: Vec::new(),
            profile_name: String::new(),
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
            _ => Page::Jogar,
        };
        app.reload_options();
        app.reload_runs();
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
        self.cache_bytes = dir_size(&self.root.join("cache"), 3);
        self.backups = manage::backups(&self.root);
        self.profiles = manage::profiles(&self.root);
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
        let path = self.root.join("logs").join(self.log_name);
        // A session whose console was closed first left its lines in the .err beside it (launch.ps1 joins them at the end).
        let rest = if self.log_name == "play.log" { "play.log.err" } else { "play-anterior.err" };
        self.log = std::fs::read(&path).ok().map(|mut b| {
            b.extend(std::fs::read(path.with_file_name(rest)).unwrap_or_default());
            logs::parse(&String::from_utf8_lossy(&b))
        });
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
        if self.running.is_some() {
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
        if let Some(r) = &mut self.running {
            if let Ok(Some(status)) = r.child.try_wait() {
                let mins = r.since.elapsed().as_secs() / 60;
                self.last_exit = Some(format!("{} terminou ({} min), código {}", r.what, mins, status.code().unwrap_or(-1)));
                let was_bench = r.what == "Benchmark";
                self.running = None;
                self.reload_setup();
                if was_bench {
                    self.reload_runs();
                } else {
                    self.reload_log();
                }
            }
        }
    }

    // ---- pages ----

    /// The bar on the left: the logo, the pages, what is running, the version.
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let full = ui.max_rect();
        // The window moves by its sidebar's top too.
        let drag = ui.interact(Rect::from_min_size(full.min - Vec2::new(16.0, 18.0), Vec2::new(full.width() + 32.0, 110.0)), egui::Id::new("drag-side"), Sense::click_and_drag());
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        ui.add_space(4.0);
        // The logo: the L mark, the name beside it, and a pink tag under the name.
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 68.0), Sense::hover());
        let p = ui.painter();
        let mark = Rect::from_min_size(rect.left_top() + Vec2::new(0.0, 3.0), Vec2::splat(60.0));
        if let Some(logo) = &self.logo {
            egui::Image::new((logo.id(), mark.size())).corner_radius(CornerRadius::same(14)).paint_at(ui, mark);
        }
        let g = p.layout_no_wrap("LOKES".into(), bold(29.0), Color32::WHITE);
        let at = Pos2::new(mark.right() + 13.0, mark.top() - 1.0);
        let below = at.y + g.size().y;
        p.galley(at, g, Color32::WHITE);
        let tag = Rect::from_min_size(Pos2::new(at.x, below + 2.0), Vec2::new(100.0, 20.0));
        let turn = 0.5 + 0.5 * (clock(ui.ctx()) * 0.8).sin();
        rounded_gradient(p, tag, 6.0, lerp(PINK, ORANGE, turn), lerp(ORANGE, PINK, turn));
        p.text(tag.center(), egui::Align2::CENTER_CENTER, "AMD EDITION", bold(11.5), Color32::WHITE);
        ui.add_space(24.0);
        let pages = [
            (Page::Jogar, Icon::Play, "Jogar"),
            (Page::Opcoes, Icon::Sliders, "Opções"),
            (Page::Saves, Icon::Disk, "Saves"),
            (Page::Benchmark, Icon::Timer, "Benchmark"),
            (Page::Logs, Icon::Chart, "Logs"),
        ];
        // The light behind the open page slides from one to the other.
        let (step, height) = (52.0, 46.0);
        let top = ui.cursor().top();
        let place = pages.iter().position(|(page, ..)| *page == self.page).unwrap_or(0) as f32;
        let y = top + ui.ctx().animate_value_with_time(egui::Id::new("nav-light"), place, 0.16) * step;
        let light = Rect::from_min_size(Pos2::new(ui.max_rect().left(), y), Vec2::new(ui.available_width(), height));
        ui.painter().rect_filled(light, 12.0, PINK.gamma_multiply(0.20));
        ui.painter().rect_filled(Rect::from_min_size(light.min + Vec2::new(0.0, 12.0), Vec2::new(3.5, height - 24.0)), 2.0, PINK);
        ui.spacing_mut().item_spacing.y = step - height;
        for (page, ic, name) in pages {
            let selected = page == self.page;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
            let hover = ui.ctx().animate_bool_responsive(resp.id, (resp.hovered() || resp.has_focus()) && !selected);
            let p = ui.painter();
            if hover > 0.0 {
                p.rect_filled(rect, 12.0, Color32::WHITE.gamma_multiply(0.06 * hover));
            }
            let color = if selected { Color32::WHITE } else { lerp(DIM, TEXT, hover) };
            icon(p, ic, Pos2::new(rect.left() + 26.0, rect.center().y), 18.0, if selected { PINK } else { color });
            p.text(Pos2::new(rect.left() + 50.0, rect.center().y), egui::Align2::LEFT_CENTER, name, semi(15.5), color);
            // A dot: options changed and not saved yet.
            if page == Page::Opcoes && !self.edits.is_empty() {
                p.circle_filled(Pos2::new(rect.right() - 18.0, rect.center().y), 4.0, ORANGE);
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.page = page;
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            // Bottom up: the version, the GitHub page, then what is running.
            ui.spacing_mut().item_spacing.y = 8.0;
            let (update, zip) = {
                let found = self.found.lock().unwrap();
                (found.update.clone(), found.update_zip.clone())
            };
            match &update {
                Some(tag) => {
                    let label = if self.confirm_update { "Confirmar".to_owned() } else { format!("{} {tag}", if zip.is_some() { "Atualizar" } else { "Baixar" }) };
                    if big_button(ui, None, &label, Vec2::new(ui.available_width(), 40.0), true) {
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
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::hover());
                    let link = |x: f32, align: egui::Align2, label: &str| {
                        let g = ui.painter().layout_no_wrap(label.to_owned(), semi(13.0), DIM);
                        let r = align.anchor_size(Pos2::new(x, rect.center().y), g.size());
                        let resp = ui.interact(r.expand(5.0), egui::Id::new(("foot", label)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                        ui.painter().galley_with_override_text_color(r.min, g, if resp.hovered() || resp.has_focus() { TEXT } else { DIM });
                        resp.clicked()
                    };
                    if link(rect.left() + 8.0, egui::Align2::LEFT_CENTER, "GitHub") {
                        open(Path::new(system::RELEASES));
                    }
                    if link(rect.center().x + 2.0, egui::Align2::CENTER_CENTER, "Créditos") {
                        open(&self.root.join("CREDITOS.txt"));
                    }
                    ui.painter().text(Pos2::new(rect.right() - 8.0, rect.center().y), egui::Align2::RIGHT_CENTER, concat!("v", env!("CARGO_PKG_VERSION")), semi(13.0), DIM);
                }
            }
            if let Some((what, secs)) = self.running.as_ref().map(|r| (r.what, r.since.elapsed().as_secs())) {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(rect, 12.0, GOOD.gamma_multiply(0.12));
                p.rect_stroke(rect, 12.0, Stroke::new(1.0_f32, GOOD.gamma_multiply(0.45)), egui::StrokeKind::Inside);
                p.circle_filled(Pos2::new(rect.left() + 20.0, rect.center().y), 4.5, GOOD);
                p.text(Pos2::new(rect.left() + 38.0, rect.top() + 17.0), egui::Align2::LEFT_CENTER, format!("{what} rodando"), semi(13.5), TEXT);
                p.text(Pos2::new(rect.left() + 38.0, rect.top() + 35.0), egui::Align2::LEFT_CENTER, format!("{}:{:02}", secs / 60, secs % 60), egui::FontId::proportional(12.5), DIM);
            }
        });
    }

    /// The page's title and the line under it.
    fn title(ui: &mut egui::Ui, title: &str, sub: &str) {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(heading(title, 42.0, Color32::WHITE));
        ui.label(text(sub, 15.5, DIM));
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.add_space(16.0);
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
        egui::Area::new(egui::Id::new("toast")).order(egui::Order::Foreground).anchor(egui::Align2::RIGHT_TOP, Vec2::new(-24.0, 48.0)).show(ctx, |ui| {
            let frame = egui::Frame::default()
                .fill(CARD)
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

    /// A line of a card: `lead` wide free on the left (its rect is returned), name and help, and its control,
    /// centred, in the `right` pixels on the right.
    fn row(ui: &mut egui::Ui, lead: f32, right: f32, name: &str, changed: bool, help: &str, control: impl FnOnce(&mut egui::Ui)) -> Rect {
        let width = ui.available_width();
        let room = (width - lead - right - 14.0).max(80.0);
        let title = ui.painter().layout(name.to_owned(), semi(15.0), TEXT, room);
        let sub = (!help.is_empty()).then(|| ui.painter().layout(help.to_owned(), egui::FontId::proportional(13.0), DIM, room));
        let words = title.size().y + sub.as_ref().map_or(0.0, |g| g.size().y + 3.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, words.max(40.0)), Sense::hover());
        let at = Pos2::new(rect.left() + lead, rect.center().y - words / 2.0);
        let end = title.size();
        ui.painter().galley(at, title, TEXT);
        if changed {
            ui.painter().circle_filled(Pos2::new(at.x + end.x + 11.0, at.y + end.y / 2.0 + 1.0), 4.0, ORANGE);
        }
        if let Some(sub) = sub {
            ui.painter().galley(at + Vec2::new(0.0, end.y + 3.0), sub, DIM);
        }
        let side = Rect::from_min_max(Pos2::new(rect.right() - right, rect.top()), rect.max);
        control(&mut ui.new_child(egui::UiBuilder::new().max_rect(side).layout(egui::Layout::right_to_left(egui::Align::Center))));
        rect
    }

    /// One of Jogar's steps: badge, title and line under it, and the control on the right.
    #[allow(clippy::too_many_arguments)]
    fn step(ui: &mut egui::Ui, ic: Icon, done: bool, next: bool, title: &str, sub: &str, right: f32, control: impl FnOnce(&mut egui::Ui)) {
        let rect = App::row(ui, 58.0, right, title, false, sub, control);
        step_badge(ui.painter(), Rect::from_center_size(Pos2::new(rect.left() + 21.0, rect.center().y), Vec2::splat(42.0)), ic, done, next);
    }

    fn page_jogar(&mut self, ui: &mut egui::Ui) {
        if self.all_set() && !self.steps {
            self.home(ui);
        } else {
            self.setup(ui);
        }
    }

    /// Whether every step before the first game is done.
    fn all_set(&self) -> bool {
        self.game_dir.is_some() && self.cache_bytes > SHADERS_READY
    }

    /// Jogar with everything ready: the modes, the button, the last session.
    fn home(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ready(ui, "Jogo encontrado");
            ready(ui, &format!("Shaders prontos · {}", human_bytes(self.cache_bytes)));
            let mut v = if self.series_s { "Series S" } else { "Series X" }.to_owned();
            if pills(ui, &["Series S", "Series X"], &mut v, |c| c.to_owned()) {
                self.series_s = v == "Series S";
            }
            if ui.available_width() > 90.0 && quiet_button(ui, None, "Detalhes") {
                self.steps = true;
            }
        });
        ui.add_space(14.0);
        let best = self.recommended().map(|(_, r)| r.preset);
        let gap = 12.0;
        let size = Vec2::new((ui.available_width() - 2.0 * gap) / 3.0, 128.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for preset in options::PRESETS {
                let (ic, about) = match preset.name {
                    "Desempenho" => (Icon::Bolt, "Mais fps, imagem mais simples."),
                    "Qualidade" => (Icon::Gem, "A imagem mais bonita, menos fps."),
                    _ => (Icon::Scale, "O meio-termo entre os dois."),
                };
                let on = preset.values.iter().all(|(k, v)| self.value(k) == *v);
                let tag = (best == Some(preset.name)).then_some("pro teu PC");
                if mode_card(ui, ic, preset.name, about, tag, size, on) && !on {
                    for (k, v) in preset.values {
                        self.set(k, (*v).to_owned());
                    }
                }
            }
        });
        ui.add_space(18.0);
        self.play_row(ui);
        if ui.available_height() > 118.0 {
            ui.add_space(20.0);
            self.last_session(ui);
        }
    }

    /// The play button, the intro switch beside it.
    fn play_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let busy = self.running.is_some();
            if big_button(ui, Some(Icon::Play), if busy { "Rodando…" } else { "Jogar" }, Vec2::new(290.0, 68.0), self.game_dir.is_some() && !busy) {
                let mut args = Vec::new();
                if self.series_s {
                    args.push("-SeriesS");
                }
                if self.intro {
                    args.push("-Intro");
                }
                self.launch("Jogo", &args);
            }
            ui.add_space(14.0);
            ui.vertical(|ui| {
                ui.add_space(if self.edits.is_empty() { 19.0 } else { 9.0 });
                ui.horizontal(|ui| {
                    switch(ui, &mut self.intro);
                    ui.label(text("Vídeo de abertura", 14.0, TEXT));
                });
                if !self.edits.is_empty() {
                    ui.label(text("As mudanças são salvas ao jogar.", 12.5, ORANGE));
                }
            });
        });
    }

    /// Jogar's steps, one by one.
    fn setup(&mut self, ui: &mut egui::Ui) {
        let found = self.game_dir.is_some();
        let preset = options::PRESETS.iter().find(|p| p.values.iter().all(|(k, v)| self.value(k) == *v)).map(|p| p.name);
        let shaders = self.cache_bytes > SHADERS_READY;
        let rec = self.recommended();
        let on_rec = rec.as_ref().is_some_and(|(_, r)| self.is_recommended(r));
        card(ui, |ui| {
            // The folder
            let dir = self.game_dir.clone().unwrap_or_default();
            let (name, sub) = if found { ("Jogo encontrado", dir.as_str()) } else { ("Escolha a pasta do jogo", "A que tem o game_scarlett_master.exe.") };
            App::step(ui, Icon::Folder, found, !found, name, sub, 160.0, |ui| {
                let clicked = if found { quiet_button(ui, None, "Trocar pasta") } else { outline_button(ui, if self.picking { "Escolhendo…" } else { "Selecionar pasta" }) };
                if clicked {
                    self.pick_folder();
                }
            });
            divider(ui);
            // The console
            let console = if self.series_s { "Series S" } else { "Series X" };
            let sub = if self.series_s { "Recomendado em placas de 8 GB." } else { "Pede 12 GB de VRAM ou mais." };
            App::step(ui, Icon::Console, found, false, &format!("Xbox {console}"), sub, 180.0, |ui| {
                let mut v = console.to_owned();
                if pills(ui, &["Series S", "Series X"], &mut v, |c| c.to_owned()) {
                    self.series_s = v == "Series S";
                }
            });
            divider(ui);
            // The options, and what Lokes recommends for this PC
            let sub = match (&rec, preset) {
                (Some(_), _) if on_rec => "Recomendado pro teu PC".to_owned(),
                (Some((_, r)), Some(name)) if name == r.preset => format!("{name}, com ajustes teus"),
                (Some((_, r)), Some(name)) => format!("{name} · recomendado: {}", r.preset),
                (Some((_, r)), None) => format!("Personalizado · recomendado: {}", r.preset),
                (None, Some(name)) => format!("Predefinição {name}"),
                (None, None) => "Personalizado".to_owned(),
            };
            let sub = if self.edits.is_empty() { sub } else { format!("{sub} · {} mudança(s) a salvar", self.edits.len()) };
            let offer = rec.as_ref().filter(|_| !on_rec);
            App::step(ui, Icon::Sliders, found, false, "Suas configurações", &sub, if offer.is_some() { 280.0 } else { 100.0 }, |ui| {
                if quiet_button(ui, None, "Revisar") {
                    self.page = Page::Opcoes;
                }
                if let Some((_, r)) = offer {
                    if outline_button(ui, "Aplicar recomendado") {
                        self.apply_recommended(r);
                    }
                }
            });
            divider(ui);
            // The shaders
            let (name, sub) = if shaders {
                ("Shaders prontos", format!("{} no cache: os próximos inícios são rápidos.", human_bytes(self.cache_bytes)))
            } else {
                ("Prepare os shaders", "Na primeira vez o jogo traduz todos (20 a 60 min). Deixe rodar.".to_owned())
            };
            App::step(ui, Icon::Chip, shaders, found && !shaders, name, &sub, 0.0, |_| {});
        });
        // The last session, where the window has room for it.
        if ui.available_height() > 186.0 {
            ui.add_space(6.0);
            self.last_session(ui);
        }
        ui.add_space((ui.available_height() - 78.0).clamp(10.0, 22.0));
        ui.horizontal(|ui| {
            if self.all_set() && quiet_button(ui, None, "Voltar") {
                self.steps = false;
            }
        });
        self.play_row(ui);
    }

    /// The last session in a line: its fps, its worst stretch, its hitches and a small curve; a click opens Logs.
    fn last_session(&mut self, ui: &mut egui::Ui) {
        let Some(log) = &self.log else { return };
        let Some((avg, low, _)) = log.fps_stats() else { return };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 96.0), Sense::click());
        let t = ui.ctx().animate_bool_responsive(resp.id, resp.hovered() || resp.has_focus());
        let p = ui.painter();
        p.rect_filled(rect, 14.0, glass());
        p.rect_stroke(rect, 14.0, Stroke::new(1.0_f32, lerp(LINE, PURPLE, t)), egui::StrokeKind::Inside);
        // The numbers run up as the page opens.
        let run = 1.0 - (1.0 - (self.opened.2.elapsed().as_secs_f32() / 0.8).min(1.0)).powi(3);
        if run < 1.0 {
            ui.ctx().request_repaint();
        }
        dial(p, Pos2::new(rect.left() + 52.0, rect.center().y + 4.0), 33.0, avg as f32 / 60.0 * run, &format!("{:.0}", avg as f32 * run), "fps");
        let mut x = rect.left() + 108.0;
        let title = if self.log_name == "play.log" { "última sessão" } else { "sessão anterior" };
        for (name, value) in [("pior trecho", format!("{:.1}", low as f32 * run)), ("a 30+ fps", format!("{:.0}%", log.share_at_least(29.5) as f32 * 100.0 * run)), ("travadas", format!("{:.0}", log.hitches.len() as f32 * run))] {
            let g = p.layout_no_wrap(name.to_owned(), egui::FontId::proportional(12.5), DIM);
            let w = g.size().x.max(48.0);
            p.galley(Pos2::new(x, rect.top() + 20.0), g, DIM);
            p.text(Pos2::new(x, rect.top() + 39.0), egui::Align2::LEFT_TOP, value, bold(25.0), TEXT);
            x += w + 26.0;
        }
        let area = Rect::from_min_max(Pos2::new(x + 4.0, rect.top() + 18.0), rect.max - Vec2::new(20.0, 16.0));
        if area.width() > 60.0 {
            spark(p, area, log);
            p.text(area.right_top() - Vec2::new(0.0, 6.0), egui::Align2::RIGHT_TOP, title, egui::FontId::proportional(11.5), DIM);
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.page = Page::Logs;
        }
    }

    /// The bar over the page's foot while options are changed: save or undo.
    fn options_bar(&mut self, ui: &mut egui::Ui) {
        let n = self.edits.len();
        egui::Frame::default()
            .fill(Color32::from_rgb(0x33, 0x14, 0x3c))
            .stroke(Stroke::new(1.0_f32, PINK.gamma_multiply(0.6)))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::symmetric(18, 10))
            .show(ui, |ui| {
                ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 38.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_height(38.0);
                    ui.label(strong(if n == 1 { "1 mudança não salva".to_owned() } else { format!("{n} mudanças não salvas") }, 14.5, TEXT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if big_button(ui, None, "Salvar", Vec2::new(110.0, 38.0), true) {
                            self.save_options();
                        }
                        if quiet_button(ui, None, "Desfazer") {
                            self.edits.clear();
                        }
                    });
                });
            });
    }

    fn page_opcoes(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            const TABS: [&str; 6] = ["Principal", "Lokes", "Imagem", "Memória", "Processador", "Áudio"];
            let names: Vec<&str> = TABS.iter().copied().take(options::GROUPS.len() + 1).collect();
            let mut tab = names[self.tab].to_owned();
            if pills(ui, &names, &mut tab, |c| c.to_owned()) {
                self.tab = names.iter().position(|n| *n == tab).unwrap_or(0);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.available_width() > 130.0 && quiet_button(ui, Some(Icon::Reload), "Recarregar") {
                    self.reload_options();
                }
            });
        });
        ui.add_space(8.0);
        let foot = if self.edits.is_empty() { 0.0 } else { 74.0 };
        let height = (ui.available_height() - foot).max(120.0);
        egui::ScrollArea::vertical().id_salt(("opcoes", self.tab)).max_height(height).auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 12.0);
            match self.tab.checked_sub(1).and_then(|g| options::GROUPS.get(g)) {
                Some(group) => self.options_group(ui, group),
                None => self.options_main(ui),
            }
            ui.add_space(12.0);
        });
        if foot > 0.0 {
            self.options_bar(ui);
        }
    }

    /// One group of options, a line each.
    fn options_group(&mut self, ui: &mut egui::Ui, group: &options::Group) {
        section(ui, group.title);
        card(ui, |ui| {
            let right = (ui.available_width() * 0.5).min(370.0);
            for (n, spec) in group.specs.iter().enumerate() {
                if n > 0 {
                    divider(ui);
                }
                let current = self.value(spec.key);
                let changed = self.edits.iter().any(|(k, _)| k == spec.key);
                let mut next = current.clone();
                App::row(ui, 0.0, right, spec.label, changed, spec.help, |ui| match &spec.kind {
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
                            && pills_width(ui, &choices.iter().map(|c| options::shown(c)).collect::<Vec<_>>()) <= right =>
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
                        ui.add(egui::TextEdit::singleline(&mut next).desired_width(180.0).margin(Margin::symmetric(12, 8)));
                    }
                });
                if next != current {
                    self.set(spec.key, next.trim().to_ascii_lowercase());
                }
            }
        });
        if group.title.starts_with("Memória") {
            ui.add_space(6.0);
            ui.label(text("Com o Smart Access Memory ligado na BIOS, a Ponte põe o heap gráfico direto na memória da placa.", 13.0, DIM));
        }
    }

    /// The first tab: what this PC is and what Lokes recommends for it, the presets, the profiles.
    fn options_main(&mut self, ui: &mut egui::Ui) {
        if let Some((pc, r)) = self.recommended() {
            section(ui, "Recomendado pro teu PC");
            let on = self.is_recommended(&r);
            card(ui, |ui| {
                let sub = format!("{:.0} GB de VRAM · {} GB de RAM · {} threads", pc.vram_mb as f64 / 1024.0, pc.ram_gb, pc.threads);
                let rect = App::row(ui, 58.0, 250.0_f32.min(ui.available_width() * 0.45), &pc.gpu, false, &sub, |ui| {
                    if on {
                        chip(ui, "Em uso", GOOD);
                    } else if outline_button(ui, &format!("Aplicar: {} + {}", r.preset, if r.series_s { "Series S" } else { "Series X" })) {
                        self.apply_recommended(&r);
                    }
                });
                step_badge(ui.painter(), Rect::from_center_size(Pos2::new(rect.left() + 21.0, rect.center().y), Vec2::splat(42.0)), Icon::Chip, on, false);
                ui.add_space(4.0);
                ui.add(egui::Label::new(text(&r.why, 13.0, DIM)).wrap());
            });
            ui.add_space(8.0);
        }
        // The presets as three cards; the one the options match now is lit.
        section(ui, "Predefinição gráfica");
        let current = options::PRESETS.iter().position(|p| p.values.iter().all(|(k, v)| self.value(k) == *v));
        let icons = [Icon::Bolt, Icon::Scale, Icon::Gem];
        ui.columns(options::PRESETS.len(), |cols| {
            // As tall as the longest text asks for.
            let inner = cols[0].available_width() - 32.0;
            let helps: Vec<_> = options::PRESETS.iter().map(|p| cols[0].painter().layout(p.help.to_owned(), egui::FontId::proportional(13.0), DIM, inner)).collect();
            let height = helps.iter().map(|g| g.size().y).fold(0.0, f32::max) + 96.0;
            for (i, (p, help)) in options::PRESETS.iter().zip(helps).enumerate() {
                let on = current == Some(i);
                let ui = &mut cols[i];
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
                let t = ui.ctx().animate_bool_responsive(resp.id, resp.hovered() || resp.has_focus());
                let q = ui.painter();
                q.rect_filled(rect, 14.0, glass());
                if on {
                    q.rect_filled(rect, 14.0, PINK.gamma_multiply(0.18));
                }
                let edge = if on { PINK } else { lerp(LINE, PURPLE, t) };
                q.rect_stroke(rect, 14.0, Stroke::new(if on { 1.8_f32 } else { 1.0 }, edge), egui::StrokeKind::Inside);
                let at = rect.min + Vec2::new(16.0, 16.0);
                icon(q, icons[i.min(2)], at + Vec2::splat(11.0), 22.0, if on { PINK } else { PURPLE });
                q.text(at + Vec2::new(0.0, 34.0), egui::Align2::LEFT_TOP, p.name, semi(16.5), TEXT);
                q.galley(at + Vec2::new(0.0, 60.0), help, DIM);
                let tag = if on { "Em uso" } else if i == 1 { "Recomendado" } else { "" };
                if !tag.is_empty() {
                    let c = if on { PINK } else { GOOD };
                    let g = q.layout_no_wrap(tag.to_owned(), semi(12.0), c);
                    let pill = Rect::from_min_size(Pos2::new(rect.right() - g.size().x - 34.0, at.y), Vec2::new(g.size().x + 20.0, 23.0));
                    q.rect_filled(pill, 11.5, c.gamma_multiply(0.16));
                    q.galley(pill.center() - g.size() / 2.0, g, c);
                }
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    for (k, v) in p.values {
                        self.set(k, (*v).to_owned());
                    }
                }
            }
        });
        if current.is_none() {
            ui.label(text("Personalizado: as opções não batem com nenhuma predefinição.", 13.0, DIM));
        }
        ui.add_space(12.0);
        section(ui, "Perfis");
        self.profiles_card(ui);
        ui.add_space(6.0);
        ui.label(text("Ao jogar, as mudanças são salvas sozinhas. O anterior fica como options.ini.antes-app.", 13.0, DIM));
    }

    /// Profiles: the options saved under a name ("Benchmark", "Bonito", "Leve") and put back in a click.
    fn profiles_card(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            card_title(ui, "Perfis de configuração", "Salve as opções de agora com um nome e troque entre elas num clique.");
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.profile_name)
                        .hint_text(text("Nome do perfil (ex.: Benchmark)", 14.0, DIM))
                        .desired_width(240.0)
                        .margin(Margin::symmetric(12, 9)),
                );
                if outline_button(ui, "Salvar perfil") {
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
            ui.add_space(8.0);
            if self.profiles.is_empty() {
                ui.label(text("Nenhum perfil ainda.", 13.0, DIM));
            }
            let mut apply = None;
            let mut remove = None;
            for (i, p) in self.profiles.iter().enumerate() {
                if i > 0 {
                    divider(ui);
                }
                ui.horizontal(|ui| {
                    ui.label(strong(&p.name, 14.5, TEXT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new(text("Apagar", 12.5, DIM)).frame(false)).clicked() {
                            remove = Some(p.path.clone());
                        }
                        if quiet_button(ui, None, "Usar") {
                            apply = Some((p.name.clone(), p.path.clone()));
                        }
                    });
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
        });
    }

    /// Saves: backups of the title's saves, put back with a backup of the ones there now first.
    fn page_saves(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width().min(820.0));
            let data = manage::title_data(&self.root);
            let here = manage::size_of(&data.join("saves"));
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(strong("Saves de agora", 16.0, TEXT));
                        ui.label(text(
                            if here > 0 {
                                format!("{} em data\\7952987A\\saves", human_bytes(here))
                            } else {
                                "Nenhum save ainda: jogue e salve uma vez.".to_owned()
                            },
                            13.0,
                            DIM,
                        ));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if quiet_button(ui, Some(Icon::Folder), "Abrir pasta") {
                            open(&data.join("saves"));
                        }
                        if big_button(ui, Some(Icon::Disk), "Fazer backup", Vec2::new(170.0, 40.0), here > 0) {
                            match manage::backup(&self.root, "") {
                                Ok(to) => {
                                    let name = to.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                                    self.message = Some((format!("Backup feito: backups\\{name}"), false));
                                }
                                Err(e) => self.message = Some((format!("Não fiz o backup: {e}"), true)),
                            }
                            self.backups = manage::backups(&self.root);
                        }
                    });
                });
            });
            ui.add_space(10.0);
            section(ui, "Backups");
            if self.backups.is_empty() {
                card(ui, |ui| {
                    ui.label(text("Nenhum backup ainda. Faça um antes de testar uma versão nova ou mexer nas opções.", 13.0, DIM));
                });
            }
            let mut restore = None;
            for b in &self.backups {
                let asked = self.confirm_restore.as_deref() == Some(b.path.as_path());
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(strong(&b.name, 14.5, TEXT));
                            ui.label(text(human_bytes(b.bytes), 12.5, DIM));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if quiet_button(ui, Some(Icon::Folder), "Abrir") {
                                open(&b.path);
                            }
                            if outline_button(ui, if asked { "Confirmar" } else { "Restaurar" }) {
                                restore = Some((b.path.clone(), asked));
                            }
                        });
                    });
                    if asked {
                        ui.label(text("Os saves de agora vão antes para um backup próprio (\"antes de restaurar\"). Clique em Confirmar.", 12.5, ORANGE));
                    }
                });
                ui.add_space(6.0);
            }
            match restore {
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
            ui.add_space(4.0);
            ui.label(text("Feche o jogo antes de restaurar. Os backups ficam na pasta backups, ao lado do Lokes.", 12.5, DIM));
        });
    }

    fn page_benchmark(&mut self, ui: &mut egui::Ui) {
        let ok = self.root.join("virage").join("record.py").exists();
        card(ui, |ui| {
            let help = "6 trechos, ~10 min, a mesma rota toda vez. Feche o Chrome e o Gerenciador de Tarefas, e não mexa no mouse.";
            App::row(ui, 0.0, 190.0, "Rota VIrage", false, help, |ui| {
                let busy = self.running.is_some();
                if big_button(ui, Some(Icon::Timer), if busy { "Rodando…" } else { "Rodar" }, Vec2::new(170.0, 48.0), ok && !busy) {
                    let mut args = vec!["-Bench", "virage-reference"];
                    if self.series_s {
                        args.push("-SeriesS");
                    }
                    self.launch("Benchmark", &args);
                }
            });
            if !ok {
                ui.label(text("O VIrage não está na pasta virage\\.", 13.0, BAD));
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if quiet_button(ui, Some(Icon::Reload), "Atualizar lista") {
                    self.reload_runs();
                }
                if quiet_button(ui, Some(Icon::Folder), "Pasta bench") {
                    open(&self.root.join("bench"));
                }
                if let Some(r) = self.runs.get(self.compare) {
                    if quiet_button(ui, None, "Abrir o teste 'Depois'") {
                        open(&r.folder);
                    }
                }
            });
        });
        ui.add_space(12.0);
        if self.runs.is_empty() {
            card(ui, |ui| {
                ui.label(text("Nenhum teste ainda. Rode o primeiro e ele aparece aqui.", 14.0, DIM));
            });
            return;
        }
        let label = |r: &bench::Run| format!("{} · {}", bench::when(&r.name), r.fps.map_or("—".to_owned(), |f| format!("{f:.1} fps")));
        let names: Vec<String> = self.runs.iter().map(label).collect();
        section(ui, "Comparar dois testes");
        ui.columns(2, |cols| {
            for (col, (tag, which, id, color)) in cols.iter_mut().zip([("ANTES", self.base, "base", DIM), ("DEPOIS", self.compare, "compare", PINK)]) {
                let mut pick = which;
                egui::Frame::default()
                    .fill(glass())
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::same(12))
                    .show(col, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(tag).font(semi(11.5)).color(color).extra_letter_spacing(1.2));
                        egui::ComboBox::from_id_salt(id).selected_text(names.get(pick).cloned().unwrap_or_default()).width(ui.available_width()).show_ui(ui, |ui| {
                            for (i, n) in names.iter().enumerate() {
                                ui.selectable_value(&mut pick, i, n);
                            }
                        });
                        if let Some(r) = self.runs.get(pick) {
                            let (s, c) = match (&r.failure, r.status.as_str()) {
                                (Some(f), _) => (format!("não terminou ({f})"), BAD),
                                (None, "complete") => ("completo".to_owned(), GOOD),
                                (None, s) => (s.to_owned(), GOOD),
                            };
                            ui.add(egui::Label::new(text(format!("{s} · exe {}", r.exe_sha.get(..8).unwrap_or("")), 12.5, c)).truncate());
                        }
                    });
                if id == "base" {
                    self.base = pick;
                } else {
                    self.compare = pick;
                }
            }
        });
        let (Some(a), Some(b)) = (self.runs.get(self.base), self.runs.get(self.compare)) else { return };
        // The totals, then pass by pass.
        ui.add_space(10.0);
        let (fa, fb) = (a.fps.unwrap_or(0.0), b.fps.unwrap_or(0.0));
        let diff = if fa > 0.0 { (fb / fa - 1.0) * 100.0 } else { 0.0 };
        ui.columns(3, |cols| {
            stat(&mut cols[0], "fps médio antes", &format!("{fa:.1}"), DIM);
            stat(&mut cols[1], "fps médio depois", &format!("{fb:.1}"), PINK);
            stat(&mut cols[2], "diferença", &format!("{diff:+.1}%"), if diff > 1.0 { GOOD } else if diff < -1.0 { BAD } else { TEXT });
        });
        ui.add_space(10.0);
        card(ui, |ui| {
            card_title(ui, "Trecho a trecho", "barra cinza = antes, rosa = depois; à direita o 1% pior");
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
                    p.line_segment([Pos2::new(x30, rect.top()), Pos2::new(x30, rect.bottom())], Stroke::new(1.0_f32, CYAN.gamma_multiply(0.5)));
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
            ui.add_space(4.0);
            ui.label(text("Linha azul = 30 fps.", 11.5, DIM));
        });
    }

    fn page_logs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let mut name = self.log_name.to_owned();
            if pills(ui, &["play.log", "play-anterior.log"], &mut name, |c| if c == "play.log" { "Última sessão".into() } else { "Sessão anterior".into() }) {
                self.log_name = if name == "play.log" { "play.log" } else { "play-anterior.log" };
                self.reload_log();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if quiet_button(ui, Some(Icon::Folder), "Pasta logs") {
                    open(&self.root.join("logs"));
                }
                if quiet_button(ui, Some(Icon::Reload), "Recarregar") {
                    self.reload_log();
                }
            });
        });
        ui.add_space(10.0);
        let Some(log) = &self.log else {
            card(ui, |ui| {
                ui.label(text(format!("Não há logs\\{} ainda: jogue uma vez.", self.log_name), 14.0, DIM));
            });
            return;
        };
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 10.0);
            let mut stats: Vec<(&str, String, Color32)> = Vec::new();
            if let Some((avg, min, _)) = log.fps_stats() {
                stats.push(("fps médio no mundo", format!("{avg:.1}"), PINK));
                stats.push(("pior trecho (5 s)", format!("{min:.1}"), TEXT));
                stats.push(("tempo a 30+ fps", format!("{:.0}%", log.share_at_least(29.5) * 100.0), TEXT));
            }
            stats.push(("travadas (>60 ms)", log.hitches.len().to_string(), if log.hitches.len() > 10 { BAD } else { TEXT }));
            if let Some((used, budget)) = log.memory {
                stats.push(("VRAM usada / limite", format!("{:.1}/{:.1}", used as f64 / 1024.0, budget as f64 / 1024.0), if used > budget { BAD } else { TEXT }));
            }
            ui.columns(stats.len(), |cols| {
                for (col, (title, value, color)) in cols.iter_mut().zip(&stats) {
                    stat(col, title, value, *color);
                }
            });
            ui.add_space(12.0);
            card(ui, |ui| {
                let when = log.first.as_ref().map(|f| format!("sessão de {} UTC", f.replace('T', " "))).unwrap_or_default();
                card_title(ui, "fps na sessão", &when);
                fps_chart(ui, &log.samples);
                ui.horizontal(|ui| {
                    legend(ui, PINK, "no mundo");
                    legend(ui, DIM, "menus e carregando");
                    legend(ui, CYAN, "30 fps");
                });
            });
            ui.add_space(12.0);
            if let Some(line) = &log.raio_x_cpu {
                card(ui, |ui| {
                    card_title(ui, "Raio-X CPU", "onde o envio de comandos gasta o processador, em ms por quadro");
                    let stages = logs::raio_x_stages(line);
                    let top = stages.iter().map(|s| s.1).fold(0.0_f64, f64::max).max(0.001);
                    for (name, ms) in stages.iter().take(10) {
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(Vec2::new(230.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.set_width(230.0);
                                ui.label(text(name, 13.0, TEXT));
                            });
                            let full = (ui.available_width() - 70.0).max(10.0);
                            let (rect, _) = ui.allocate_exact_size(Vec2::new(full, 14.0), Sense::hover());
                            ui.painter().rect_filled(rect, 7.0, BG);
                            let fill = Rect::from_min_size(rect.min, Vec2::new((full * (*ms / top) as f32).max(14.0), rect.height()));
                            rounded_gradient(ui.painter(), fill, 7.0, PURPLE, PINK);
                            ui.label(strong(format!("{ms:.2}"), 13.0, TEXT));
                        });
                    }
                });
            } else {
                card(ui, |ui| {
                    card_title(ui, "Raio-X CPU", "desligado");
                    ui.label(text("Ligue o Raio-X nas Opções para ver onde o processador gasta tempo.", 13.5, DIM));
                });
            }
            if !log.errors.is_empty() {
                ui.add_space(12.0);
                card(ui, |ui| {
                    card_title(ui, "Erros no log", "");
                    for e in &log.errors {
                        ui.label(RichText::new(e).size(12.5).monospace().color(BAD));
                    }
                });
            }
            ui.add_space(10.0);
        });
    }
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
    p.line_segment([Pos2::new(rect.left(), y30), Pos2::new(rect.right(), y30)], Stroke::new(1.5_f32, CYAN.gamma_multiply(0.8)));
    p.text(Pos2::new(rect.left() - 8.0, y30), egui::Align2::RIGHT_CENTER, "30", semi(11.5), CYAN);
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
    let size = Vec2::new(44.0, 34.0);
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
        if self.running.is_some() {
            // Once a second, for the clock: the game has the card to itself.
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        // The lights behind the window move at 30 frames a second, only while it is in front and nothing runs.
        let step = std::mem::replace(&mut self.ticked, Instant::now()).elapsed().min(Duration::from_millis(100)).as_secs_f32();
        let lively = self.running.is_none() && ctx.input(|i| i.focused && !i.viewport().minimized.unwrap_or(false));
        let now = clock(ctx) + if lively { step } else { 0.0 };
        set_clock(ctx, now);
        if lively {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        if (self.opened.0, self.opened.1) != (self.page, self.tab) {
            self.opened = (self.page, self.tab, Instant::now());
        }
        // The scenery over the whole window, clear on Jogar and shaded elsewhere; it leans a little to the pointer.
        let screen = ctx.screen_rect();
        let open = ctx.animate_value_with_time(egui::Id::new("clear"), if self.page == Page::Jogar { 0.0 } else { 0.58 }, 0.25);
        let lean = ctx.pointer_latest_pos().filter(|_| screen.is_positive()).map_or(Vec2::ZERO, |p| (p - screen.center()) / screen.size() * 2.0);
        let shift = Vec2::new(
            ctx.animate_value_with_time(egui::Id::new("lean-x"), lean.x, 0.35),
            ctx.animate_value_with_time(egui::Id::new("lean-y"), lean.y, 0.35),
        );
        let behind = ctx.layer_painter(egui::LayerId::background());
        backdrop(&behind, screen, self.art.as_ref(), shift, open, now);
        egui::SidePanel::left("nav")
            .exact_width(232.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::default().fill(Color32::from_rgba_unmultiplied(0x0d, 0x07, 0x18, 170)).inner_margin(Margin::symmetric(16, 18)))
            .show(ctx, |ui| self.sidebar(ui));
        egui::CentralPanel::default().frame(egui::Frame::default()).show(ctx, |ui| {
            let full = ui.max_rect();
            // The top strip moves the window; a double click maximizes it.
            let bar = Rect::from_min_size(full.min, Vec2::new(full.width() - 140.0, 40.0));
            let drag = ui.interact(bar, egui::Id::new("drag-top"), Sense::click_and_drag());
            if drag.double_clicked() {
                let maxed = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maxed));
            } else if drag.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            window_buttons(ui, full);
            egui::Frame::default().inner_margin(Margin { left: 40, right: 32, top: 38, bottom: 20 }).show(ui, |ui| {
                // Pages stay readable on a wide window.
                let w = ui.available_width().min(if self.page == Page::Jogar { 700.0 } else { 1060.0 });
                ui.allocate_ui_with_layout(Vec2::new(w, ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(w);
                    let all_set = self.all_set();
                    let (title, sub) = match self.page {
                        Page::Jogar if self.running.is_some() => ("Rodando", "Bom jogo. O Lokes fica quieto até tu voltar."),
                        Page::Jogar if all_set => ("Bora jogar?", "Está tudo pronto. Escolha o modo e aperte o play."),
                        Page::Jogar => ("Preparar o jogo", "Faltam só os passos acesos."),
                        Page::Opcoes => ("Opções", "Tudo do options.ini, sem abrir o arquivo."),
                        Page::Benchmark => ("Benchmark", "A mesma rota do VIrage toda vez: compare duas versões ou configurações."),
                        Page::Logs => ("Logs", "A última sessão: fps, travadas, VRAM e o Raio-X."),
                        Page::Saves => ("Saves", "Backup dos teus saves antes de testar algo novo, e de volta num clique."),
                    };
                    App::title(ui, title, sub);
                    // Ids of its own for each page and tab, so that no state goes from one to another.
                    const FADE: f32 = 0.20;
                    let shown = (self.opened.2.elapsed().as_secs_f32() / FADE).min(1.0);
                    if shown < 1.0 {
                        ctx.request_repaint();
                        ui.set_opacity(0.25 + 0.75 * shown);
                    }
                    ui.push_id(("page", self.page as u8, self.tab), |ui| match self.page {
                        Page::Jogar => self.page_jogar(ui),
                        Page::Opcoes => self.page_opcoes(ui),
                        Page::Benchmark => {
                            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                                ui.set_width(ui.available_width() - 12.0);
                                self.page_benchmark(ui);
                            });
                        }
                        Page::Logs => self.page_logs(ui),
                        Page::Saves => self.page_saves(ui),
                    });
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

/// A session's fps as a small curve, the world only.
fn spark(p: &egui::Painter, area: Rect, log: &logs::Summary) {
    let v: Vec<f32> = log.world().map(|s| s.fps as f32).collect();
    if v.len() < 2 {
        return;
    }
    let top = v.iter().copied().fold(30.0_f32, f32::max);
    let points = v
        .iter()
        .enumerate()
        .map(|(i, f)| Pos2::new(area.left() + area.width() * i as f32 / (v.len() - 1) as f32, area.bottom() - area.height() * f / top))
        .collect::<Vec<_>>();
    curve(p, &points, area.bottom());
}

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
