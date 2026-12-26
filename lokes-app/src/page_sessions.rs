//! Partidas: the last sessions, how each one went from its start to its end, and two of them side by side.

use crate::session::{self, Session};
use crate::ui::*;
use crate::{App, TOP, logs, open, system, today};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

/// How wide the list is.
const LIST: f32 = 312.0;

/// A session's frame rate: the seconds in the world, and the frames a second then.
type Line = Vec<(f64, f64)>;

/// From its log, a point each few seconds; else from the points the list keeps.
fn line_of(s: &Session, log: Option<&logs::Summary>) -> Line {
    if let Some(log) = log {
        return log.world_line();
    }
    let n = s.line.len().max(2) as f64 - 1.0;
    s.line.iter().enumerate().map(|(i, v)| (s.played * i as f64 / n, f64::from(*v))).collect()
}

impl App {
    pub(crate) fn page_sessions(&mut self, ui: &mut Ui) {
        if self.sessions.is_empty() {
            App::title(ui, "Partidas", "Nenhuma ainda. Jogue uma vez, e ela aparece aqui com o fps do começo ao fim.");
            if button(ui, None, "Abrir a pasta dos logs") {
                open(&self.root.join("logs"));
            }
            return;
        }
        let picked = self.open_session.clone().filter(|s| self.sessions.iter().any(|o| o.start == *s)).unwrap_or_else(|| self.sessions[0].start.clone());
        let body = ui.available_rect_before_wrap();
        let list = Rect::from_min_size(body.min, Vec2::new(LIST, body.height()));
        let mut left = ui.new_child(egui::UiBuilder::new().max_rect(list));
        App::title(&mut left, "Partidas", "As últimas, da mais nova para a mais antiga.");
        let (offset, now) = (system::utc_offset(), today());
        egui::ScrollArea::vertical().id_salt("lista").auto_shrink([false, false]).show(&mut left, |ui| {
            ui.set_width(LIST - 12.0);
            ui.spacing_mut().item_spacing.y = 3.0;
            for s in &self.sessions {
                if session_row(ui, s, &session::when(&s.start, offset, now), s.start == picked) {
                    self.open_session = Some(s.start.clone());
                    self.beside = self.beside.take().filter(|b| *b != s.start);
                }
            }
            ui.add_space(16.0);
        });
        let right = Rect::from_min_max(Pos2::new(list.right() + 34.0, body.top()), body.max);
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(right));
        egui::ScrollArea::vertical().id_salt(("partida", &picked)).auto_shrink([false, false]).show(&mut side, |ui| {
            ui.set_width(ui.available_width() - 14.0);
            ui.add_space(TOP);
            self.one_session(ui, &picked);
            ui.add_space(20.0);
        });
        ui.advance_cursor_after_rect(body);
    }

    /// All there is on one session.
    fn one_session(&mut self, ui: &mut Ui, start: &str) {
        let Some(at) = self.sessions.iter().position(|s| s.start == start) else { return };
        let s = self.sessions[at].clone();
        let (offset, now) = (system::utc_offset(), today());
        let name = session::when(&s.start, offset, now);
        ui.spacing_mut().item_spacing.y = 0.0;
        let (top, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::hover());
        ui.painter().text(Pos2::new(top.left(), top.top() - 2.0), Align2::LEFT_TOP, capital(&name), display(32.0), Color32::WHITE);
        let mut tools = ui.new_child(egui::UiBuilder::new().max_rect(top).layout(egui::Layout::right_to_left(egui::Align::Center)));
        if button(&mut tools, Some(Icon::Copy), "Copiar resumo") {
            self.copy_report(&s);
        }
        let log = self.log_of(start);
        let mut said = vec![s.end.short().to_owned()];
        if s.fps > 0.0 {
            said.push(format!("{} jogados", session::lasted(s.played)));
        }
        said.extend(s.mode().map(str::to_owned).or((!s.options.is_empty()).then(|| "opções personalizadas".to_owned())));
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(10.0, 24.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 4.5, if s.end.bad() { BAD } else { GOOD });
            ui.label(text(said.join(", "), 14.5, TEXT));
        });
        let why = log.and_then(session::cause).filter(|_| s.end.bad()).unwrap_or(s.end.advice());
        if !why.is_empty() {
            ui.add_space(6.0);
            ui.scope(|ui| {
                ui.set_max_width(620.0);
                ui.add(egui::Label::new(text(why, 14.0, DIM)).wrap());
            });
        }
        if s.fps <= 0.0 {
            self.technical(ui, start);
            return;
        }
        ui.add_space(18.0);
        let mut all = vec![("fps reais", session::dec(s.fps), PINK)];
        if let Some(shown) = s.shown {
            all.push(("na tela", format!("{shown:.0}"), TEXT));
        }
        if let Some(low) = log.and_then(|l| l.fps_stats()).map(|f| f.1).or_else(|| s.line.iter().copied().reduce(f32::min).map(f64::from)) {
            all.push(("no pior trecho", format!("{low:.0}"), TEXT));
        }
        let marks = log.map(logs::Summary::world_hitches).unwrap_or_default();
        if let Some(log) = log {
            all.push(("do tempo a 30 ou mais", format!("{:.0}%", log.share_at_least(29.5) * 100.0), TEXT));
            all.push((if marks.len() == 1 { "travada" } else { "travadas" }, marks.len().to_string(), TEXT));
        }
        numbers(ui, &all);
        ui.add_space(20.0);
        // The one beside it, as a grey line.
        let beside = self.beside.as_ref().and_then(|b| self.sessions.iter().find(|o| o.start == *b)).cloned();
        let other = beside.as_ref().map(|b| line_of(b, self.log_of(&b.start)));
        
        chart(ui, &line_of(&s, log), other.as_ref(), &marks);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            legend(ui, PINK, &name);
            if let Some(b) = beside.as_ref().filter(|_| other.as_ref().is_some_and(|l| l.len() > 1)) {
                legend(ui, DIM, &session::when(&b.start, offset, now));
            }
            if !marks.is_empty() {
                legend(ui, WARN, "travadas");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let shown = beside.as_ref().map_or("Comparar com…".to_owned(), |b| session::when(&b.start, offset, now));
                let mut pick = self.beside.clone();
                egui::ComboBox::from_id_salt("comparar").selected_text(shown).width(190.0).height(320.0).show_ui(ui, |ui| {
                    if pick.is_some() {
                        ui.selectable_value(&mut pick, None, "Nenhuma");
                    }
                    for o in self.sessions.iter().filter(|o| o.start != start && o.fps > 0.0) {
                        ui.selectable_value(&mut pick, Some(o.start.clone()), format!("{}, {} fps", session::when(&o.start, offset, now), session::dec(o.fps)));
                    }
                });
                self.beside = pick;
            });
        });
        // What changed: against the one beside it, or the one before.
        let before = beside.clone().or_else(|| self.sessions[at + 1..].iter().find(|o| o.fps > 0.0).cloned());
        if let Some(b) = before {
            let then = session::when(&b.start, offset, now);
            let changes = session::changes(&b, &s);
            if beside.is_some() || changes.as_ref().is_some_and(|c| !c.is_empty()) {
                let by = s.fps - b.fps;
                let sub = match changes.as_deref() {
                    None => "As opções de uma das duas não ficaram anotadas.",
                    Some([]) => "As duas com as mesmas opções. O lugar do mapa e a hora do jogo também mudam o fps.",
                    Some(_) => "Compare no mesmo lugar do mapa: ele também muda o fps.",
                };
                section(ui, &format!("Diferença para {then}"), sub);
                ui.spacing_mut().item_spacing.y = 0.0;
                change_row(ui, "fps reais", &session::dec(b.fps), &session::dec(s.fps), Some(by));
                for (name, a, b) in changes.unwrap_or_default() {
                    divider(ui);
                    change_row(ui, &name, &a, &b, None);
                }
            }
        }
        self.technical(ui, start);
    }

    /// What helps who looks for a problem, closed until asked for.
    fn technical(&mut self, ui: &mut Ui, start: &str) {
        ui.add_space(22.0);
        ui.horizontal(|ui| {
            if button(ui, None, if self.technical { "Esconder detalhes técnicos" } else { "Detalhes técnicos" }) {
                self.technical = !self.technical;
            }
            if link(ui, "Abrir a pasta dos logs") {
                open(&self.root.join("logs"));
            }
        });
        if !self.technical {
            return;
        }
        ui.add_space(6.0);
        let Some(log) = self.log_of(start) else {
            ui.label(text("O log desta partida já foi trocado: só ficam os das duas últimas.", 13.5, DIM));
            return;
        };
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut lines: Vec<(&str, String)> = Vec::new();
        if let Some((drawn, out)) = &log.drawn {
            lines.push(("Imagem", format!("{drawn} desenhados, {out} na tela")));
        }
        if let Some((used, budget)) = log.memory {
            let gb = |mb: u32| session::dec(f64::from(mb) / 1024.0);
            lines.push(("Memória da placa", format!("até {} GB, de {} que o Windows deixa usar", gb(used), gb(budget))));
        }
        if let Some(late) = log.late() {
            lines.push(("Quadros atrasados", format!("{}% dos gerados", session::dec(late * 100.0))));
        }
        if let Some(worst) = log.world_hitches().iter().map(|h| h.1).reduce(f64::max) {
            lines.push(("Maior travada", format!("{worst:.0} ms")));
        }
        for (name, value) in lines {
            divider(ui);
            change_row(ui, name, "", &value, None);
        }
        if let Some(line) = &log.raio_x_cpu {
            section(ui, "Raio-X do processador", "Onde o envio de comandos gasta tempo, em ms por quadro.");
            let stages = logs::raio_x_stages(line);
            let top = stages.iter().map(|s| s.1).fold(0.0_f64, f64::max).max(0.001);
            for (name, ms) in stages.iter().take(10) {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(Vec2::new(250.0, 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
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
    }
}

/// A session as a line of the list; true when clicked.
fn session_row(ui: &mut Ui, s: &Session, when: &str, on: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 62.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let hover = ui.ctx().animate_bool_responsive(resp.id, resp.hovered() || resp.has_focus());
    let p = ui.painter();
    p.rect_filled(rect, 12.0, lerp(Color32::TRANSPARENT, RAISED, if on { 1.0 } else { 0.5 * hover }));
    if on {
        p.rect_filled(Rect::from_center_size(Pos2::new(rect.left() + 7.0, rect.center().y), Vec2::new(3.0, 26.0)), 1.5, PINK);
    }
    ring(p, rect.shrink(3.0), 9.0, &resp);
    let x = rect.left() + 20.0;
    let name = p.text(Pos2::new(x, rect.top() + 12.0), Align2::LEFT_TOP, capital(when), semi(14.5), TEXT);
    if s.end.bad() {
        p.circle_filled(Pos2::new(name.right() + 10.0, name.center().y + 1.0), 4.0, BAD);
    }
    let mode = s.mode().map_or(String::new(), |m| format!(", {m}"));
    let sub = if s.fps > 0.0 { format!("{}{mode}", session::lasted(s.played)) } else { s.end.short().to_owned() };
    p.text(Pos2::new(x, rect.top() + 33.0), Align2::LEFT_TOP, sub, FontId::proportional(13.0), DIM);
    if s.fps > 0.0 {
        let number = p.text(Pos2::new(rect.right() - 14.0, rect.center().y), Align2::RIGHT_CENTER, format!("{:.0}", s.fps), display(24.0), TEXT);
        let spot = Rect::from_min_max(Pos2::new(number.left() - 66.0, rect.top() + 18.0), Pos2::new(number.left() - 12.0, rect.bottom() - 18.0));
        spark(p, spot, &s.line, 45.0, if on { PINK } else { DIM });
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A value then and now, a line; `by`: by how much a number changed.
fn change_row(ui: &mut Ui, name: &str, before: &str, after: &str, by: Option<f64>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::hover());
    let p = ui.painter();
    let y = rect.center().y;
    let first = (rect.width() * 0.42).min(300.0);
    p.text(Pos2::new(rect.left(), y), Align2::LEFT_CENTER, name, FontId::proportional(14.0), DIM);
    let mut x = rect.left() + first;
    if !before.is_empty() {
        x = p.text(Pos2::new(x, y), Align2::LEFT_CENTER, format!("{before} para "), FontId::proportional(14.0), DIM).right();
    }
    let end = p.text(Pos2::new(x, y), Align2::LEFT_CENTER, after, semi(14.0), TEXT);
    if let Some(by) = by {
        let color = if by > 1.0 { GOOD } else if by < -1.0 { BAD } else { DIM };
        p.text(Pos2::new(end.right() + 14.0, y), Align2::LEFT_CENTER, format!("{by:+.1}").replace('.', ","), semi(14.0), color);
    }
}

/// A coloured dot and its name, for a chart's legend.
fn legend(ui: &mut Ui, color: Color32, name: &str) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(10.0, 24.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.0, color);
    ui.label(text(name, 13.0, DIM));
    ui.add_space(8.0);
}

/// The frame rate over the session, `other` behind it, and a mark for each hitch. Under the pointer, the numbers.
fn chart(ui: &mut Ui, line: &Line, other: Option<&Line>, hitches: &[(f64, f64)]) {
    let (outer, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 230.0), Sense::hover());
    let p = ui.painter_at(outer);
    p.rect_filled(outer, 14.0, WELL);
    if line.len() < 2 {
        p.text(outer.center(), Align2::CENTER_CENTER, "Curta demais para um gráfico", FontId::proportional(14.0), DIM);
        return;
    }
    let rect = Rect::from_min_max(outer.min + Vec2::new(44.0, 18.0), outer.max - Vec2::new(18.0, 30.0));
    let both = || line.iter().chain(other.into_iter().flatten());
    let long = both().map(|q| q.0).fold(1.0, f64::max);
    let top = (both().map(|q| q.1).fold(40.0, f64::max) / 10.0).ceil() * 10.0;
    let at = |t: f64, fps: f64| Pos2::new(rect.left() + (t / long) as f32 * rect.width(), rect.bottom() - (fps / top).clamp(0.0, 1.0) as f32 * rect.height());
    let step = if top > 80.0 { 30.0 } else { 15.0 };
    let mut g = 0.0;
    while g <= top {
        let y = at(0.0, g).y;
        let thirty = g == 30.0;
        p.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0_f32, if thirty { TEXT.gamma_multiply(0.42) } else { LINE }));
        p.text(Pos2::new(rect.left() - 12.0, y), Align2::RIGHT_CENTER, format!("{g:.0}"), if thirty { semi(12.5) } else { FontId::proportional(12.0) }, if thirty { TEXT } else { DIM });
        g += step;
    }
    // Minutes along the foot, five or six of them.
    let each = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0].into_iter().find(|m| long / 60.0 / m <= 6.0).unwrap_or(60.0);
    let mut m = 0.0;
    while m * 60.0 <= long {
        let x = at(m * 60.0, 0.0).x;
        p.text(Pos2::new(x, rect.bottom() + 9.0), Align2::CENTER_TOP, if m == 0.0 { "0".to_owned() } else { format!("{m:.0} min") }, FontId::proportional(12.0), DIM);
        m += each;
    }
    if let Some(other) = other {
        p.add(egui::Shape::line(other.iter().map(|q| at(q.0, q.1)).collect(), Stroke::new(1.6_f32, DIM.gamma_multiply(0.8))));
    }
    let mut under = egui::Mesh::default();
    for (i, q) in line.iter().enumerate() {
        let a = at(q.0, q.1);
        under.colored_vertex(a, PINK.gamma_multiply(0.34));
        under.colored_vertex(Pos2::new(a.x, rect.bottom()), Color32::TRANSPARENT);
        if i > 0 {
            let k = i as u32 * 2;
            under.add_triangle(k - 2, k - 1, k);
            under.add_triangle(k - 1, k, k + 1);
        }
    }
    p.add(egui::Shape::mesh(under));
    p.add(egui::Shape::line(line.iter().map(|q| at(q.0, q.1)).collect(), Stroke::new(2.2_f32, PINK)));
    for (t, ms) in hitches {
        // The longer, the taller.
        let x = at(*t, 0.0).x;
        let tall = (*ms / 40.0).clamp(4.0, 22.0) as f32;
        p.line_segment([Pos2::new(x, rect.bottom()), Pos2::new(x, rect.bottom() - tall)], Stroke::new(2.0_f32, WARN));
    }
    let Some(q) = resp.hover_pos().filter(|q| rect.expand(6.0).contains(*q)) else { return };
    let t = ((q.x - rect.left()) / rect.width()).clamp(0.0, 1.0) as f64 * long;
    let near = |l: &Line| l.iter().copied().min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs()));
    let Some((when, fps)) = near(line) else { return };
    let spot = at(when, fps);
    p.line_segment([Pos2::new(spot.x, rect.top()), Pos2::new(spot.x, rect.bottom())], Stroke::new(1.0_f32, TEXT.gamma_multiply(0.35)));
    p.circle_filled(spot, 5.0, PINK);
    p.circle_stroke(spot, 5.0, Stroke::new(2.0_f32, Color32::WHITE));
    let mut says = vec![(format!("{:.0} fps", fps), semi(14.0), TEXT), (format!("{}:{:02}", when as u64 / 60, when as u64 % 60), FontId::proportional(12.5), DIM)];
    if let Some((_, o)) = other.and_then(near).filter(|(w, _)| (w - t).abs() < 30.0) {
        says.push((format!("a outra: {o:.0} fps"), FontId::proportional(12.5), DIM));
    }
    if let Some((_, ms)) = hitches.iter().copied().find(|(h, _)| (at(*h, 0.0).x - q.x).abs() < 4.0) {
        says.push((format!("travada de {ms:.0} ms"), FontId::proportional(12.5), WARN));
    }
    let laid: Vec<_> = says.into_iter().map(|(s, f, c)| p.layout_no_wrap(s, f, c)).collect();
    let size = Vec2::new(laid.iter().map(|g| g.size().x).fold(0.0, f32::max) + 24.0, laid.iter().map(|g| g.size().y + 2.0).sum::<f32>() + 16.0);
    let left = if spot.x + 14.0 + size.x > rect.right() { spot.x - 14.0 - size.x } else { spot.x + 14.0 };
    let tip = Rect::from_min_size(Pos2::new(left, (spot.y - size.y / 2.0).clamp(outer.top() + 6.0, outer.bottom() - size.y - 6.0)), size);
    p.rect_filled(tip, 10.0, POPUP);
    let mut y = tip.top() + 8.0;
    for g in laid {
        let h = g.size().y;
        p.galley(Pos2::new(tip.left() + 12.0, y), g, TEXT);
        y += h + 2.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_with_no_log_is_drawn_from_the_list() {
        let s = Session { start: String::new(), played: 10.0, fps: 25.0, shown: None, late: None, end: session::End::Normal, options: vec![], line: vec![30.0, 25.0, 20.0] };
        assert_eq!(line_of(&s, None), [(0.0, 30.0), (5.0, 25.0), (10.0, 20.0)]);
        assert_eq!(line_of(&Session { line: vec![], ..s }, None), []);
    }
}
