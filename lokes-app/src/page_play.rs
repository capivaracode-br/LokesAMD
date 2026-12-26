//! Jogar: the bay, the modes with what each one gave on this PC, and how far the shaders are. And the steps before the
//! first game.

use crate::live::{self, Doing};
use crate::ui::*;
use crate::{App, SHADERS_READY, TOP, clock_of, human_bytes, options, session, system, thousands, today};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};

/// How wide the column of words is.
const COLUMN: f32 = 480.0;

/// The colour of the sky through the day, for the track of the hours.
const DAY: [(f32, u32); 13] = [
    (0.0, 0x15143a),
    (4.6, 0x241c50),
    (5.5, 0x9a5f9c),
    (6.2, 0xffb27e),
    (7.6, 0x9cc6e4),
    (10.0, 0x5fb0ea),
    (15.0, 0x64b0e8),
    (17.2, 0xf0b98c),
    (18.2, 0xff7a52),
    (18.9, 0xd8407e),
    (19.7, 0x6d2580),
    (21.0, 0x2a1b58),
    (24.0, 0x15143a),
];

fn sky_at(hour: f32) -> Color32 {
    let of = |c: u32| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
    let i = DAY.iter().rposition(|(h, _)| *h <= hour).unwrap_or(0).min(DAY.len() - 2);
    let ((a, from), (b, to)) = (DAY[i], DAY[i + 1]);
    lerp(of(from), of(to), ((hour - a) / (b - a)).clamp(0.0, 1.0))
}

fn mode_icon(name: &str) -> Icon {
    match name {
        "Desempenho" => Icon::Bolt,
        "Qualidade" => Icon::Gem,
        _ => Icon::Scale,
    }
}

