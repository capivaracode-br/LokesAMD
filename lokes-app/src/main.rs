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
    last_exit: Option<String>,
    series_s: bool,
    intro: bool,
    // Opções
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
    game_dir: Option<String>,
    cache_bytes: u64,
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
    fn new(cc: &eframe::CreationContext<'_>) -> App {
        theme(&cc.egui_ctx);
        let root = find_root();
        let mut app = App {
            root,
            page: Page::Jogar,
            message: None,
            running: None,
            last_exit: None,
            series_s: true,
            intro: false,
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
                let ctx = cc.egui_ctx.clone();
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
            logo: eframe::icon_data::from_png_bytes(LOGO_PNG).ok().map(|icon| {
                let image = egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
                cc.egui_ctx.load_texture("logo", image, egui::TextureOptions::LINEAR)
            }),
        };
        // LOKES_PAGE=opcoes|benchmark|logs|saves: open on that page (for a shortcut of its own).
        app.page = match std::env::var("LOKES_PAGE").unwrap_or_default().as_str() {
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
        self.log = std::fs::read(self.root.join("logs").join(self.log_name))
            .ok()
            .map(|b| logs::parse(&String::from_utf8_lossy(&b)));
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

    /// The bar on the left: the logo, the pages, the city at its foot, the version.
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let full = ui.max_rect();
        // The art first, behind everything, over the bottom third.
        let art = Rect::from_min_max(Pos2::new(full.left() - 16.0, full.bottom() - 330.0), Pos2::new(full.right() + 16.0, full.bottom() - 110.0));
        sidebar_art(&ui.painter().with_clip_rect(art), art);
        let below = Rect::from_min_max(Pos2::new(art.left(), art.bottom()), Pos2::new(art.right(), full.bottom() + 18.0));
        ui.painter().rect_filled(below, 0.0, Color32::from_rgb(0x16, 0x06, 0x22));
        // The window moves by its sidebar's top too.
        let drag = ui.interact(Rect::from_min_size(full.min - Vec2::new(16.0, 18.0), Vec2::new(full.width() + 32.0, 110.0)), egui::Id::new("drag-side"), Sense::click_and_drag());
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        ui.add_space(8.0);
        // The logo: the L mark, the name beside it, and a pink tag under the name.
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 72.0), Sense::hover());
        let p = ui.painter();
        let mark = Rect::from_min_size(rect.left_top() + Vec2::new(0.0, 4.0), Vec2::splat(64.0));
        if let Some(logo) = &self.logo {
            p.image(logo.id(), mark, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
        let g = p.layout_no_wrap("LOKES".into(), bold(32.0), Color32::WHITE);
        let at = Pos2::new(mark.right() + 10.0, rect.top() + 2.0);
        p.galley(at + Vec2::new(2.0, 2.0), g.clone(), PINK.gamma_multiply(0.6));
        p.galley(at, g.clone(), Color32::WHITE);
        let tag = Rect::from_min_size(Pos2::new(at.x, at.y + g.size().y + 2.0), Vec2::new(118.0, 22.0));
        let skew = 5.0;
        p.add(egui::Shape::convex_polygon(
            vec![tag.left_top() + Vec2::new(skew, 0.0), tag.right_top() + Vec2::new(skew, 0.0), tag.right_bottom(), tag.left_bottom()],
            PINK,
            Stroke::new(2.0_f32, BG),
        ));
        p.text(tag.center() + Vec2::new(skew / 2.0, 0.0), egui::Align2::CENTER_CENTER, "AMD EDITION", bold(12.5), Color32::WHITE);
        ui.add_space(22.0);
        for (page, icon, name) in [
            (Some(Page::Jogar), "▶", "Jogar"),
            (Some(Page::Opcoes), "⚙", "Opções"),
            (Some(Page::Saves), "💾", "Saves"),
            (Some(Page::Benchmark), "⏱", "Benchmark"),
            (Some(Page::Logs), "☰", "Logs"),
        ] {
            let selected = page == Some(self.page);
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::click());
            let hover = ui.ctx().animate_bool_responsive(resp.id, resp.hovered() && !selected);
            let p = ui.painter();
            if selected {
                p.rect_filled(rect, 10.0, PINK.gamma_multiply(0.18));
                p.rect_stroke(rect, 10.0, Stroke::new(1.5_f32, PINK), egui::StrokeKind::Inside);
            } else if hover > 0.0 {
                p.rect_filled(rect, 10.0, CARD.gamma_multiply(hover));
            }
            let color = if selected { PINK } else if resp.hovered() { TEXT } else { DIM };
            p.text(rect.left_center() + Vec2::new(22.0, 0.0), egui::Align2::CENTER_CENTER, icon, egui::FontId::proportional(18.0), color);
            p.text(rect.left_center() + Vec2::new(46.0, 0.0), egui::Align2::LEFT_CENTER, name, semi(16.0), if selected { Color32::WHITE } else { color });
            if page == Some(Page::Opcoes) && !self.edits.is_empty() {
                let c = rect.right_center() - Vec2::new(18.0, 0.0);
                p.circle_filled(c, 9.0, PINK);
                p.text(c, egui::Align2::CENTER_CENTER, self.edits.len().to_string(), bold(11.0), Color32::WHITE);
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                match page {
                    Some(page) => self.page = page,
                    None => open(&self.root.join("data").join("7952987A").join("saves")),
                }
            }
            ui.add_space(4.0);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            // Bottom up: the version, then what is running, then the GitHub card.
            let small = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| {
                egui::Frame::default()
                    .fill(Color32::from_rgba_unmultiplied(0x0d, 0x07, 0x18, 225))
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| add(ui));
                    })
                    .response
            };
            let (update, zip) = {
                let found = self.found.lock().unwrap();
                (found.update.clone(), found.update_zip.clone())
            };
            let confirm = self.confirm_update;
            let resp = small(ui, &mut |ui| match &update {
                Some(tag) => {
                    ui.label(strong(if confirm { "Clique de novo".to_owned() } else { format!("{tag} disponível") }, 13.5, PINK));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(text(if zip.is_some() { "Atualizar" } else { "Baixar" }, 12.5, PINK));
                    });
                }
                None => {
                    ui.label(strong(concat!("v", env!("CARGO_PKG_VERSION")), 13.5, TEXT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(text("Créditos", 12.5, DIM));
                    });
                }
            });
            if resp.interact(Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                if let (Some(tag), Some(zip)) = (&update, &zip) {
                    if self.confirm_update {
                        self.update_now(tag, zip);
                    } else {
                        self.confirm_update = true;
                        self.message = Some((
                            format!("Atualizar para {tag}: o Lokes fecha, baixa e instala sozinho, e abre de novo. Saves, cache, logs e options.ini ficam. Clique de novo no cartão para confirmar."),
                            false,
                        ));
                    }
                } else if update.is_some() {
                    open(Path::new(system::RELEASES));
                } else {
                    open(&self.root.join("CREDITOS.txt"));
                }
            }
            ui.add_space(6.0);
            let running = self.running.as_ref().map(|r| (r.what, r.since.elapsed().as_secs()));
            let time = ui.input(|i| i.time);
            let resp = small(ui, &mut |ui| {
                let (dot, _) = ui.allocate_exact_size(Vec2::new(26.0, 30.0), Sense::hover());
                match running {
                    Some((what, secs)) => {
                        let pulse = (time * 3.0).sin() as f32 * 0.3 + 0.7;
                        ui.painter().circle_filled(dot.center(), 5.0, GOOD.gamma_multiply(pulse));
                        ui.vertical(|ui| {
                            ui.label(strong(format!("{what} rodando"), 13.5, GOOD));
                            ui.label(text(format!("{}:{:02} min", secs / 60, secs % 60), 11.5, DIM));
                        });
                    }
                    None => {
                        ui.painter().text(dot.center(), egui::Align2::CENTER_CENTER, "⌥", bold(18.0), TEXT);
                        ui.vertical(|ui| {
                            ui.label(strong("GitHub", 13.5, TEXT));
                            ui.label(text("Código e novas versões", 11.5, DIM));
                        });
                    }
                }
            });
            if running.is_none() && resp.interact(Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                open(Path::new(system::RELEASES));
            }
        });
    }

    /// The page's title, the line under it, and the last message as a banner.
    fn title(&mut self, ui: &mut egui::Ui, title: &str, sub: &str) {
        ui.label(heading(title, 40.0, Color32::WHITE));
        ui.label(text(sub, 16.0, DIM));
        if let Some((msg, bad)) = self.message.clone() {
            ui.add_space(10.0);
            let color = if bad { BAD } else { CYAN };
            let mut close = false;
            egui::Frame::default()
                .fill(color.gamma_multiply(0.12))
                .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.5)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(14, 9))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        info_icon(ui, color);
                        ui.add(egui::Label::new(text(msg, 14.0, TEXT)).wrap());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new(text("✕", 13.0, DIM)).frame(false)).clicked() {
                                close = true;
                            }
                        });
                    });
                });
            if close {
                self.message = None;
            }
        }
        ui.add_space(16.0);
    }

    /// A setting's row: its name and help on the left, its control on the right.
    fn row(ui: &mut egui::Ui, name: &str, changed: bool, help: &str, control: impl FnOnce(&mut egui::Ui)) {
        let width = ui.available_width();
        let right = 330.0_f32.min(width * 0.45);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(Vec2::new(width - right, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(width - right);
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.horizontal(|ui| {
                    ui.label(strong(name, 15.0, TEXT));
                    if changed {
                        chip(ui, "mudou", PINK);
                    }
                });
                if !help.is_empty() {
                    ui.add(egui::Label::new(text(help, 12.5, DIM)).wrap());
                }
            });
            ui.allocate_ui_with_layout(Vec2::new(right, 30.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.set_width(right);
                ui.spacing_mut().item_spacing.x = 10.0;
                control(ui);
            });
        });
    }

    /// One of Jogar's steps: badge, title and line under it, and the control on the right.
    fn step(ui: &mut egui::Ui, n: usize, done: bool, next: bool, title: &str, sub: &str, control: impl FnOnce(&mut egui::Ui)) {
        egui::Frame::default()
            .fill(if next { Color32::from_rgba_unmultiplied(0x2a, 0x14, 0x40, 230) } else { glass() })
            .stroke(Stroke::new(1.0_f32, if next { PINK.gamma_multiply(0.45) } else { LINE }))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    step_badge(ui, n, done, next);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(strong(title, 16.0, TEXT));
                        ui.label(text(sub, 13.0, DIM));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control);
                });
            });
        ui.add_space(8.0);
    }

    fn page_jogar(&mut self, ui: &mut egui::Ui) {
        let found = self.game_dir.is_some();
        let preset = options::PRESETS.iter().find(|p| p.values.iter().all(|(k, v)| self.value(k) == *v)).map(|p| p.name);
        let shaders = self.cache_bytes > 512 * 1024 * 1024;
        // 1: the folder
        if found {
            let dir = self.game_dir.clone().unwrap_or_default();
            App::step(ui, 1, true, false, "Jogo encontrado", &dir, |ui| {
                if ui.add_enabled(!self.picking, egui::Button::new("Trocar pasta")).clicked() {
                    self.pick_folder();
                }
            });
        } else {
            App::step(ui, 1, false, true, "Escolha a pasta do jogo", "A pasta onde o jogo está, a que tem o game_scarlett_master.exe.", |ui| {
                if outline_button(ui, if self.picking { "Escolhendo…" } else { "Selecionar pasta" }) {
                    self.pick_folder();
                }
            });
        }
        // 2: the console
        let console = if self.series_s { "Series S" } else { "Series X" };
        App::step(ui, 2, found, false, &format!("Console: Xbox {console}"), if self.series_s { "Recomendado em placas de 8 GB." } else { "Pede 12 GB de VRAM ou mais." }, |ui| {
            let mut v = console.to_owned();
            if pills(ui, &["Series X", "Series S"], &mut v, |c| c.to_owned()) {
                self.series_s = v == "Series S";
            }
        });
        // 3: the options, and what Lokes recommends for this PC
        let rec = self.recommended();
        let on_rec = rec.as_ref().is_some_and(|(_, r)| self.is_recommended(r));
        let sub = match (&rec, preset) {
            (Some(_), _) if on_rec => "Recomendado pro teu PC".to_owned(),
            (Some((_, r)), Some(name)) => format!("Predefinição {name} · recomendado pro teu PC: {}", r.preset),
            (Some((_, r)), None) => format!("Personalizado · recomendado pro teu PC: {}", r.preset),
            (None, Some(name)) => format!("Predefinição {name}"),
            (None, None) => "Personalizado".to_owned(),
        };
        let sub = if self.edits.is_empty() { sub } else { format!("{sub} · {} mudança(s) a salvar", self.edits.len()) };
        App::step(ui, 3, found, false, "Suas configurações", &sub, |ui| {
            if ui.button("Revisar").clicked() {
                self.page = Page::Opcoes;
            }
            if let Some((_, r)) = &rec {
                if !on_rec && outline_button(ui, "Aplicar recomendado") {
                    self.apply_recommended(r);
                }
            }
        });
        // 4: the shaders
        let (title, sub) = if shaders {
            ("Shaders prontos", format!("{:.1} GB no cache: os próximos inícios são rápidos.", self.cache_bytes as f64 / (1u64 << 30) as f64))
        } else {
            ("Prepare os shaders", "Na primeira vez o jogo traduz todos (20 a 60 min). Deixe rodar.".to_owned())
        };
        App::step(ui, 4, shaders, found && !shaders, title, &sub, |_| {});
        // The tip.
        egui::Frame::default()
            .fill(glass())
            .stroke(Stroke::new(1.0_f32, LINE))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(16, 11))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    info_icon(ui, CYAN);
                    ui.label(text("Com o Smart Access Memory ligado na BIOS, a Ponte põe o heap gráfico direto na memória da placa.", 13.5, TEXT));
                });
            });
        // The play button at the bottom right, the intro switch beside it.
        let room = ui.available_height() - 70.0;
        if room > 0.0 {
            ui.add_space(room);
        } else {
            ui.add_space(16.0);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let busy = self.running.is_some();
            let label = if busy { "Rodando…" } else { "▶   Jogar" };
            if big_button(ui, label, 230.0, 58.0, found && !busy) {
                let mut args = Vec::new();
                if self.series_s {
                    args.push("-SeriesS");
                }
                if self.intro {
                    args.push("-Intro");
                }
                self.launch("Jogo", &args);
            }
            ui.add_space(18.0);
            ui.label(text("Vídeo de abertura", 14.0, DIM));
            switch(ui, &mut self.intro);
        });
    }

    /// The bar over the options: what changed, and save or undo.
    fn options_bar(&mut self, ui: &mut egui::Ui) {
        let n = self.edits.len();
        egui::Frame::default()
            .fill(if n > 0 { PINK.gamma_multiply(0.10) } else { CARD })
            .stroke(Stroke::new(1.0_f32, if n > 0 { PINK.gamma_multiply(0.5) } else { LINE }))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(16, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if n > 0 {
                        ui.label(strong(format!("{n} mudança(s) não salva(s)"), 14.5, PINK));
                    } else {
                        ui.label(text("Tudo salvo no options.ini", 14.0, DIM));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let save = egui::Button::new(strong("Salvar", 14.5, Color32::WHITE)).fill(PINK).corner_radius(CornerRadius::same(8));
                        if ui.add_enabled(n > 0, save).clicked() {
                            self.save_options();
                        }
                        if ui.add_enabled(n > 0, egui::Button::new("Desfazer")).clicked() {
                            self.edits.clear();
                        }
                        if ui.button("↻ Recarregar").clicked() {
                            self.reload_options();
                        }
                    });
                });
            });
    }

    fn page_opcoes(&mut self, ui: &mut egui::Ui) {
        self.options_bar(ui);
        ui.add_space(10.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 10.0);
            // The presets as three cards; the one the options match now is lit.
            let current = options::PRESETS.iter().position(|p| p.values.iter().all(|(k, v)| self.value(k) == *v));
            if let Some((pc, r)) = self.recommended() {
                section(ui, "Recomendado pro teu PC");
                let on = self.is_recommended(&r);
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(strong(&pc.gpu, 16.0, TEXT));
                            ui.label(text(
                                format!("{:.0} GB de VRAM · {} GB de RAM · {} threads", pc.vram_mb as f64 / 1024.0, pc.ram_gb, pc.threads),
                                13.0,
                                DIM,
                            ));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if on {
                                chip(ui, "EM USO", GOOD);
                            } else if outline_button(ui, &format!("Aplicar: {} + {}", r.preset, if r.series_s { "Series S" } else { "Series X" })) {
                                self.apply_recommended(&r);
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(text(&r.why, 13.0, DIM)).wrap());
                });
                ui.add_space(8.0);
            }
            section(ui, "Predefinição gráfica");
            let icons = ["⚡", "⚖", "✨"];
            ui.columns(options::PRESETS.len(), |cols| {
                for (i, p) in options::PRESETS.iter().enumerate() {
                    let on = current == Some(i);
                    let resp = egui::Frame::default()
                        .fill(if on { PINK.gamma_multiply(0.14) } else { CARD })
                        .stroke(Stroke::new(if on { 1.5_f32 } else { 1.0 }, if on { PINK } else { LINE }))
                        .corner_radius(CornerRadius::same(14))
                        .inner_margin(Margin::same(14))
                        .show(&mut cols[i], |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_min_height(92.0);
                            ui.horizontal(|ui| {
                                ui.label(text(icons.get(i).copied().unwrap_or("•"), 20.0, if on { PINK } else { PURPLE }));
                                ui.label(strong(p.name, 16.0, TEXT));
                                if i == 1 {
                                    chip(ui, "RECOMENDADO", GOOD);
                                }
                            });
                            ui.add(egui::Label::new(text(p.help, 12.5, DIM)).wrap());
                        })
                        .response
                        .interact(Sense::click());
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        for (k, v) in p.values {
                            self.set(k, (*v).to_owned());
                        }
                    }
                }
            });
            if current.is_none() {
                ui.label(text("Personalizado: as opções abaixo não batem com nenhuma predefinição.", 12.5, DIM));
            }
            ui.add_space(8.0);
            for group in options::GROUPS {
                section(ui, group.title);
                card(ui, |ui| {
                    for (n, spec) in group.specs.iter().enumerate() {
                        if n > 0 {
                            divider(ui);
                        }
                        let current = self.value(spec.key);
                        let changed = self.edits.iter().any(|(k, _)| k == spec.key);
                        let mut next = current.clone();
                        App::row(ui, spec.label, changed, spec.help, |ui| match &spec.kind {
                            options::Kind::Choice(choices)
                                if choices.len() == 2 && choices.contains(&"on") && choices.contains(&"off") && (current == "on" || current == "off") =>
                            {
                                let mut on = current == "on";
                                if switch(ui, &mut on).changed() {
                                    next = if on { "on" } else { "off" }.to_owned();
                                }
                            }
                            options::Kind::Choice(choices) if choices.len() <= 5 && choices.contains(&current.as_str()) => {
                                pills(ui, choices, &mut next, |c| c.to_owned());
                            }
                            options::Kind::Choice(choices) => {
                                egui::ComboBox::from_id_salt(spec.key).selected_text(&current).width(200.0).show_ui(ui, |ui| {
                                    for c in choices.iter() {
                                        ui.selectable_value(&mut next, (*c).to_owned(), *c);
                                    }
                                    if !choices.contains(&current.as_str()) {
                                        ui.selectable_value(&mut next, current.clone(), current.as_str());
                                    }
                                });
                            }
                            options::Kind::Text => {
                                ui.add(egui::TextEdit::singleline(&mut next).desired_width(200.0).margin(Margin::symmetric(10, 6)));
                            }
                        });
                        if next != current {
                            self.set(spec.key, next.trim().to_ascii_lowercase());
                        }
                    }
                });
                ui.add_space(6.0);
            }
            ui.add_space(4.0);
            ui.label(text("Ao jogar, as mudanças são salvas sozinhas. O anterior fica como options.ini.antes-app.", 12.5, DIM));
            ui.add_space(10.0);
            self.profiles_card(ui);
            ui.add_space(10.0);
        });
    }

    /// Profiles: the options saved under a name ("Benchmark", "Bonito", "Leve") and put back in a click.
    fn profiles_card(&mut self, ui: &mut egui::Ui) {
        section(ui, "Perfis");
        card(ui, |ui| {
            card_title(ui, "Perfis de configuração", "Salve as opções de agora com um nome e troque entre elas num clique.");
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.profile_name)
                        .hint_text("Nome do perfil (ex.: Benchmark)")
                        .desired_width(260.0)
                        .min_size(Vec2::new(0.0, 32.0)),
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
                        if outline_button(ui, "Usar") {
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
                        if outline_button(ui, "Abrir pasta") {
                            open(&data.join("saves"));
                        }
                        if big_button(ui, "Fazer backup", 170.0, 38.0, here > 0) {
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
                            if outline_button(ui, "Abrir") {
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
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(strong("Rota VIrage", 17.0, TEXT));
                    ui.label(text("6 trechos, ~10 min, a mesma rota toda vez.", 13.0, DIM));
                    ui.label(text("Feche o Chrome e o Gerenciador de Tarefas, e não mexa no mouse.", 13.0, DIM));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let busy = self.running.is_some();
                    if big_button(ui, if busy { "RODANDO…" } else { "⏱  RODAR" }, 170.0, 48.0, ok && !busy) {
                        let mut args = vec!["-Bench", "virage-reference"];
                        if self.series_s {
                            args.push("-SeriesS");
                        }
                        self.launch("Benchmark", &args);
                    }
                });
            });
            if !ok {
                ui.label(text("O VIrage não está na pasta virage\\.", 13.0, BAD));
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button("↻ Atualizar lista").clicked() {
                    self.reload_runs();
                }
                if ui.button("Pasta bench").clicked() {
                    open(&self.root.join("bench"));
                }
                if let Some(r) = self.runs.get(self.compare) {
                    if ui.button("Abrir o teste 'Depois'").clicked() {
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
                    .fill(CARD)
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .corner_radius(CornerRadius::same(12))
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
                                (Some(f), _) => (format!("{} ({f})", r.status), BAD),
                                (None, s) => (s.to_owned(), GOOD),
                            };
                            ui.label(text(format!("{s} · exe {}", r.exe_sha.get(..8).unwrap_or("")), 12.0, c));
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
            stat(&mut cols[0], "fps médio antes", &format!("{fa:.1}"), DIM, "");
            stat(&mut cols[1], "fps médio depois", &format!("{fb:.1}"), PINK, "");
            stat(&mut cols[2], "diferença", &format!("{diff:+.1}%"), if diff > 1.0 { GOOD } else if diff < -1.0 { BAD } else { TEXT }, "");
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
                if ui.button("Pasta logs").clicked() {
                    open(&self.root.join("logs"));
                }
                if ui.button("↻ Recarregar").clicked() {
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
                stats.push(("pior trecho (5 s)", format!("{min:.1}"), CYAN));
                stats.push(("tempo a 30+ fps", format!("{:.0}%", log.share_at_least(29.5) * 100.0), GOOD));
            }
            stats.push(("travadas (>60 ms)", log.hitches.len().to_string(), if log.hitches.len() > 10 { BAD } else { TEXT }));
            if let Some((used, budget)) = log.memory {
                stats.push(("VRAM usada / limite", format!("{:.1}/{:.1}", used as f64 / 1024.0, budget as f64 / 1024.0), if used > budget { BAD } else { TEXT }));
            }
            ui.columns(stats.len(), |cols| {
                for (col, (title, value, color)) in cols.iter_mut().zip(&stats) {
                    stat(col, title, value, *color, "");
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
                            let fill = Rect::from_min_size(rect.min, Vec2::new((full * (*ms / top) as f32).max(6.0), rect.height()));
                            gradient(ui, fill.shrink2(Vec2::new(0.0, 0.0)), &[PURPLE, PINK]);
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
        if self.closing {
            // The update script waits for this process to end before it replaces the files.
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.poll();
        self.poll_picked();
        if self.running.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        egui::SidePanel::left("nav")
            .exact_width(240.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::default().fill(BG).inner_margin(Margin::symmetric(16, 18)).stroke(Stroke::new(1.0_f32, LINE)))
            .show(ctx, |ui| self.sidebar(ui));
        egui::CentralPanel::default().frame(egui::Frame::default().fill(PANEL)).show(ctx, |ui| {
            let full = ui.max_rect();
            // The backdrop: full on Jogar, faint elsewhere.
            backdrop(&ui.painter_at(full), full, if self.page == Page::Jogar { 1.0 } else { 0.35 });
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
            egui::Frame::default().inner_margin(Margin { left: 40, right: 36, top: 44, bottom: 24 }).show(ui, |ui| {
                let all_set = self.game_dir.is_some() && self.cache_bytes > 512 * 1024 * 1024;
                let (title, sub) = match self.page {
                    Page::Jogar if all_set => ("Tudo pronto", "O jogo está configurado. É só jogar."),
                    Page::Jogar => ("Preparar o jogo", "Configure o jogo com as opções recomendadas."),
                    Page::Opcoes => ("Opções", "Tudo do options.ini, sem abrir o arquivo."),
                    Page::Benchmark => ("Benchmark", "A mesma rota do VIrage toda vez: compare duas versões ou configurações."),
                    Page::Logs => ("Logs", "A última sessão: fps, travadas, VRAM e o Raio-X."),
                    Page::Saves => ("Saves", "Backup dos teus saves antes de testar algo novo, e de volta num clique."),
                };
                self.title(ui, title, sub);
                match self.page {
                    Page::Jogar => {
                        // The steps stay at the width of the text column.
                        let w = ui.available_width().min(820.0);
                        ui.allocate_ui_with_layout(Vec2::new(w, ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.set_width(w);
                            self.page_jogar(ui);
                        });
                    }
                    Page::Opcoes => self.page_opcoes(ui),
                    Page::Benchmark => {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                            ui.set_width(ui.available_width() - 10.0);
                            self.page_benchmark(ui);
                        });
                    }
                    Page::Logs => self.page_logs(ui),
                    Page::Saves => self.page_saves(ui),
                }
            });
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Lokes")
            .with_decorations(false)
            .with_icon(std::sync::Arc::new(eframe::icon_data::from_png_bytes(LOGO_PNG).unwrap_or_default()))
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([900.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native("Lokes", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
