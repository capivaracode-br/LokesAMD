//! The window round the pages: the bay behind it and the hour it is there, the bar at the top, the one at the foot with
//! the play button, and the messages.

use crate::cena::Look;
use crate::live::{self, Doing};
use crate::ui::*;
use crate::{App, LOGO_NAME, MARGIN, Page, SHADERS_READY, clock_of, open, prefs, system, thousands};
use eframe::egui::{self, Align2, Color32, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, Vec2};
use std::path::Path;
use std::time::{Duration, Instant};

/// The hour over the bay: the PC's own, the one chosen, or the shaders' progress. It goes from one to another with the
/// hours between them passing by.
pub struct Sky {
    from: f32,
    /// (It may be past 24: the next day.)
    to: f32,
    since: Instant,
    lasts: f32,
    /// Days since 2000 began, as they were when the app opened: the clouds do not change at midnight.
    day: f32,
}

impl Sky {
    /// The app opens on the last hours going by.
    pub fn new(prefs: &prefs::Prefs) -> Sky {
        let (now, day) = system::hour_and_day();
        let to = prefs.hour.unwrap_or(now);
        Sky { from: to - 5.5, to, since: Instant::now(), lasts: if prefs.moving { 3.0 } else { 0.0 }, day: day as f32 }
    }

    pub fn passing(&self) -> bool {
        self.since.elapsed().as_secs_f32() < self.lasts
    }

    /// (It may be under 0 or past 24.)
    pub fn hour(&self) -> f32 {
        if !self.passing() {
            return self.to;
        }
        let x = self.since.elapsed().as_secs_f32() / self.lasts;
        self.from + (self.to - self.from) * (1.0 - (1.0 - x).powi(3))
    }

    /// At `hour` from now on, with no hours between.
    pub fn set(&mut self, hour: f32) {
        (self.from, self.to, self.lasts) = (hour, hour, 0.0);
    }

    /// Towards `hour`: at once where it is near or nothing is to move, else forward through the hours between.
    pub fn go(&mut self, hour: f32, moving: bool) {
        let ahead = (hour - self.to).rem_euclid(24.0);
        if !(0.4..=23.6).contains(&ahead) {
            // The clock's own pace, or an hour wanted already.
            if self.passing() {
                self.to += if ahead > 12.0 { ahead - 24.0 } else { ahead };
            } else {
                self.set(hour);
            }
        } else if moving {
            let here = self.hour();
            let way = (hour - here).rem_euclid(24.0);
            (self.from, self.to, self.since, self.lasts) = (here, here + way, Instant::now(), 1.0 + 0.12 * way);
        } else {
            self.set(hour);
        }
    }
}

