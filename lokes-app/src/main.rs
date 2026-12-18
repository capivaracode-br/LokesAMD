//! Lokes: the launcher app of the AMD port of larp. It lives in the package's
//! folder (beside series-s.cmd) and does what the .cmd files and options.ini
//! do, in windows: play, change the options, run the VIrage benchmark and
//! compare runs, and read the last session's log.
//!
//! GPL-3.0-or-later, like larp. Credits in CREDITOS.txt.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod bench;
mod logs;
mod options;

use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

// Vice City: night purple, sunset pink, neon cyan.
const BG: Color32 = Color32::from_rgb(0x12, 0x0a, 0x1f);
const PANEL: Color32 = Color32::from_rgb(0x1b, 0x10, 0x30);
const CARD: Color32 = Color32::from_rgb(0x24, 0x15, 0x3f);
const PINK: Color32 = Color32::from_rgb(0xff, 0x4f, 0xa3);
const PURPLE: Color32 = Color32::from_rgb(0x8a, 0x4d, 0xff);
const CYAN: Color32 = Color32::from_rgb(0x3d, 0xe0, 0xff);
const TEXT: Color32 = Color32::from_rgb(0xf1, 0xe6, 0xff);
const DIM: Color32 = Color32::from_rgb(0xa8, 0x94, 0xc8);
const GOOD: Color32 = Color32::from_rgb(0x5d, 0xf2, 0xa0);
const BAD: Color32 = Color32::from_rgb(0xff, 0x6b, 0x6b);

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Jogar,
    Opcoes,
    Benchmark,
    Logs,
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

