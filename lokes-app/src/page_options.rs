//! Opções: options.ini without opening it, in groups; at the side, what the option under the pointer does, with a drawing
//! of it. And the launcher's own settings.

use crate::ui::*;
use crate::{App, TOP, manage, options, page_play, session, sketch};
use eframe::egui::{self, Align2, Color32, FontId, Margin, Pos2, Rect, Sense, Ui, Vec2};

/// The hours the bay may stay at, and their names.
const HOURS: [(&str, Option<f32>); 5] = [("A do PC", None), ("Amanhecer", Some(6.2)), ("Dia", Some(13.0)), ("Pôr do sol", Some(18.2)), ("Noite", Some(21.5))];

/// How wide the words at the side are, and the least a page has for them to be there.
const SIDE: f32 = 292.0;
const ROOM: f32 = 1040.0;

impl App {
    pub(crate) fn page_options(&mut self, ui: &mut Ui) {
        // The title, and the search over the whole file at its right.
        ui.add_space(TOP);
        let (top, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 86.0), Sense::hover());
        ui.painter().text(Pos2::new(top.left() - 1.0, top.top()), Align2::LEFT_TOP, "Opções", display(40.0), Color32::WHITE);
        ui.painter().text(Pos2::new(top.left(), top.top() + 47.0), Align2::LEFT_TOP, "Valem na próxima vez que o jogo abrir.", FontId::proportional(15.0), DIM);
        let field = Rect::from_min_size(Pos2::new(top.right() - 300.0, top.top() + 6.0), Vec2::new(300.0, 40.0));
        self.search_field(ui, field);
        let searching = !self.search.trim().is_empty();
        // (Under the title, wherever the search left the cursor.)
        let body = Rect::from_min_max(Pos2::new(top.left(), top.bottom() + 8.0), Pos2::new(top.right(), ui.max_rect().bottom()));
        let aside = body.width() >= ROOM;
        let list = Rect::from_min_size(body.min, Vec2::new(168.0, body.height()));
        self.categories(&mut ui.new_child(egui::UiBuilder::new().max_rect(list)), searching);
        let right = if aside { body.right() - SIDE - 30.0 } else { body.right() };
        let rows = Rect::from_min_max(Pos2::new(list.right() + 28.0, body.top()), Pos2::new(right, body.bottom()));
        let mut mid = ui.new_child(egui::UiBuilder::new().max_rect(rows));
        let id = if searching { "busca".to_owned() } else { format!("opcoes-{}", self.tab) };
        egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(&mut mid, |ui| {
            ui.set_width(ui.available_width() - 14.0);
            match self.tab.checked_sub(1).map(|g| options::GROUPS.get(g)) {
                _ if searching => self.options_found(ui),
                None => self.options_main(ui),
                Some(Some(group)) => self.options_rows(ui, group.specs.iter()),
                Some(None) => self.launchers_own(ui),
            }
            ui.add_space(20.0);
        });
        if aside {
            let side = Rect::from_min_max(Pos2::new(body.right() - SIDE, body.top()), Pos2::new(body.right(), body.bottom() - 16.0));
            self.aside(&mut ui.new_child(egui::UiBuilder::new().max_rect(side)), searching);
        }
        ui.advance_cursor_after_rect(body);
    }

    fn search_field(&mut self, ui: &mut Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 12.0, WELL);
        let edit = egui::TextEdit::singleline(&mut self.search)
            .hint_text(text("Buscar uma opção", 14.5, DIM))
            .desired_width(rect.width())
            .margin(Margin { left: 40, right: 36, top: 0, bottom: 0 })
            .vertical_align(egui::Align::Center)
            .frame(false);
        let resp = ui.put(rect, edit);
        if resp.has_focus() {
            ui.painter().rect_stroke(rect, 12.0, egui::Stroke::new(1.5_f32, PINK), egui::StrokeKind::Inside);
        }
        icon(ui.painter(), Icon::Search, Pos2::new(rect.left() + 21.0, rect.center().y), 15.0, DIM);
        if !self.search.is_empty() {
            let c = Pos2::new(rect.right() - 20.0, rect.center().y);
            let resp = ui.interact(Rect::from_center_size(c, Vec2::splat(28.0)), egui::Id::new("search-clear"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            icon(ui.painter(), Icon::Close, c, 11.0, if resp.hovered() || resp.has_focus() { TEXT } else { DIM });
            if resp.clicked() {
                self.search.clear();
            }
        }
    }

    /// The groups down the side: the open one is lit, and those with changes say how many.
    fn categories(&mut self, ui: &mut Ui, searching: bool) {
        ui.spacing_mut().item_spacing.y = 2.0;
        let names = ["Modos"].into_iter().chain(options::GROUPS.iter().map(|g| g.title)).chain(["Launcher"]);
        for (i, name) in names.enumerate() {
            if i == options::GROUPS.len() + 1 {
                ui.add_space(6.0);
                divider(ui);
                ui.add_space(6.0);
            }
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(168.0, 38.0), Sense::click());
            let on = i == self.tab && !searching;
            let t = ui.ctx().animate_bool_responsive(resp.id, on || resp.hovered() || resp.has_focus());
            let p = ui.painter();
            if on {
                p.rect_filled(rect, 10.0, RAISED);
                p.rect_filled(Rect::from_center_size(Pos2::new(rect.left() + 7.0, rect.center().y), Vec2::new(3.0, 16.0)), 1.5, PINK);
            }
            ring(p, rect.shrink(3.0), 7.0, &resp);
            p.text(Pos2::new(rect.left() + 18.0, rect.center().y), Align2::LEFT_CENTER, name, semi(14.5), lerp(DIM, TEXT, t));
            let changed = i.checked_sub(1).and_then(|g| options::GROUPS.get(g)).map_or(0, |g| g.specs.iter().filter(|s| self.edits.iter().any(|(k, _)| k == s.key)).count());
            if changed > 0 {
                p.text(Pos2::new(rect.right() - 14.0, rect.center().y), Align2::RIGHT_CENTER, changed.to_string(), bold(13.5), PINK);
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.tab = i;
                self.search.clear();
                self.about = None;
            }
        }
    }

    /// What the search finds, under each group's name.
    fn options_found(&mut self, ui: &mut Ui) {
        let mut none = true;
        for group in options::GROUPS {
            let hits: Vec<_> = group.specs.iter().filter(|s| s.matches(&self.search)).collect();
            if !hits.is_empty() {
                if !none {
                    ui.add_space(16.0);
                }
                none = false;
                ui.label(strong(group.title, 13.5, DIM));
                self.options_rows(ui, hits.into_iter());
            }
        }
        if none {
            ui.label(strong("Nada com esse nome", 15.0, TEXT));
            ui.label(text("Tente a palavra que aparece no options.ini, como vrs ou turbo.", 13.5, DIM));
        }
    }

    /// Options, a line each.
    fn options_rows(&mut self, ui: &mut Ui, specs: impl Iterator<Item = &'static options::Spec>) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let right = (ui.available_width() * 0.56).min(420.0);
        for spec in specs {
            let current = self.value(spec.key);
            let changed = self.edits.iter().any(|(k, _)| k == spec.key);
            let mut next = current.clone();
            let rect = App::row(ui, 0.0, right, spec.label, changed, spec.help, |ui| {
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
                    ring(ui.painter(), r.shrink(3.0), 5.0, &resp);
                    let tip = format!("Voltar ao padrão ({})", options::shown(spec.default));
                    if resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        next = spec.default.to_owned();
                    }
                }
            });
            if ui.rect_contains_pointer(rect) || next != current {
                self.about = Some(spec.key);
            }
            divider(ui);
            if next != current {
                self.set(spec.key, next.trim().to_ascii_lowercase());
            }
        }
    }

    /// The option under the pointer, or the last one that was: what it does, drawn and in words.
    fn aside(&mut self, ui: &mut Ui, searching: bool) {
        let first = self.tab.checked_sub(1).and_then(|g| options::GROUPS.get(g)).and_then(|g| g.specs.first()).map(|s| s.key);
        let Some(spec) = self.about.or(first.filter(|_| !searching)).and_then(options::spec) else { return };
        if !searching && first.is_none() {
            return;
        }
        let full = ui.max_rect();
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(full.shrink(20.0)));
        let ui = &mut inner;
        let below = ui.painter().add(egui::Shape::Noop);
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.add(egui::Label::new(strong(spec.label, 16.0, TEXT)).wrap());
        if let Some(drawing) = sketch::of(spec.key) {
            ui.add_space(6.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), drawing.height()), Sense::hover());
            let log = self.logs[0].as_ref();
            let pc = self.found.lock().unwrap().pc.clone();
            let drawn = log.and_then(|l| l.drawn.as_ref()).and_then(|(_, out)| out.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
            let front = ui.input(|i| i.focused) && self.running.is_none();
            let t = ui.input(|i| i.time) as f32;
            let facts = sketch::Facts {
                key: spec.key,
                value: &|k| self.value(k),
                fps: log.and_then(|l| l.fps_stats()).map(|s| s.0),
                memory: log.and_then(|l| l.memory),
                vram_mb: pc.as_ref().map_or(0, |pc| pc.vram_mb),
                threads: pc.as_ref().map_or_else(|| std::thread::available_parallelism().map_or(8, |n| n.get()), |pc| pc.threads),
                screen: drawn.unwrap_or((1920.0, 1080.0)),
                t: if front { t } else { 0.0 },
            };
            drawing.draw(ui.painter(), rect, &facts);
            if drawing.moves() && front {
                ui.ctx().request_repaint();
            }
            ui.add_space(4.0);
        }
        ui.add(egui::Label::new(text(options::more(spec.key), 14.0, TEXT)).wrap());
        if let Some(warn) = options::redoes(spec.key) {
            ui.add_space(4.0);
            ui.add(egui::Label::new(text(warn, 13.5, WARN)).wrap());
        }
        ui.add_space(6.0);
        ui.label(text(format!("Padrão: {}. No options.ini: {}", options::shown(spec.default), spec.key), 12.5, DIM));
        let bottom = ui.min_rect().bottom() + 20.0;
        ui.painter().set(below, egui::epaint::RectShape::filled(Rect::from_min_max(full.min, Pos2::new(full.right(), bottom)), 18, PANEL));
    }

    /// The modes, what this PC is and what Lokes recommends for it, the profiles.
    fn options_main(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 2.0;
        let rec = self.recommended();
        let best = rec.as_ref().map(|(_, r)| r.preset);
        let current = self.preset();
        for p in options::PRESETS {
            let gave = session::gave(&self.sessions, p.name, self.series_s);
            if page_play::mode_row(ui, p.name, p.help, best == Some(p.name), gave, current == Some(p.name)) {
                self.use_preset(p);
            }
        }
        if current.is_none() {
            ui.add_space(6.0);
            ui.label(text("Tuas opções não são de nenhum dos três: estão personalizadas.", 13.5, DIM));
        }
        if let Some((pc, r)) = rec {
            section(ui, "Teu PC", "");
            divider(ui);
            let on = self.is_recommended(&r);
            let sub = format!("{:.0} GB de VRAM, {} GB de RAM e {} threads\n{}", pc.vram_mb as f64 / 1024.0, pc.ram_gb, pc.threads, r.why);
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

    /// The launcher's own settings (launcher.ini).
    fn launchers_own(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let before = self.prefs.clone();
        let wide = (ui.available_width() * 0.62).min(470.0);
        App::row(ui, 0.0, wide, "Hora da baía", false, "O céu atrás do launcher.", |ui| {
            let names = HOURS.map(|(n, _)| n);
            let mut v = HOURS.iter().find(|(_, h)| *h == self.prefs.hour).map_or("", |(n, _)| n).to_owned();
            if pills(ui, &names, &mut v, |c| c.to_owned()) {
                self.prefs.hour = HOURS.iter().find(|(n, _)| *n == v).and_then(|(_, h)| *h);
            }
        });
        divider(ui);
        App::row(ui, 0.0, 80.0, "Baía em movimento", false, "Ela para sozinha com o jogo aberto ou o launcher atrás de outra janela.", |ui| {
            switch(ui, &mut self.prefs.moving);
        });
        divider(ui);
        App::row(ui, 0.0, 80.0, "Backup dos saves antes de jogar", false, "Uma cópia a cada vez que o save mudou. Ficam as cinco últimas.", |ui| {
            switch(ui, &mut self.prefs.backup);
        });
        divider(ui);
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if button(ui, None, "Abrir o options.ini") {
                crate::open(&self.ini_path());
            }
            if link(ui, "Ler o arquivo de novo") {
                self.reload_options();
            }
        });
        if self.prefs != before {
            self.prefs.save(&self.root);
        }
    }

    /// Profiles: the options saved under a name ("Benchmark", "Bonito", "Leve") and put back in a click.
    fn profiles_list(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.profile_name).hint_text(text("Nome do perfil", 14.0, DIM)).desired_width(230.0).margin(Margin::symmetric(12, 9)));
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
                    self.message = Some((format!("Perfil \"{name}\" em uso. As opções de antes ficaram em options.ini.antes-perfil."), false));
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
}