impl App {
    /// One frame of the window.
    pub(crate) fn show(&mut self, ctx: &egui::Context) {
        if self.closing {
            // The update script waits for this process to end before it replaces the files.
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.poll();
        self.poll_picked();
        self.poll_cache();
        self.poll_pack();
        self.shortcuts(ctx);
        self.on_the_taskbar(ctx);
        if self.running.is_some() {
            // Once a second, for the clock: the game has the card to itself.
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        if (self.opened.0, self.opened.1) != (self.page, self.tab) {
            self.opened = (self.page, self.tab, Instant::now());
        }
        let gone = self.backdrop(ctx);
        let bar = egui::Frame::NONE;
        egui::TopBottomPanel::top("header").exact_height(62.0).show_separator_line(false).frame(bar).show(ctx, |ui| self.header(ui));
        egui::TopBottomPanel::bottom("footer").exact_height(92.0).show_separator_line(false).frame(bar).show(ctx, |ui| self.footer(ui, gone));
        // (Each page leaves TOP free itself, inside what scrolls: so it goes under the bar and is not cut before it.)
        let room = Margin { left: MARGIN as i8, right: 32, top: 0, bottom: 0 };
        egui::CentralPanel::default().frame(egui::Frame::NONE.inner_margin(room)).show(ctx, |ui| {
            // Pages stay readable on a wide window.
            let w = ui.available_width().min(1240.0);
            ui.allocate_ui_with_layout(Vec2::new(w, ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(w);
                const FADE: f32 = 0.18;
                let shown = (self.opened.2.elapsed().as_secs_f32() / FADE).min(1.0);
                if shown < 1.0 {
                    ctx.request_repaint();
                    ui.set_opacity(0.2 + 0.8 * shown);
                }
                // Ids of its own for each page and tab, so that no state goes from one to another.
                ui.push_id(("page", self.page as u8, self.tab), |ui| match self.page {
                    Page::Jogar => self.page_play(ui),
                    Page::Opcoes => self.page_options(ui),
                    Page::Partidas => self.page_sessions(ui),
                    Page::Saves => self.page_saves(ui),
                    Page::Benchmark => self.page_bench(ui),
                    Page::Ajuda => self.page_help(ui),
                });
            });
        });
        self.toast(ctx);
        self.news(ctx);
        // The window's own edge.
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("edge"))).rect_stroke(ctx.screen_rect(), 0.0, Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
    }

    /// Ctrl+1 to Ctrl+6: the pages. F5: what is on the disk, read again.
    fn shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6];
        for (key, (page, _)) in keys.into_iter().zip(PAGES) {
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, key)) {
                (self.page, self.news) = (page, false);
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F5)) {
            self.reload_setup();
            self.reload_runs();
            self.reload_logs(false);
        }
    }

    /// The window's name says how far the shaders are, for who minimized it; and the taskbar blinks when they are done.
    fn on_the_taskbar(&mut self, ctx: &egui::Context) {
        let part = match self.doing() {
            Some(Doing::Shaders { made, of, .. }) => Some(made * 100 / of.max(1)),
            _ => None,
        };
        if part == self.told {
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(part.map_or(LOGO_NAME.to_owned(), |p| format!("{p}% dos shaders, {LOGO_NAME}"))));
        if part.is_none() && matches!(self.doing(), Some(Doing::Playing(_))) {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
        }
        self.told = part;
    }

    /// Paints the bay, and says how much of it is behind the page (0 on Jogar, 1 on the others).
    fn backdrop(&mut self, ctx: &egui::Context) -> f32 {
        let screen = ctx.screen_rect();
        let doing = self.doing();
        let at_ease = self.running.is_none();
        let front = ctx.input(|i| i.focused && !i.viewport().minimized.unwrap_or(false));
        // The hour it is there.
        match doing {
            // The shaders take the night: the sun comes up as the last ones are made.
            Some(Doing::Shaders { made, of, .. }) => self.sky.go(2.0 + 4.35 * made as f32 / of.max(1) as f32, false),
            Some(Doing::Opening) => {}
            _ => {
                let hour = self.prefs.hour.unwrap_or_else(|| system::hour_and_day().0);
                self.sky.go(hour, self.prefs.moving && at_ease && front);
            }
        }
        if !self.bay.ready() {
            self.sky.since = Instant::now();
        }
        // Only Jogar moves, at 30 frames a second, and only while the window is in front and nothing runs.
        let step = std::mem::replace(&mut self.ticked, Instant::now()).elapsed().min(Duration::from_millis(100)).as_secs_f32();
        let lively = self.page == Page::Jogar && at_ease && front && self.prefs.moving && !self.news;
        let passing = self.sky.passing() && at_ease;
        let now = clock(ctx) + if lively { step * if passing { 3.0 } else { 1.0 } } else { 0.0 };
        set_clock(ctx, now);
        if passing {
            ctx.request_repaint();
        } else if lively {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        let gone = ctx.animate_value_with_time(egui::Id::new("gone"), if self.page == Page::Jogar { 0.0 } else { 1.0 }, 0.42);
        let gone = gone * gone * (3.0 - 2.0 * gone);
        let lean = ctx.pointer_latest_pos().filter(|_| screen.is_positive() && lively).map_or(Vec2::ZERO, |p| (p - screen.center()) / screen.size() * 2.0);
        let lean = Vec2::new(ctx.animate_value_with_time(egui::Id::new("lean-x"), lean.x, 0.35), ctx.animate_value_with_time(egui::Id::new("lean-y"), lean.y, 0.35));
        // (To the minute while it stands: a still window draws it again only then.)
        let hour = self.sky.hour();
        let hour = if passing { hour } else { (hour * 60.0).round() / 60.0 };
        let look = Look { hour: hour.rem_euclid(24.0), day: self.sky.day, t: now, lean, up: gone };
        // It comes out of the dark once its pictures are read.
        let lit = ctx.animate_bool_with_time(egui::Id::new("lit"), self.bay.ready(), 0.6);
        set_veil(ctx, gone.max(1.0 - lit));
        let calm = if matches!(doing, Some(Doing::Playing(_))) { 0.45 } else { 0.0 };
        self.bay.paint(&ctx.layer_painter(egui::LayerId::background()), screen, look, gone.max(1.0 - lit).max(calm), 0.46);
        gone
    }

    /// The bar at the top, which also moves the window: the logo, the pages, what is new, the window's buttons.
    fn header(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let full = ui.max_rect();
        glass(ui.painter(), full, 0, 0.58);
        ui.painter().rect_filled(Rect::from_min_max(Pos2::new(full.left(), full.bottom() - 1.0), full.max), 0.0, LINE);
        let drag = ui.interact(full, egui::Id::new("drag-top"), Sense::click_and_drag());
        if drag.double_clicked() {
            let maxed = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maxed));
        } else if drag.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        let narrow = full.width() < 1040.0;
        let middle = full.center().y;
        let mark = Rect::from_center_size(Pos2::new(full.left() + MARGIN + 19.0, middle), Vec2::splat(38.0));
        if let Some(logo) = &self.logo {
            egui::Image::new((logo.id(), mark.size())).corner_radius(CornerRadius::same(10)).paint_at(ui, mark);
        }
        let mut x = mark.right() + 14.0;
        if !narrow {
            x = ui.painter().text(Pos2::new(mark.right() + 11.0, middle), Align2::LEFT_CENTER, "LOKES", display(22.0), Color32::WHITE).right() + 24.0;
        }
        // The pages; the line under the open one slides from one to the other.
        let pad = if narrow { 11.0 } else { 14.0 };
        let mut under = None;
        for (page, label) in PAGES {
            let g = ui.painter().layout_no_wrap(label.to_owned(), semi(15.0), TEXT);
            let cell = Rect::from_min_max(Pos2::new(x, full.top()), Pos2::new(x + g.size().x + 2.0 * pad, full.bottom()));
            x = cell.right();
            let resp = ui.interact(cell, egui::Id::new(("nav", label)), Sense::click());
            let on = page == self.page;
            if on {
                under = Some(cell.shrink2(Vec2::new(pad, 0.0)));
            }
            let t = ctx.animate_bool_responsive(resp.id, on || resp.hovered() || resp.has_focus());
            ring(ui.painter(), cell.shrink2(Vec2::new(4.0, 15.0)), 8.0, &resp);
            let at = Pos2::new(cell.left() + pad, middle - g.size().y / 2.0);
            ui.painter().galley_with_override_text_color(at, g, if on { Color32::WHITE } else { lerp(DIM, TEXT, t) });
            // A dot: options changed and not saved yet.
            if page == Page::Opcoes && !self.edits.is_empty() {
                ui.painter().circle_filled(Pos2::new(cell.right() - 7.0, middle - 7.0), 3.5, PINK);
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
        let side = Rect::from_min_max(Pos2::new(x, full.top()), Pos2::new(full.right() - 150.0, full.bottom()));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(side).layout(egui::Layout::right_to_left(egui::Align::Center)));
        let (update, zip) = {
            let found = self.found.lock().unwrap();
            (found.update.clone(), found.update_zip.clone())
        };
        if let Some(tag) = &update {
            let label = if self.confirm_update { "Confirmar".to_owned() } else { format!("{} {tag}", if zip.is_some() { "Atualizar" } else { "Baixar" }) };
            if main_button(&mut ui, None, &label, Vec2::new(138.0, 34.0), true) {
                match &zip {
                    Some(zip) if self.confirm_update => self.update_now(tag, zip),
                    Some(_) => {
                        self.confirm_update = true;
                        self.message = Some((
                            format!("Atualizar para {tag}: o Lokes fecha, baixa e instala sozinho, e abre de novo. Saves, shaders, logs e opções ficam. Clique em Confirmar."),
                            false,
                        ));
                    }
                    None => open(Path::new(system::RELEASES)),
                }
            }
        } else if ui.available_width() > 90.0 {
            if link(&mut ui, "Novidades") {
                self.news = true;
            }
            if self.prefs.seen != env!("CARGO_PKG_VERSION") {
                let at = ui.cursor().right_center();
                ui.painter().circle_filled(at - Vec2::new(4.0, 0.0), 3.5, PINK);
            }
        }
    }

    /// The foot, the same on every page: the play button, and what is going on.
    fn footer(&mut self, ui: &mut egui::Ui, gone: f32) {
        let full = ui.max_rect();
        if gone > 0.0 {
            // (Jogar's stands on the bay itself.)
            let shade = |a: f32| Color32::from_rgba_unmultiplied(9, 6, 16, (a * gone * 255.0) as u8);
            ui.painter().rect_filled(full, 0.0, shade(0.72));
            ui.painter().rect_filled(Rect::from_min_size(full.min, Vec2::new(full.width(), 1.0)), 0.0, LINE.gamma_multiply(gone));
        }
        let busy = self.running.is_some() || self.moving.is_some();
        let doing = self.doing();
        let row = Rect::from_min_max(full.min + Vec2::new(MARGIN, 0.0), full.max - Vec2::new(32.0, 8.0));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let label = match (busy, doing) {
            (true, Some(Doing::Playing(_))) => "Jogando",
            (true, _) if self.moving.is_some() => "Espere",
            (true, _) => "Aberto",
            _ => "Jogar",
        };
        if main_button(&mut ui, (!busy).then_some(Icon::Play), label, Vec2::new(204.0, 58.0), self.game_dir.is_some() && !busy) {
            self.play();
        }
        ui.add_space(10.0);
        let (first, second) = self.going_on(doing);
        let left = ui.cursor().left();
        let p = ui.painter().clone();
        let first = p.layout_no_wrap(first, semi(16.0), TEXT);
        let second = p.layout_no_wrap(second, egui::FontId::proportional(13.5), DIM);
        let wide = first.size().x.max(second.size().x);
        p.galley(Pos2::new(left, row.center().y - 1.0 - first.size().y), first, TEXT);
        p.galley(Pos2::new(left, row.center().y + 2.0), second, DIM);
        ui.add_space(wide + 20.0);
        let edited = !busy && !self.edits.is_empty();
        if edited {
            if button(&mut ui, None, "Salvar") {
                self.save_options();
            }
            if link(&mut ui, "Desfazer") {
                self.edits.clear();
            }
        }
        if gone < 0.5 && !busy {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| self.hours(ui));
        }
    }

    /// Two lines on what is going on now.
    fn going_on(&self, doing: Option<Doing>) -> (String, String) {
        let mode = || format!("{}, {}", self.preset().unwrap_or("Personalizado"), if self.series_s { "Series S" } else { "Series X" });
        match (&self.running, doing) {
            (Some(r), Some(d)) => {
                let since = format!("Aberto há {}", clock_of(r.since.elapsed()));
                match d {
                    // (Jogar says the rest, larger.)
                    Doing::Playing(_) if self.page == Page::Jogar => (mode(), "Shaders prontos".to_owned()),
                    _ if self.page == Page::Jogar => (mode(), since),
                    Doing::Opening => ("Abrindo o jogo".to_owned(), since),
                    Doing::Shaders { made, of, left, new } => {
                        let name = if new { "Preparando" } else { "Carregando" };
                        let left = left.map_or("calculando o tempo".to_owned(), |s| format!("falta {}", live::wait(s)));
                        (format!("{name} os shaders: {}%", made * 100 / of.max(1)), format!("{} de {}, {left}", thousands(made), thousands(of)))
                    }
                    Doing::Playing(Some(fps)) => (format!("Jogando a {fps:.0} fps reais"), since),
                    Doing::Playing(None) => ("Jogando".to_owned(), since),
                }
            }
            (Some(r), None) => (format!("{} rodando", r.what), format!("Há {}", clock_of(r.since.elapsed()))),
            _ if self.moving.is_some() => ("Movendo os shaders".to_owned(), "Espere terminar para jogar.".to_owned()),
            _ if self.game_dir.is_none() => ("Falta a pasta do jogo".to_owned(), "Escolha na página Jogar.".to_owned()),
            _ if !self.edits.is_empty() => {
                let n = self.edits.len();
                (if n == 1 { "1 mudança não salva".to_owned() } else { format!("{n} mudanças não salvas") }, "Jogar também salva.".to_owned())
            }
            _ => {
                let shaders = if self.cache_bytes > SHADERS_READY { "Shaders prontos" } else { "Primeira vez: 20 a 60 min preparando os shaders" };
                (mode(), shaders.to_owned())
            }
        }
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
        egui::Area::new(egui::Id::new("toast")).order(egui::Order::Foreground).anchor(Align2::RIGHT_TOP, Vec2::new(-24.0, 78.0)).show(ctx, |ui| {
            let frame = egui::Frame::NONE
                .fill(POPUP)
                .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.6)))
                .corner_radius(CornerRadius::same(14))
                .shadow(egui::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(150) })
                .inner_margin(Margin::symmetric(16, 13));
            frame.show(ui, |ui| {
                ui.horizontal(|ui| {
                    info_icon(ui, color);
                    ui.scope(|ui| {
                        ui.set_max_width(340.0);
                        ui.add(egui::Label::new(text(&msg, 13.5, TEXT)).wrap());
                    });
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                    icon(ui.painter(), Icon::Close, r.center(), 14.0, if resp.hovered() || resp.has_focus() { TEXT } else { DIM });
                    ring(ui.painter(), r.shrink(3.0), 5.0, &resp);
                    close = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
                });
            });
        });
        if close {
            self.message = None;
        }
    }
}