fn theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = BG;
    v.faint_bg_color = CARD;
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = CYAN;
    v.selection.bg_fill = PINK.gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0_f32, PINK);
    // Checkbox and radio wells, and the combo boxes: lighter than the cards they sit on.
    v.widgets.inactive.bg_fill = Color32::from_rgb(0x3a, 0x25, 0x60);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, PURPLE.gamma_multiply(0.6));
    v.widgets.inactive.weak_bg_fill = CARD;
    v.widgets.hovered.bg_fill = Color32::from_rgb(0x3b, 0x22, 0x63);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x3b, 0x22, 0x63);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, PURPLE);
    v.widgets.active.bg_fill = PINK;
    v.widgets.active.weak_bg_fill = PINK;
    ctx.set_visuals(v);
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    ctx.set_style(style);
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
        };
        // LOKES_PAGE=opcoes|benchmark|logs: open on that page (for a shortcut of its own).
        app.page = match std::env::var("LOKES_PAGE").unwrap_or_default().as_str() {
            "opcoes" => Page::Opcoes,
            "benchmark" => Page::Benchmark,
            "logs" => Page::Logs,
            _ => Page::Jogar,
        };
        app.reload_options();
        app.reload_runs();
        app.reload_log();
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
                if was_bench {
                    self.reload_runs();
                } else {
                    self.reload_log();
                }
            }
        }
    }

    // ---- pages ----

    /// The bar on the left: the name, the pages, what is running.
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("LOKES").size(30.0).strong().color(PINK));
        });
        egui::Frame::default().fill(PINK).inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| {
            ui.label(RichText::new("AMD EDITION").small().strong().color(BG));
        });
        ui.add_space(18.0);
        for (page, icon, name) in [
            (Page::Jogar, "▶", "Jogar"),
            (Page::Opcoes, "⚙", "Opções"),
            (Page::Benchmark, "⏱", "Benchmark"),
            (Page::Logs, "☰", "Logs"),
        ] {
            let selected = self.page == page;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), egui::Sense::click());
            let p = ui.painter();
            if selected {
                p.rect_filled(rect, 6.0, CARD);
                p.rect_filled(egui::Rect::from_min_size(rect.min, Vec2::new(4.0, rect.height())), 2.0, PINK);
            } else if resp.hovered() {
                p.rect_filled(rect, 6.0, CARD.gamma_multiply(0.6));
            }
            let color = if selected { PINK } else if resp.hovered() { TEXT } else { DIM };
            p.text(rect.left_center() + Vec2::new(16.0, 0.0), egui::Align2::LEFT_CENTER, icon, egui::FontId::proportional(16.0), color);
            p.text(rect.left_center() + Vec2::new(42.0, 0.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(16.0), if selected { TEXT } else { color });
            if page == Page::Opcoes && !self.edits.is_empty() {
                p.circle_filled(rect.right_center() - Vec2::new(14.0, 0.0), 5.0, PINK);
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.page = page;
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(6.0);
            ui.label(RichText::new("GPL-3 · créditos no CREDITOS.txt").small().color(DIM));
            ui.label(RichText::new("Nitidez · Ponte · Raio-X · VRS").small().color(CYAN));
            if let Some(r) = &self.running {
                let secs = r.since.elapsed().as_secs();
                ui.label(RichText::new(format!("• {} · {}:{:02}", r.what, secs / 60, secs % 60)).color(GOOD));
            } else if let Some(e) = &self.last_exit {
                ui.label(RichText::new(e).small().color(DIM));
            }
        });
    }

    /// The page's title and line under it, and the last message.
    fn title(&self, ui: &mut egui::Ui, title: &str, sub: &str) {
        ui.label(RichText::new(title).size(26.0).strong());
        ui.label(RichText::new(sub).color(DIM));
        if let Some((text, bad)) = &self.message {
            ui.add_space(2.0);
            ui.label(RichText::new(text).color(if *bad { BAD } else { CYAN }));
        }
        ui.add_space(10.0);
    }

    /// A setting's row: its name and help on the left, its control on the right.
    fn row(ui: &mut egui::Ui, name: RichText, help: &str, control: impl FnOnce(&mut egui::Ui)) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(name.size(15.0).strong());
                if !help.is_empty() {
                    ui.add(egui::Label::new(RichText::new(help).small().color(DIM)).wrap());
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control);
        });
        ui.add_space(4.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 0.0, PANEL);
        ui.add_space(4.0);
    }

    /// Buttons side by side, the chosen one lit: true when one was clicked, with `value` set to it.
    fn segmented(ui: &mut egui::Ui, choices: &[&str], value: &mut String) -> bool {
        let mut clicked = false;
        // Right to left: the last choice first.
        for c in choices.iter().rev() {
            let on = value.as_str() == *c;
            let b = egui::Button::new(RichText::new(*c).strong().color(if on { BG } else { TEXT })).fill(if on { PINK } else { PANEL });
            if ui.add(b).clicked() && !on {
                *value = (*c).to_owned();
                clicked = true;
            }
        }
        clicked
    }

    fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
        egui::Frame::default().fill(CARD).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    }

    fn page_jogar(&mut self, ui: &mut egui::Ui) {
        App::card(ui, |ui| {
            ui.label(RichText::new("Console").strong().color(CYAN));
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.series_s, true, "Xbox Series S (recomendado em 8 GB)");
                ui.radio_value(&mut self.series_s, false, "Xbox Series X");
            });
            ui.checkbox(&mut self.intro, "Mostrar o vídeo de abertura");
        });
        ui.add_space(10.0);
        let busy = self.running.is_some();
        let play = egui::Button::new(RichText::new("▶  JOGAR").size(26.0).strong().color(BG)).fill(PINK).min_size(Vec2::new(ui.available_width(), 64.0));
        if ui.add_enabled(!busy, play).clicked() {
            let mut args = Vec::new();
            if self.series_s {
                args.push("-SeriesS");
            }
            if self.intro {
                args.push("-Intro");
            }
            self.launch("Jogo", &args);
        }
        ui.add_space(10.0);
        App::card(ui, |ui| {
            ui.label(RichText::new("Agora no options.ini").strong().color(CYAN));
            egui::Grid::new("resumo").num_columns(4).spacing([24.0, 6.0]).show(ui, |ui| {
                let keys = ["upscaler_mode", "frame_generation", "nitidez", "vrs", "chuva", "raio_x", "async_compute", "stream_budget"];
                for (i, key) in keys.iter().enumerate() {
                    let label = options::spec(key).map_or(*key, |s| s.label);
                    ui.label(RichText::new(label).color(DIM));
                    ui.label(RichText::new(self.value(key)).strong());
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
            if !self.edits.is_empty() {
                ui.label(RichText::new("Há mudanças não salvas nas Opções: elas são salvas ao jogar.").color(PINK));
            }
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.button("Abrir a pasta do jogo").clicked() {
                open(&self.root);
            }
            if ui.button("Pasta dos saves").clicked() {
                open(&self.root.join("data").join("7952987A").join("saves"));
            }
            if ui.button("CREDITOS.txt").clicked() {
                open(&self.root.join("CREDITOS.txt"));
            }
        });
    }

    fn page_opcoes(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let save = egui::Button::new(RichText::new("Salvar").strong().color(BG)).fill(PINK);
            if ui.add_enabled(!self.edits.is_empty(), save).clicked() {
                self.save_options();
            }
            if ui.add_enabled(!self.edits.is_empty(), egui::Button::new("Desfazer")).clicked() {
                self.edits.clear();
            }
            if ui.button("Recarregar do arquivo").clicked() {
                self.reload_options();
            }
            ui.label(RichText::new(format!("{} mudança(s) não salva(s)", self.edits.len())).color(if self.edits.is_empty() { DIM } else { PINK }));
        });
        ui.add_space(8.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // The preset: which one the options match now, if any.
            let current = options::PRESETS.iter().position(|p| p.values.iter().all(|(k, v)| self.value(k) == *v));
            App::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Predefinição gráfica").size(17.0).strong());
                    let (text, color) = match current {
                        Some(i) if i == 1 => ("• Recomendado", GOOD),
                        Some(_) => ("• Predefinição", CYAN),
                        None => ("• Personalizado", DIM),
                    };
                    ui.label(RichText::new(text).small().color(color));
                });
                ui.label(RichText::new("Ajusta upscaler, VRS e perfil de uma vez. Dá para mudar cada um abaixo.").small().color(DIM));
                ui.add_space(6.0);
                ui.columns(options::PRESETS.len(), |cols| {
                    for (i, p) in options::PRESETS.iter().enumerate() {
                        let on = current == Some(i);
                        let b = egui::Button::new(RichText::new(p.name).size(16.0).strong().color(if on { BG } else { TEXT }))
                            .fill(if on { PINK } else { PANEL })
                            .stroke(Stroke::new(1.0_f32, if on { PINK } else { PURPLE.gamma_multiply(0.5) }))
                            .min_size(Vec2::new(cols[i].available_width(), 44.0));
                        if cols[i].add(b).on_hover_text(p.help).clicked() {
                            for (k, v) in p.values {
                                self.set(k, (*v).to_owned());
                            }
                        }
                    }
                });
            });
            ui.add_space(10.0);
            for group in options::GROUPS {
                ui.label(RichText::new(group.title.to_uppercase()).small().strong().color(CYAN));
                App::card(ui, |ui| {
                    for spec in group.specs {
                        let current = self.value(spec.key);
                        let changed = self.edits.iter().any(|(k, _)| k == spec.key);
                        let name = RichText::new(spec.label).color(if changed { PINK } else { TEXT });
                        let mut next = current.clone();
                        App::row(ui, name, spec.help, |ui| match &spec.kind {
                            options::Kind::Choice(choices) if choices.len() <= 4 && choices.contains(&current.as_str()) => {
                                App::segmented(ui, choices, &mut next);
                            }
                            options::Kind::Choice(choices) => {
                                egui::ComboBox::from_id_salt(spec.key).selected_text(&current).width(190.0).show_ui(ui, |ui| {
                                    for c in choices.iter() {
                                        ui.selectable_value(&mut next, (*c).to_owned(), *c);
                                    }
                                    if !choices.contains(&current.as_str()) {
                                        ui.selectable_value(&mut next, current.clone(), current.as_str());
                                    }
                                });
                            }
                            options::Kind::Text => {
                                ui.add(egui::TextEdit::singleline(&mut next).desired_width(190.0));
                            }
                        });
                        if next != current {
                            self.set(spec.key, next.trim().to_ascii_lowercase());
                        }
                    }
                });
                ui.add_space(10.0);
            }
            ui.label(RichText::new("Rosa = mudado e ainda não salvo. Ao jogar, as mudanças são salvas sozinhas.").small().color(DIM));
        });
    }

    fn page_benchmark(&mut self, ui: &mut egui::Ui) {
        App::card(ui, |ui| {
            ui.label(RichText::new("VIrage: a mesma rota toda vez (6 trechos, ~10 min)").strong().color(CYAN));
            ui.label(RichText::new("Feche o Chrome e o Gerenciador de Tarefas antes, e não mexa no mouse durante o teste.").color(DIM));
            ui.horizontal(|ui| {
                let run = egui::Button::new(RichText::new("▶  Rodar benchmark").strong().color(BG)).fill(PINK);
                let ok = self.root.join("virage").join("record.py").exists();
                if ui.add_enabled(self.running.is_none() && ok, run).clicked() {
                    let mut args = vec!["-Bench", "virage-reference"];
                    if self.series_s {
                        args.push("-SeriesS");
                    }
                    self.launch("Benchmark", &args);
                }
                if !ok {
                    ui.label(RichText::new("O VIrage não está em virage\\").color(BAD));
                }
                if ui.button("Atualizar lista").clicked() {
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
        ui.add_space(8.0);
        if self.runs.is_empty() {
            ui.label("Nenhum teste ainda em bench\\.");
            return;
        }
        let label = |r: &bench::Run| {
            format!("{} · {} · exe {}", bench::when(&r.name), r.fps.map_or("—".to_owned(), |f| format!("{f:.1} fps")), &r.exe_sha.get(..8).unwrap_or(""))
        };
        let names: Vec<String> = self.runs.iter().map(label).collect();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Antes:").color(DIM));
            egui::ComboBox::from_id_salt("base").selected_text(names.get(self.base).cloned().unwrap_or_default()).width(290.0).show_ui(ui, |ui| {
                for (i, n) in names.iter().enumerate() {
                    ui.selectable_value(&mut self.base, i, n);
                }
            });
            ui.label(RichText::new("Depois:").color(DIM));
            egui::ComboBox::from_id_salt("compare").selected_text(names.get(self.compare).cloned().unwrap_or_default()).width(290.0).show_ui(ui, |ui| {
                for (i, n) in names.iter().enumerate() {
                    ui.selectable_value(&mut self.compare, i, n);
                }
            });
        });
        let (Some(a), Some(b)) = (self.runs.get(self.base), self.runs.get(self.compare)) else { return };
        for (tag, r) in [("Antes", a), ("Depois", b)] {
            let status = match (&r.failure, r.status.as_str()) {
                (Some(f), _) => format!("{tag}: {} ({f})", r.status),
                (None, s) => format!("{tag}: {s}"),
            };
            ui.label(RichText::new(status).small().color(DIM));
        }
        ui.add_space(6.0);
        App::card(ui, |ui| {
            egui::Grid::new("cmp").num_columns(6).striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
                for h in ["Trecho", "Antes fps", "Depois fps", "Diferença", "1% pior antes", "1% pior depois"] {
                    ui.label(RichText::new(h).strong().color(CYAN));
                }
                ui.end_row();
                for (i, pb) in b.passes.iter().enumerate() {
                    let pa = a.passes.get(i);
                    let fa = pa.and_then(|p| p.fps);
                    let mark = if pb.status == "complete" || pa.is_some_and(|p| p.status == "complete") && pb.status.is_empty() { "" } else { " *" };
                    ui.label(format!("{}{mark}", bench::part_name(&pb.part)));
                    ui.label(fa.map_or("—".to_owned(), |f| format!("{f:.1}")));
                    ui.label(RichText::new(pb.fps.map_or("—".to_owned(), |f| format!("{f:.1}"))).strong());
                    match (fa, pb.fps) {
                        (Some(x), Some(y)) if x > 0.0 => {
                            let d = (y / x - 1.0) * 100.0;
                            let color = if d > 1.0 { GOOD } else if d < -1.0 { BAD } else { DIM };
                            ui.label(RichText::new(format!("{d:+.0}%")).strong().color(color));
                        }
                        _ => {
                            ui.label("—");
                        }
                    }
                    let ms = |v: Option<f64>| v.map_or("—".to_owned(), |m| format!("{:.1} fps", 1000.0 / m));
                    ui.label(ms(pa.and_then(|p| p.p99_ms)));
                    ui.label(ms(pb.p99_ms));
                    ui.end_row();
                }
            });
        });
        ui.label(RichText::new("* trecho que não terminou limpo (programas pesando em segundo plano, ou falhou): compare com cuidado.").small().color(DIM));
    }

    fn page_logs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for name in ["play.log", "play-anterior.log"] {
                if ui.selectable_label(self.log_name == name, name).clicked() {
                    self.log_name = name;
                    self.reload_log();
                }
            }
            if ui.button("Recarregar").clicked() {
                self.reload_log();
            }
            if ui.button("Pasta logs").clicked() {
                open(&self.root.join("logs"));
            }
        });
        let Some(log) = &self.log else {
            ui.label(format!("Não há logs\\{} ainda: jogue uma vez.", self.log_name));
            return;
        };
        if let Some(first) = &log.first {
            ui.label(RichText::new(format!("Sessão de {} UTC", first.replace('T', " "))).color(DIM));
        }
        let mut stats: Vec<(&str, String, Color32)> = Vec::new();
        if let Some((avg, min, _)) = log.fps_stats() {
            stats.push(("fps médio no mundo", format!("{avg:.1}"), PINK));
            stats.push(("pior trecho (5 s)", format!("{min:.1}"), CYAN));
            stats.push(("tempo a 30+ fps", format!("{:.0}%", log.share_at_least(29.5) * 100.0), GOOD));
        }
        stats.push(("travadas (>60 ms)", log.hitches.len().to_string(), if log.hitches.len() > 10 { BAD } else { TEXT }));
        if let Some((used, budget)) = log.memory {
            stats.push(("VRAM usada / limite", format!("{:.1}/{:.1} GB", used as f64 / 1024.0, budget as f64 / 1024.0), if used > budget { BAD } else { TEXT }));
        }
        stats.push(("guarda de VRAM", if log.pressure > 0 { "ligada".to_owned() } else { "—".to_owned() }, TEXT));
        ui.columns(stats.len(), |cols| {
            for (col, (title, value, color)) in cols.iter_mut().zip(&stats) {
                egui::Frame::default().fill(CARD).inner_margin(egui::Margin::same(10)).show(col, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(*title).small().color(DIM));
                    ui.label(RichText::new(value).size(20.0).strong().color(*color));
                });
            }
        });
        ui.add_space(6.0);
        App::card(ui, |ui| {
            ui.label(RichText::new("fps na sessão (rosa = no mundo; linha = 30 fps)").color(CYAN));
            fps_chart(ui, &log.samples);
        });
        ui.add_space(6.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            if let Some(line) = &log.raio_x_cpu {
                App::card(ui, |ui| {
                    ui.label(RichText::new("Raio-X CPU: onde o envio de comandos gasta o processador (ms por quadro)").color(CYAN));
                    let stages = logs::raio_x_stages(line);
                    let top = stages.iter().map(|s| s.1).fold(0.0_f64, f64::max).max(0.001);
                    for (name, ms) in stages.iter().take(10) {
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(Vec2::new(250.0, 18.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.set_width(250.0);
                                ui.label(RichText::new(name).small());
                            });
                            let w = (ui.available_width() - 60.0).max(10.0) * (*ms / top) as f32;
                            let (rect, _) = ui.allocate_exact_size(Vec2::new(w.max(2.0), 12.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 3.0, PURPLE);
                            ui.label(RichText::new(format!("{ms:.2}")).small().strong());
                        });
                    }
                });
            } else {
                ui.label(RichText::new("Ligue o Raio-X nas Opções para ver onde o processador gasta tempo.").color(DIM));
            }
            if !log.errors.is_empty() {
                ui.add_space(6.0);
                App::card(ui, |ui| {
                    ui.label(RichText::new("Erros no log").color(BAD));
                    for e in &log.errors {
                        ui.label(RichText::new(e).small().monospace());
                    }
                });
            }
        });
    }
}

