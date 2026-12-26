//! Benchmark: VIrage's route, and two runs of it side by side.

use crate::ui::*;
use crate::{App, bench, open, system, today};
use eframe::egui::{self, Pos2, Rect, Sense, Stroke, Ui, Vec2};

impl App {
    pub(crate) fn page_bench(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 14.0);
            App::title(ui, "Benchmark", "A mesma rota toda vez, para comparar versões e opções sem a sorte no meio.");
            self.bench(ui);
            ui.add_space(20.0);
        });
    }

    fn bench(&mut self, ui: &mut Ui) {
        let ok = self.root.join("virage").join("record.py").exists();
        ui.spacing_mut().item_spacing.y = 0.0;
        divider(ui);
        let help = if ok {
            "São 6 trechos, uns 10 minutos. Feche o navegador, e não mexa no mouse."
        } else {
            "Falta o VIrage, que faz a rota: ele vai na pasta virage, ao lado do Lokes."
        };
        App::row(ui, 0.0, 330.0, "Rodar a rota", false, help, |ui| {
            let busy = self.running.is_some();
            if ok && !busy && button(ui, Some(Icon::Timer), "Rodar") {
                let mut args = vec!["-Bench", "virage-reference"];
                if self.series_s {
                    args.push("-SeriesS");
                }
                self.launch("Benchmark", &args);
            }
            if link(ui, "Abrir pasta") {
                open(&self.root.join("bench"));
            }
            if link(ui, "Atualizar lista") {
                self.reload_runs();
            }
        });
        divider(ui);
        if self.runs.is_empty() {
            App::row(ui, 0.0, 0.0, "Nenhum teste ainda", false, "Rode o primeiro e ele aparece aqui.", |_| {});
            return;
        }
        let (offset, now) = (system::utc_offset(), today());
        let label = |r: &bench::Run| format!("{}, {}", bench::when(&r.name, offset, now), r.fps.map_or("—".to_owned(), |f| format!("{f:.1} fps")));
        let names: Vec<String> = self.runs.iter().map(label).collect();
        section(ui, "Comparar dois testes", "");
        ui.columns(2, |cols| {
            for (col, (tag, which, id, color)) in cols.iter_mut().zip([("Antes", self.base, "base", DIM), ("Depois", self.compare, "compare", PINK)]) {
                let mut pick = which;
                let ui = col;
                ui.label(strong(tag, 13.0, color));
                egui::ComboBox::from_id_salt(id).selected_text(names.get(pick).cloned().unwrap_or_default()).width(ui.available_width()).show_ui(ui, |ui| {
                    for (i, n) in names.iter().enumerate() {
                        ui.selectable_value(&mut pick, i, n);
                    }
                });
                if let Some(r) = self.runs.get(pick) {
                    let (s, c) = match (&r.failure, r.status.as_str()) {
                        (Some(f), _) => (format!("não terminou ({f})"), BAD),
                        (None, "complete") => ("completo".to_owned(), DIM),
                        (None, s) => (s.to_owned(), DIM),
                    };
                    ui.add(egui::Label::new(text(format!("{s}, exe {}", r.exe_sha.get(..8).unwrap_or("")), 12.5, c)).truncate());
                }
                if id == "base" {
                    self.base = pick;
                } else {
                    self.compare = pick;
                }
            }
        });
        let (Some(a), Some(b)) = (self.runs.get(self.base), self.runs.get(self.compare)) else { return };
        // The totals, then pass by pass.
        ui.add_space(20.0);
        let (fa, fb) = (a.fps.unwrap_or(0.0), b.fps.unwrap_or(0.0));
        let diff = if fa > 0.0 { (fb / fa - 1.0) * 100.0 } else { 0.0 };
        let color = if diff > 1.0 { GOOD } else if diff < -1.0 { BAD } else { TEXT };
        numbers(ui, &[("fps antes", format!("{fa:.1}"), DIM), ("fps depois", format!("{fb:.1}"), TEXT), ("diferença", format!("{diff:+.1}%"), color)]);
        section(ui, "Trecho a trecho", "Cinza é antes, rosa é depois. O traço marca 30 fps.");
        {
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
                    p.rect_filled(rect, 8.0, WELL);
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
                    p.line_segment([Pos2::new(x30, rect.top()), Pos2::new(x30, rect.bottom())], Stroke::new(1.0_f32, TEXT.gamma_multiply(0.45)));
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
                        ui.label(text(format!("1% pior: {} e {}", low(pa.and_then(|p| p.p99_ms)), low(pb.p99_ms)), 12.0, DIM));
                    });
                });
            }
        }
    }
}