const PAGES: [(Page, &str); 6] =
    [(Page::Jogar, "Jogar"), (Page::Opcoes, "Opções"), (Page::Partidas, "Partidas"), (Page::Saves, "Saves"), (Page::Benchmark, "Benchmark"), (Page::Ajuda, "Ajuda")];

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
        ring(p, r.shrink2(Vec2::new(8.0, 5.0)), 6.0, &resp);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sky(hour: f32) -> Sky {
        Sky { from: hour, to: hour, since: Instant::now(), lasts: 0.0, day: 0.0 }
    }

    #[test]
    fn the_hours_only_go_forward() {
        let mut s = sky(21.5);
        s.go(6.0, true);
        assert!(s.passing() && (s.to - 30.0).abs() < 1e-3 && s.hour() < 23.0);
        s.since -= Duration::from_secs(60);
        assert!(!s.passing() && (s.hour().rem_euclid(24.0) - 6.0).abs() < 1e-3);
        // The clock's own pace, midnight too: no hours pass by.
        s.go(6.02, true);
        assert!(!s.passing() && s.hour() == 6.02);
        let mut s = sky(23.99);
        s.go(0.01, true);
        assert!(!s.passing() && s.hour() == 0.01);
        // Nothing is to move: at once.
        s.go(18.0, false);
        assert!(!s.passing() && s.hour() == 18.0);
    }
}