/// The frame lines' fps over the session, with the 30 fps line.
fn fps_chart(ui: &mut egui::Ui, samples: &[logs::Sample]) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 170.0), egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, BG);
    if samples.len() < 2 {
        p.text(rect.center(), egui::Align2::CENTER_CENTER, "sem dados", egui::FontId::proportional(14.0), DIM);
        return;
    }
    let t_max = samples.last().map_or(1.0, |s| s.t).max(1.0);
    let top = 60.0_f64;
    let at = |t: f64, fps: f64| {
        egui::pos2(
            rect.left() + (t / t_max) as f32 * rect.width(),
            rect.bottom() - (fps.min(top) / top) as f32 * rect.height(),
        )
    };
    let y30 = at(0.0, 30.0).y;
    p.line_segment([egui::pos2(rect.left(), y30), egui::pos2(rect.right(), y30)], Stroke::new(1.0_f32, CYAN.gamma_multiply(0.6)));
    p.text(egui::pos2(rect.left() + 4.0, y30 - 2.0), egui::Align2::LEFT_BOTTOM, "30", egui::FontId::proportional(11.0), CYAN);
    for w in samples.windows(2) {
        let color = if w[1].draws > 500 { PINK } else { DIM.gamma_multiply(0.5) };
        p.line_segment([at(w[0].t, w[0].fps), at(w[1].t, w[1].fps)], Stroke::new(2.0_f32, color));
    }
    let mins = t_max / 60.0;
    p.text(rect.right_bottom() - Vec2::new(4.0, 4.0), egui::Align2::RIGHT_BOTTOM, format!("{mins:.0} min"), egui::FontId::proportional(11.0), DIM);
}