/// A mode as a line to choose: its name, what it does, and at the right the frame rate it gave on this PC.
pub fn mode_row(ui: &mut Ui, name: &str, about: &str, best: bool, gave: Option<(f64, usize)>, on: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 64.0), Sense::click());
    let hover = ui.ctx().animate_bool_responsive(resp.id, resp.hovered() || resp.has_focus());
    let chosen = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, 0.16);
    let p = ui.painter();
    p.rect_filled(rect, 13.0, lerp(Color32::TRANSPARENT, RAISED_HI, chosen.max(0.42 * hover)));
    let tall = 32.0 * chosen;
    p.rect_filled(Rect::from_center_size(Pos2::new(rect.left() + 9.0, rect.center().y), Vec2::new(3.5, tall)), 2.0, PINK);
    ring(p, rect.shrink(3.0), 10.0, &resp);
    icon(p, mode_icon(name), Pos2::new(rect.left() + 38.0, rect.center().y), 21.0, if on { PINK } else { lerp(DIM, TEXT, hover) });
    let g = p.layout_no_wrap(name.to_owned(), bold(17.0), TEXT);
    let at = Pos2::new(rect.left() + 66.0, rect.top() + 10.0);
    let end = g.size().x;
    p.galley_with_override_text_color(at, g, if on { Color32::WHITE } else { lerp(DIM, TEXT, 0.7 + 0.3 * hover) });
    if best {
        p.text(at + Vec2::new(end + 10.0, 11.5), Align2::LEFT_CENTER, "pro teu PC", semi(12.5), GOOD);
    }
    p.text(at + Vec2::new(0.0, 24.0), Align2::LEFT_TOP, about, FontId::proportional(13.0), DIM);
    if let Some((fps, n)) = gave {
        let unit = p.text(Pos2::new(rect.right() - 18.0, rect.top() + 30.0), Align2::RIGHT_BOTTOM, "fps", FontId::proportional(13.0), DIM);
        p.text(Pos2::new(unit.left() - 5.0, rect.top() + 35.0), Align2::RIGHT_BOTTOM, format!("{fps:.0}"), display(27.0), if on { Color32::WHITE } else { TEXT });
        let of = if n == 1 { "1 partida".to_owned() } else { format!("{n} partidas") };
        p.text(Pos2::new(rect.right() - 18.0, rect.top() + 35.0), Align2::RIGHT_TOP, of, FontId::proportional(12.0), DIM);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

impl App {
    pub(crate) fn page_play(&mut self, ui: &mut Ui) {
        match self.doing() {
            Some(doing) => self.now(ui, doing),
            None if self.all_set() => self.home(ui),
            None => self.setup(ui),
        }
    }

    /// The big words at the top of the column, and the line under them.
    fn says(ui: &mut Ui, title: &str, sub: &str) {
        ui.add_space(TOP);
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(heading(title, 62.0, Color32::WHITE));
        ui.scope(|ui| {
            ui.set_max_width(COLUMN);
            ui.add(egui::Label::new(text(sub, 16.0, TEXT)).wrap());
        });
        ui.spacing_mut().item_spacing.y = 8.0;
    }

    /// With everything ready: the last session in a line, and the modes over the play button.
    fn home(&mut self, ui: &mut Ui) {
        let last = self.sessions.first().cloned();
        let when = last.as_ref().map(|s| session::when(&s.start, system::utc_offset(), today()));
        let sub = match (&last, when) {
            (Some(s), Some(when)) if s.fps > 0.0 => format!("Última partida: {when}, {} a {:.0} fps.", session::lasted(s.played), s.fps),
            (Some(_), Some(when)) => format!("Última partida: {when}."),
            _ => "Escolha o modo e aperte Jogar.".to_owned(),
        };
        App::says(ui, "Bora jogar?", &sub);
        if let Some(s) = last.filter(|s| s.end.bad()) {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new(10.0, 32.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 4.5, BAD);
                ui.label(strong(format!("{}.", s.end.short()), 14.5, TEXT));
                if link(ui, "Ver o que foi") {
                    self.open_session = Some(s.start.clone());
                    self.page = crate::Page::Partidas;
                }
            });
        }
        // The modes stand on the play button.
        let current = self.preset();
        let best = self.recommended().map(|(_, r)| r.preset);
        const FOOT: f32 = 60.0;
        let own = if current.is_none() { 36.0 } else { 0.0 };
        let tall = 3.0 * 64.0 + 2.0 * 2.0 + own + FOOT + 16.0;
        let all = ui.max_rect();
        let area = Rect::from_min_size(Pos2::new(all.left(), all.bottom() - tall), Vec2::new(COLUMN.min(all.width()), tall));
        glass(ui.painter(), area, 20, 0.68);
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(8.0)).layout(egui::Layout::top_down(egui::Align::Min)));
        ui.spacing_mut().item_spacing.y = 2.0;
        if current.is_none() {
            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), own - 2.0), Sense::hover());
            ui.painter().text(Pos2::new(r.left() + 14.0, r.center().y), Align2::LEFT_CENTER, "Tuas opções não são de nenhum destes modos.", FontId::proportional(13.5), DIM);
        }
        for preset in options::PRESETS {
            let on = current == Some(preset.name);
            let gave = session::gave(&self.sessions, preset.name, self.series_s);
            if mode_row(&mut ui, preset.name, preset.short, best == Some(preset.name), gave, on) && !on {
                self.use_preset(preset);
            }
        }
        let (foot, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), FOOT), Sense::hover());
        ui.painter().rect_filled(Rect::from_min_size(Pos2::new(foot.left() + 10.0, foot.top() + 6.0), Vec2::new(foot.width() - 20.0, 1.0)), 0.0, LINE);
        let inner = Rect::from_min_max(foot.min + Vec2::new(10.0, 10.0), foot.max - Vec2::new(14.0, 0.0));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let mut v = if self.series_s { "Series S" } else { "Series X" }.to_owned();
        if pills(&mut ui, &["Series S", "Series X"], &mut v, |c| c.to_owned()) {
            self.series_s = v == "Series S";
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            switch(ui, &mut self.intro);
            ui.label(text("Vídeo de abertura", 14.0, TEXT));
        });
    }

    /// While the game is open: how far its shaders are, then its frame rate.
    fn now(&mut self, ui: &mut Ui, doing: Doing) {
        let open = self.running.as_ref().map_or(std::time::Duration::ZERO, |r| r.since.elapsed());
        let all = ui.max_rect();
        match doing {
            Doing::Opening => App::says(ui, "Abrindo o jogo", "Ele aparece em outra janela."),
            Doing::Shaders { made, of, left, new } => {
                let (title, sub) = if new { ("Preparando os shaders", "É uma vez só. Quando o sol nascer, está pronto.") } else { ("Carregando os shaders", "Eles já estão prontos: é rápido.") };
                App::says(ui, title, sub);
                let part = made as f32 / of.max(1) as f32;
                let p = ui.painter();
                let foot = all.bottom() - 34.0;
                let wide = COLUMN.min(all.width());
                let bar = Rect::from_min_size(Pos2::new(all.left(), foot - 40.0), Vec2::new(wide, 8.0));
                p.text(Pos2::new(all.left() - 6.0, bar.top() - 2.0), Align2::LEFT_BOTTOM, format!("{:.0}%", (part * 100.0).floor()), display(150.0), Color32::WHITE);
                progress(p, bar, part);
                let wait = left.map_or("Calculando quanto falta".to_owned(), |s| format!("Falta {}", live::wait(s)));
                let end = p.text(Pos2::new(all.left(), bar.bottom() + 14.0), Align2::LEFT_TOP, wait, semi(16.0), TEXT);
                p.text(Pos2::new(end.right() + 14.0, end.bottom() - 1.0), Align2::LEFT_BOTTOM, format!("{} de {}", thousands(made), thousands(of)), FontId::proportional(14.0), DIM);
                if new && all.height() > 420.0 {
                    p.text(Pos2::new(all.left(), end.bottom() + 5.0), Align2::LEFT_TOP, "Pode minimizar: a barra de tarefas mostra quanto falta.", FontId::proportional(13.5), DIM);
                }
            }
            Doing::Playing(fps) => {
                App::says(ui, "Bom jogo", "O Lokes fica quieto até tu voltar.");
                ui.add_space(26.0);
                numbers(ui, &[("fps reais agora", fps.map_or("—".to_owned(), |f| format!("{f:.0}")), PINK), ("aberto há", clock_of(open), TEXT)]);
            }
        }
    }

    /// The hours of the bay on a track of their skies: drag to see another, and "Agora" goes back to the PC's own.
    pub(crate) fn hours(&mut self, ui: &mut Ui) {
        let wide = 158.0;
        let own = self.prefs.hour.is_some();
        let hour = if self.sky.passing() { self.sky.hour().rem_euclid(24.0) } else { self.prefs.hour.unwrap_or_else(|| system::hour_and_day().0) };
        let size = Vec2::new(38.0 + wide + 60.0 + if own { 54.0 } else { 0.0 }, 40.0);
        if ui.available_width() < size.x {
            return;
        }
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        glass(ui.painter(), rect, 20, 0.58);
        let track = Rect::from_min_size(Pos2::new(rect.left() + 40.0, rect.center().y - 3.0), Vec2::new(wide, 6.0));
        let resp = ui.interact(track.expand2(Vec2::new(10.0, 14.0)), ui.id().with("hours"), Sense::click_and_drag());
        let x = |h: f32| track.left() + h / 24.0 * track.width();
        let p = ui.painter();
        // The day as its skies, round at the ends.
        p.circle_filled(track.left_center(), 3.0, sky_at(0.0));
        p.circle_filled(track.right_center(), 3.0, sky_at(24.0));
        let mut mesh = egui::Mesh::default();
        for i in 0..=48_u32 {
            let h = i as f32 * 0.5;
            mesh.colored_vertex(Pos2::new(x(h), track.top()), sky_at(h));
            mesh.colored_vertex(Pos2::new(x(h), track.bottom()), sky_at(h));
            if i > 0 {
                let a = i * 2;
                mesh.add_triangle(a - 2, a - 1, a);
                mesh.add_triangle(a - 1, a, a + 1);
            }
        }
        p.add(egui::Shape::mesh(mesh));
        let lit = ui.ctx().animate_bool_responsive(resp.id, resp.hovered() || resp.dragged() || resp.has_focus());
        p.circle_filled(Pos2::new(x(hour), track.center().y), 7.0 + 1.5 * lit, Color32::WHITE);
        p.circle_stroke(Pos2::new(x(hour), track.center().y), 7.0 + 1.5 * lit, Stroke::new(3.0_f32, sky_at(hour)));
        ring(p, track.expand2(Vec2::new(8.0, 9.0)), 10.0, &resp);
        let sun = (5.7..18.6).contains(&hour);
        icon(p, if sun { Icon::Sun } else { Icon::Moon }, Pos2::new(rect.left() + 21.0, rect.center().y), 15.0, TEXT);
        p.text(Pos2::new(track.right() + 14.0, rect.center().y), Align2::LEFT_CENTER, format!("{:02.0}:{:02.0}", hour.floor(), (hour.fract() * 60.0).floor()), semi(13.5), TEXT);
        // Dragged, or by the arrows a quarter of an hour at a time.
        let mut to = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()).map(|q| (q.x - track.left()) / track.width() * 24.0);
        if resp.has_focus() {
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
            let step = ui.input(|i| i.num_presses(egui::Key::ArrowRight) as f32 - i.num_presses(egui::Key::ArrowLeft) as f32) * 0.25;
            if step != 0.0 {
                to = Some(hour + step);
            }
        }
        if let Some(to) = to.map(|h| h.clamp(0.0, 23.98)) {
            self.prefs.hour = Some(to);
            self.sky.set(to);
        }
        if resp.drag_stopped() || resp.clicked() || (resp.has_focus() && to.is_some()) {
            self.prefs.save(&self.root);
        }
        if own {
            let mut side = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(Pos2::new(rect.right() - 62.0, rect.top()), rect.max)).layout(egui::Layout::left_to_right(egui::Align::Center)));
            if link(&mut side, "Agora") {
                self.prefs.hour = None;
                self.prefs.save(&self.root);
            }
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Arraste para ver a baía noutra hora");
    }

    /// The steps before the first game, one by one.
    fn setup(&mut self, ui: &mut Ui) {
        App::says(ui, "Antes de jogar", "Quatro passos, e só na primeira vez.");
        let found = self.game_dir.is_some();
        let shaders = self.cache_bytes > SHADERS_READY;
        let rec = self.recommended();
        let on_rec = rec.as_ref().is_some_and(|(_, r)| self.is_recommended(r));
        let all = ui.max_rect();
        // (As tall as its steps were last time: a long folder takes a line more.)
        let id = egui::Id::new("steps");
        let tall = ui.data(|d| d.get_temp(id)).unwrap_or(252.0_f32);
        let area = Rect::from_min_size(Pos2::new(all.left(), all.bottom() - tall), Vec2::new(620.0_f32.min(all.width()), tall));
        glass(ui.painter(), area, 20, 0.70);
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink2(Vec2::new(20.0, 10.0))).layout(egui::Layout::top_down(egui::Align::Min)));
        let ui = &mut ui;
        ui.spacing_mut().item_spacing.y = 0.0;
        let dir = self.game_dir.clone().unwrap_or_default();
        let (name, sub) = if found { ("Pasta do jogo", dir.as_str()) } else { ("Escolha a pasta do jogo", "A que tem o game_scarlett_master.exe.") };
        App::step(ui, 1, found, !found, name, sub, 160.0, |ui| {
            let clicked = if found { button(ui, None, "Trocar") } else { main_button(ui, None, if self.picking { "Escolhendo…" } else { "Escolher pasta" }, Vec2::new(150.0, 38.0), !self.picking) };
            if clicked {
                self.pick_folder();
            }
        });
        let sub = if self.series_s { "O certo para placas de 8 GB." } else { "Pede 12 GB de VRAM ou mais." };
        App::step(ui, 2, found, false, "Versão do Xbox", sub, 190.0, |ui| {
            let mut v = if self.series_s { "Series S" } else { "Series X" }.to_owned();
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
        App::step(ui, 3, found, false, "Opções", &sub, if offer.is_some() { 250.0 } else { 80.0 }, |ui| {
            if link(ui, "Ver") {
                self.page = crate::Page::Opcoes;
            }
            if let Some((_, r)) = offer && button(ui, None, "Usar recomendadas") {
                self.apply_recommended(r);
            }
        });
        let (name, sub) = if shaders {
            ("Shaders prontos", format!("{} guardados: os próximos inícios são rápidos.", human_bytes(self.cache_bytes)))
        } else {
            ("Prepare os shaders", "Aperte Jogar e deixe rodar: leva de 20 a 60 min, uma vez só.".to_owned())
        };
        App::step(ui, 4, shaders, found && !shaders, name, &sub, 0.0, |_| {});
        let now = ui.min_rect().height() + 20.0;
        if (now - tall).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(id, now));
            ui.ctx().request_repaint();
        }
    }

    /// One of the steps: its badge, title and line under it, and the control on the right.
    #[allow(clippy::too_many_arguments)]
    fn step(ui: &mut Ui, n: usize, done: bool, next: bool, title: &str, sub: &str, right: f32, control: impl FnOnce(&mut Ui)) {
        let rect = App::row(ui, 42.0, right, title, false, sub, control);
        badge(ui.painter(), Pos2::new(rect.left() + 13.0, rect.center().y), n, done, next);
        if n < 4 {
            divider(ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_track_joins_midnight_with_midnight() {
        assert_eq!(sky_at(0.0), sky_at(24.0));
        assert!((0..=96).all(|i| sky_at(i as f32 * 0.25).a() == 255));
    }
}
