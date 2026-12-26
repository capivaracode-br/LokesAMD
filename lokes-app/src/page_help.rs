//! Ajuda: this PC, the keys for the pad's buttons, where the folders are, and what to send who helps.

use crate::ui::*;
use crate::{App, SHADERS_READY, cachedir, checkup, games, human_bytes, open, pack, system};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use std::path::{Path, PathBuf};
use std::time::Duration;

impl App {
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

    pub(crate) fn page_help(&mut self, ui: &mut Ui) {
        let answer = self.checked.lock().unwrap().clone();
        if answer.is_some() {
            self.checking = false;
        } else {
            self.check();
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 14.0);
            App::title(ui, "Ajuda", "O teu PC, as teclas, as pastas e o que mandar para quem for te ajudar.");
            ui.spacing_mut().item_spacing.y = 0.0;
            match &answer {
                None => {
                    divider(ui);
                    App::row(ui, 24.0, 0.0, "Checando o PC…", false, "", |_| {});
                }
                Some(all) => {
                    // All well is one line; what is not is always in sight.
                    let well = all.iter().filter(|i| i.how == checkup::How::Good).count();
                    if well > 0 {
                        divider(ui);
                        let (name, about) = if well == all.len() {
                            ("Tudo certo com o PC".to_owned(), "Arquivos do jogo, espaço no disco e memória do Windows.".to_owned())
                        } else {
                            (format!("{well} coisas certas"), String::new())
                        };
                        let rect = App::row(ui, 24.0, 250.0, &name, false, &about, |ui| {
                            if button(ui, Some(Icon::Reload), "Checar de novo") {
                                *self.checked.lock().unwrap() = None;
                            }
                            if link(ui, if self.all_checks { "Esconder" } else { "Ver tudo" }) {
                                self.all_checks = !self.all_checks;
                            }
                        });
                        ui.painter().circle_filled(Pos2::new(rect.left() + 6.0, rect.center().y), 4.5, GOOD);
                    }
                    for i in all.iter().filter(|i| i.how != checkup::How::Good || self.all_checks) {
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
            section(ui, "O jogo pediu um botão?", "Ele mostra os do controle de Xbox. No teclado são estas teclas. Para trocar: F10 no jogo, Controles.");
            self.buttons(ui);
            section(ui, "Pastas", "");
            ui.spacing_mut().item_spacing.y = 0.0;
            divider(ui);
            let dir = self.game_dir.clone().unwrap_or("Nenhuma escolhida ainda.".to_owned());
            App::row(ui, 0.0, 130.0, "Jogo", false, &dir, |ui| {
                if button(ui, None, if self.picking { "Escolhendo…" } else { "Trocar" }) {
                    self.pick_folder();
                }
            });
            divider(ui);
            self.cache_row(ui);
            section(ui, "Pedir ajuda", "");
            ui.spacing_mut().item_spacing.y = 0.0;
            divider(ui);
            let making = self.packed && self.packing.lock().unwrap().is_none();
            App::row(ui, 0.0, 200.0, "Pacote para mandar no Discord", false, "Um zip com os logs, as opções e a checagem do PC. O nome do teu usuário do Windows não vai junto.", |ui| {
                if button(ui, Some(Icon::Box), if making { "Montando…" } else { "Montar o zip" }) && !making {
                    self.pack(&answer.clone().unwrap_or_default());
                }
            });
            divider(ui);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if button(ui, None, "Página do Lokes") {
                    open(Path::new(system::RELEASES));
                }
                if link(ui, "Créditos") {
                    open(&self.root.join("CREDITOS.txt"));
                }
                if link(ui, "LEIA-ME") {
                    open(&self.root.join("LEIA-ME.txt"));
                }
            });
            ui.add_space(20.0);
        });
    }

    /// What to press for each button, and where it is on the pad: the one under the pointer lights there.
    fn buttons(&mut self, ui: &mut Ui) {
        let wide = ui.available_width();
        let middle = if wide > 960.0 { 330.0 } else { 0.0 };
        let column = (wide - middle - 24.0 - if middle > 0.0 { 24.0 } else { 0.0 }) / 2.0;
        const TALL: f32 = 48.0;
        let half = self.keys.len().div_ceil(2);
        let (all, _) = ui.allocate_exact_size(Vec2::new(wide, half as f32 * TALL), Sense::hover());
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let mut lit = None;
        for (i, k) in self.keys.iter().enumerate() {
            let (col, row) = (i / half, i % half);
            let x = all.left() + col as f32 * (wide - column);
            let r = Rect::from_min_size(Pos2::new(x, all.top() + row as f32 * TALL), Vec2::new(column, TALL));
            let on = pointer.is_some_and(|p| r.contains(p)) && ui.is_rect_visible(r);
            if on {
                lit = Some(k.button);
            }
            let p = ui.painter();
            p.rect_filled(r, 10.0, if on { RAISED } else { Color32::TRANSPARENT });
            let g = p.layout_no_wrap(k.button.to_owned(), semi(14.0), if on { PAGE } else { TEXT });
            let cap = Rect::from_min_size(Pos2::new(r.left() + 6.0, r.center().y - 15.0), Vec2::new((g.size().x + 18.0).max(34.0), 30.0));
            p.rect_filled(cap, 9.0, if on { PINK } else { RAISED_HI });
            p.galley(cap.center() - g.size() / 2.0, g, TEXT);
            let room = r.right() - r.left() - 92.0;
            let say = |s: &str, f: FontId, c: Color32| {
                let mut job = egui::text::LayoutJob::simple_singleline(s.to_owned(), f, c);
                job.wrap = egui::text::TextWrapping::truncate_at_width(room);
                p.layout_job(job)
            };
            p.galley(Pos2::new(r.left() + 84.0, r.top() + 5.0), say(&capital(&k.press), semi(14.5), TEXT), TEXT);
            p.galley(Pos2::new(r.left() + 84.0, r.top() + 25.0), say(k.does, FontId::proportional(12.5), DIM), DIM);
        }
        if middle > 0.0 {
            pad(ui.painter(), Rect::from_center_size(all.center(), Vec2::new(middle, 220.0)), lit);
        }
    }

    /// Where the shaders are, and their move to another drive.
    fn cache_row(&mut self, ui: &mut Ui) {
        let state = self.moving.as_ref().map(|m| m.lock().unwrap().clone());
        let here = cachedir::folder(&self.root).display().to_string();
        let sub = match &state {
            Some(cachedir::Move::Copying { done, of }) if *of > 0 => format!("Copiando: {} de {}. Não feche o Lokes.", human_bytes(*done), human_bytes(*of)),
            Some(_) => "Movendo…".to_owned(),
            None => format!("{here}, {}", human_bytes(self.cache_bytes)),
        };
        let (mut change, mut back) = (false, false);
        let away = cachedir::chosen(&self.root).is_some();
        let rect = App::row(ui, 0.0, 290.0, "Shaders", false, &sub, |ui| {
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
    pub(crate) fn poll_cache(&mut self) {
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

    /// Makes the file to send, on a thread.
    fn pack(&mut self, checked: &[checkup::Item]) {
        self.packed = true;
        *self.packing.lock().unwrap() = None;
        let card = self.found.lock().unwrap().pc.as_ref().map(|pc| pc.gpu.clone()).unwrap_or_default();
        let said = pack::notes(&self.sessions, self.logs[0].as_ref(), &card, checked);
        let (root, answer, ctx) = (self.root.clone(), self.packing.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let made = pack::make(&root, &said).map_err(|e| e.to_string());
            *answer.lock().unwrap() = Some(made);
            ctx.request_repaint();
        });
    }

    /// The file is made: its folder opens with it picked.
    pub(crate) fn poll_pack(&mut self) {
        if !self.packed {
            return;
        }
        let Some(made) = self.packing.lock().unwrap().take() else { return };
        self.packed = false;
        self.message = Some(match made {
            Ok(zip) => {
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", zip.display())).spawn();
                }
                (format!("Pronto: {}. É só arrastar para o Discord.", zip.file_name().unwrap_or_default().to_string_lossy()), false)
            }
            Err(e) => (format!("Não montei o zip: {e}"), true),
        });
    }
}

/// A pad seen from the front, with the button named `lit` in the accent.
fn pad(p: &egui::Painter, rect: Rect, lit: Option<&str>) {
    let k = rect.width() / 372.0;
    let at = |x: f32, y: f32| rect.center() + Vec2::new(x, y + 6.0) * k;
    let line = Stroke::new(1.8 * k, DIM);
    // The outline: half of it, its mirror, and a smooth line through both.
    const HALF: [(f32, f32); 11] =
        [(0.0, -58.0), (52.0, -62.0), (104.0, -60.0), (140.0, -36.0), (160.0, 18.0), (172.0, 74.0), (152.0, 100.0), (124.0, 88.0), (96.0, 52.0), (56.0, 42.0), (0.0, 42.0)];
    let round: Vec<(f32, f32)> = HALF.iter().copied().chain(HALF.iter().rev().skip(1).take(9).map(|&(x, y)| (-x, y))).collect();
    let n = round.len();
    let mut shape = Vec::new();
    for i in 0..n {
        let q = |j: usize| round[(i + n + j - 1) % n];
        let (a, b, c, d) = (q(0), q(1), q(2), q(3));
        for s in 0..8 {
            let t = s as f32 / 8.0;
            let f = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
            shape.push(at(f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1)));
        }
    }
    p.add(egui::Shape::closed_line(shape, line));
    let on = |names: &[&str]| lit.is_some_and(|l| names.contains(&l));
    let fill = |names: &[&str]| if on(names) { PINK } else { RAISED };
    let edge = |names: &[&str]| if on(names) { Stroke::new(1.8 * k, PINK) } else { line };
    for (side, trigger, bumper) in [(-1.0, "LT", "LB"), (1.0, "RT", "RB")] {
        let bar = |x0: f32, x1: f32, y: f32, tall: f32| Rect::from_two_pos(at(side * x0, y), at(side * x1, y + tall));
        for (r, name) in [(bar(66.0, 122.0, -104.0, 17.0), trigger), (bar(58.0, 130.0, -82.0, 13.0), bumper)] {
            p.rect(r, 6.0 * k, fill(&[name]), edge(&[name]), egui::StrokeKind::Inside);
        }
    }
    for (x, y, names) in [(-92.0, -18.0, ["LS", "L"]), (44.0, 16.0, ["RS", "R"])] {
        let names = [names[0], names[1], "LS + RS"];
        p.circle(at(x, y), 22.0 * k, WELL, edge(&names));
        p.circle(at(x, y), 14.0 * k, fill(&names), Stroke::NONE);
    }
    let cross = [(-6.0, -18.0), (6.0, -18.0), (6.0, -6.0), (18.0, -6.0), (18.0, 6.0), (6.0, 6.0), (6.0, 18.0), (-6.0, 18.0), (-6.0, 6.0), (-18.0, 6.0), (-18.0, -6.0), (-6.0, -6.0)];
    p.add(egui::Shape::closed_line(cross.iter().map(|(x, y)| at(-44.0 + x, 16.0 + y)).collect(), line));
    if on(&["Cima"]) {
        p.rect_filled(Rect::from_two_pos(at(-49.0, -1.0), at(-39.0, 11.0)), 2.0, PINK);
    }
    for (x, y, name) in [(92.0, -40.0, "Y"), (70.0, -18.0, "X"), (114.0, -18.0, "B"), (92.0, 4.0, "A")] {
        p.circle(at(x, y), 11.5 * k, fill(&[name]), edge(&[name]));
        p.text(at(x, y), Align2::CENTER_CENTER, name, bold(13.0 * k), if on(&[name]) { Color32::WHITE } else { TEXT });
    }
    for (x, name) in [(-20.0, "View"), (20.0, "Menu")] {
        p.circle(at(x, -28.0), 7.0 * k, fill(&[name]), edge(&[name]));
    }
}