/// A folder or file in Explorer.
fn open(path: &Path) {
    let _ = Command::new("explorer").arg(path).spawn();
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        if self.running.is_some() {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        egui::SidePanel::left("nav")
            .exact_width(210.0)
            .resizable(false)
            .frame(egui::Frame::default().fill(BG).inner_margin(egui::Margin::same(14)))
            .show(ctx, |ui| self.sidebar(ui));
        egui::CentralPanel::default().frame(egui::Frame::default().fill(PANEL).inner_margin(egui::Margin::symmetric(26, 20))).show(ctx, |ui| {
            match self.page {
                Page::Jogar => {
                    self.title(ui, "Jogar", "Abre o jogo com as opções do Lokes, numa janela do PowerShell com o log.");
                    self.page_jogar(ui);
                }
                Page::Opcoes => {
                    self.title(ui, "Opções", "Tudo do options.ini, sem abrir o arquivo.");
                    self.page_opcoes(ui);
                }
                Page::Benchmark => {
                    self.title(ui, "Benchmark", "A mesma rota do VIrage toda vez: compare duas versões ou duas configurações.");
                    self.page_benchmark(ui);
                }
                Page::Logs => {
                    self.title(ui, "Logs", "A última sessão: fps, travadas, VRAM e o Raio-X.");
                    self.page_logs(ui);
                }
            }
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Lokes").with_inner_size([1000.0, 720.0]).with_min_inner_size([760.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native("Lokes", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
