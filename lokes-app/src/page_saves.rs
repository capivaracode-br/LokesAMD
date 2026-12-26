//! Saves: the game in play, the others that wait, and the backups.

use crate::ui::*;
use crate::{App, Change, games, human_bytes, manage, open, today};
use eframe::egui::{self, Margin, Pos2, Ui, Vec2};

impl App {
    /// The game in play and the ones that wait; and the backups, put back with a backup of what is there now first.
    pub(crate) fn page_saves(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 14.0);
            App::title(ui, "Saves", "Dá para ter mais de um jogo, e para voltar atrás em qualquer um.");
            self.games_list(ui);
            section(ui, "Backups", "Eles ficam na pasta backups, ao lado do Lokes. Feche o jogo antes de restaurar.");
            ui.spacing_mut().item_spacing.y = 0.0;
            divider(ui);
            let before = self.prefs.backup;
            App::row(ui, 0.0, 80.0, "Fazer um antes de cada partida", false, "Só quando o save mudou. Ficam os cinco últimos.", |ui| {
                switch(ui, &mut self.prefs.backup);
            });
            if self.prefs.backup != before {
                self.prefs.save(&self.root);
            }
            divider(ui);
            if self.backups.is_empty() {
                App::row(ui, 0.0, 0.0, "Nenhum backup ainda", false, "Faça um antes de testar uma versão nova ou mexer nas opções.", |_| {});
            }
            let mut restore = None;
            let current = games::current(&self.root);
            for b in &self.backups {
                let asked = self.confirm_restore.as_deref() == Some(b.path.as_path());
                let named = manage::Named::of(&b.name);
                let when = named.as_ref().map_or(b.name.clone(), |n| n.when(today()));
                let of = named.as_ref().and_then(|n| n.game.as_ref());
                let sub = match of.filter(|g| **g != current) {
                    Some(g) if asked => format!("Este é de \"{g}\", e o jogo em uso é \"{current}\". Os saves de agora vão antes para um backup próprio."),
                    _ if asked => "Os saves de agora vão antes para um backup próprio. Clique em Confirmar.".to_owned(),
                    other => {
                        let game = other.map(|g| format!("do jogo \"{g}\""));
                        let what = named.as_ref().map(|n| n.what.clone()).filter(|w| !w.is_empty());
                        capital(&what.into_iter().chain(game).chain([human_bytes(b.bytes)]).collect::<Vec<_>>().join(", "))
                    }
                };
                App::row(ui, 0.0, 220.0, &when, false, &sub, |ui| {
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
                            let name = kept.file_name().and_then(|s| manage::Named::of(&s.to_string_lossy())).map_or(String::new(), |n| format!(", {}", n.when(today()).to_lowercase()));
                            self.message = Some((format!("Saves restaurados. Os de antes estão nos backups{name}."), false));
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
    fn games_list(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        divider(ui);
        let current = games::current(&self.root);
        let data = manage::title_data(&self.root);
        let here = manage::size_of(&data.join("saves"));
        let sub = if here > 0 { format!("É o que abre quando você aperta Jogar. {}", human_bytes(here)) } else { "Sem saves ainda: jogue e salve uma vez.".to_owned() };
        let rect = App::row(ui, 24.0, 300.0, &current, false, &sub, |ui| {
            if here > 0 && button(ui, Some(Icon::Disk), "Fazer backup") {
                match manage::backup(&self.root, "") {
                    Ok(_) => self.message = Some(("Backup feito.".to_owned(), false)),
                    Err(e) => self.message = Some((format!("Não fiz o backup: {e}"), true)),
                }
                self.backups = manage::backups(&self.root);
            }
            if link(ui, "Abrir pasta") {
                open(&data.join("saves"));
            }
        });
        ui.painter().circle_filled(Pos2::new(rect.left() + 6.0, rect.center().y), 4.5, GOOD);
        let mut asked = None;
        for (name, bytes) in &self.others {
            divider(ui);
            let sure = self.confirm_game == Some(Change::GoTo(name.clone()));
            let sub = if sure { format!("\"{current}\" fica guardado. Clique em Confirmar.") } else { human_bytes(*bytes) };
            App::row(ui, 24.0, 220.0, name, false, &sub, |ui| {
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
                    .margin(Margin::symmetric(12, 9)),
            );
            if field.changed() {
                self.confirm_game = None;
            }
            let sure = self.confirm_game == Some(Change::Begin);
            let clicked = if sure { main_button(ui, None, "Confirmar", Vec2::new(112.0, 36.0), true) } else { button(ui, None, "Começar outro do zero") };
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
}
