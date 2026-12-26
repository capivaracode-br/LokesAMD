//! What is new in this version, over the page: opened from the bar at the top.

use crate::App;
use crate::ui::*;
use eframe::egui::{self, Color32, Key, Modifiers, Pos2, Rect, Sense, Vec2};

const NEWS: &[(Icon, &str, &str)] = &[
    (Icon::Sun, "Uma baía de verdade no launcher", "O céu, o mar e a cidade acompanham a hora do teu PC. Arraste a barra das horas na página Jogar para ver o resto do dia."),
    (Icon::Bolt, "Geração de quadros até 6x em qualquer placa", "Com a Nitidez, que tira o rastro dos quadros gerados, e o Ritmo, que mostra todos no mesmo intervalo."),
    (Icon::Scale, "Quanto cada modo dá no teu PC", "O fps das tuas partidas aparece ao lado de cada modo. Em Partidas, veja o fps do começo ao fim e compare duas."),
    (Icon::Gem, "Memória reservada em placas de 8 GB", "Um pico de uso não deixa mais o jogo lento até reabrir. E o Modo Turbo segura o fps que você escolher."),
    (Icon::Disk, "Saves com calma", "Um backup antes de cada partida, e mais de um jogo ao mesmo tempo."),
    (Icon::Box, "Ajuda", "Checagem do PC, as teclas de cada botão, os shaders noutro disco e um zip pronto para pedir ajuda."),
];

impl App {
    pub(crate) fn news(&mut self, ctx: &egui::Context) {
        let t = ctx.animate_bool_with_time(egui::Id::new("news"), self.news, 0.16);
        if t <= 0.0 {
            return;
        }
        if self.news && self.prefs.seen != env!("CARGO_PKG_VERSION") {
            self.prefs.seen = env!("CARGO_PKG_VERSION").to_owned();
            self.prefs.save(&self.root);
        }
        let screen = ctx.screen_rect();
        let size = Vec2::new(620.0, 566.0_f32.min(screen.height() - 40.0));
        let area = Rect::from_center_size(screen.center(), size);
        let mut close = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        egui::Area::new(egui::Id::new("news-back")).order(egui::Order::Foreground).fixed_pos(Pos2::ZERO).show(ctx, |ui| {
            ui.set_opacity(t);
            let back = ui.allocate_rect(screen, Sense::click());
            ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(130));
            close |= back.clicked() && !ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| area.contains(p));
            glass(ui.painter(), area, 22, 0.80);
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink2(Vec2::new(32.0, 26.0))));
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(heading(format!("Novidades da {}", env!("CARGO_PKG_VERSION").trim_end_matches(".0")), 34.0, Color32::WHITE));
            ui.add_space(8.0);
            let list = ui.available_height() - 60.0;
            egui::ScrollArea::vertical().max_height(list).auto_shrink([false, false]).show(&mut ui, |ui| {
                for (ic, name, about) in NEWS {
                    let room = ui.available_width() - 60.0;
                    let title = ui.painter().layout((*name).to_owned(), semi(15.5), TEXT, room);
                    let sub = ui.painter().layout((*about).to_owned(), egui::FontId::proportional(13.5), DIM, room);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), title.size().y + sub.size().y + 16.0), Sense::hover());
                    icon(ui.painter(), *ic, Pos2::new(r.left() + 16.0, r.top() + 14.0), 21.0, PINK);
                    let at = Pos2::new(r.left() + 48.0, r.top() + 2.0);
                    let below = title.size().y + 3.0;
                    ui.painter().galley(at, title, TEXT);
                    ui.painter().galley(at + Vec2::new(0.0, below), sub, DIM);
                }
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                close |= main_button(ui, None, "Fechar", Vec2::new(120.0, 40.0), true);
                ui.add_space(6.0);
                ui.label(text("Quem vem da 1.0 prepara os shaders de novo, uma vez só.", 13.0, DIM));
            });
        });
        if close {
            self.news = false;
        }
    }
}
