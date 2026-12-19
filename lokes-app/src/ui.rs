//! The look: Windows' own Segoe UI, the Vice City night (purple, sunset pink,
//! orange, neon cyan), rounded cards with soft shadows, and the few widgets
//! the pages share (switches, pills, buttons, gradients).

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Pos2, Rect, Response,
    RichText, Sense, Shadow, Stroke, Ui, Vec2,
};
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(0x0d, 0x07, 0x18);
pub const PANEL: Color32 = Color32::from_rgb(0x15, 0x0c, 0x26);
pub const CARD: Color32 = Color32::from_rgb(0x1f, 0x13, 0x38);
pub const CARD_HI: Color32 = Color32::from_rgb(0x2a, 0x1a, 0x4a);
pub const LINE: Color32 = Color32::from_rgb(0x34, 0x22, 0x58);
pub const PINK: Color32 = Color32::from_rgb(0xff, 0x3d, 0x9a);
pub const ORANGE: Color32 = Color32::from_rgb(0xff, 0x8a, 0x3d);
pub const PURPLE: Color32 = Color32::from_rgb(0x8b, 0x5c, 0xff);
pub const CYAN: Color32 = Color32::from_rgb(0x2e, 0xe6, 0xff);
pub const TEXT: Color32 = Color32::from_rgb(0xf4, 0xee, 0xff);
pub const DIM: Color32 = Color32::from_rgb(0x9d, 0x8c, 0xbf);
pub const GOOD: Color32 = Color32::from_rgb(0x4d, 0xf0, 0x9c);
pub const BAD: Color32 = Color32::from_rgb(0xff, 0x5c, 0x6c);

/// The bold family, for titles and numbers.
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// The semibold family, for names and buttons.
pub fn semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semi".into()))
}

pub fn text(s: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(s).size(size).color(color)
}

pub fn strong(s: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(s).font(semi(size)).color(color)
}

pub fn heading(s: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(s).font(bold(size)).color(color)
}

/// The first of `paths` that reads.
fn first_font(paths: &[&str]) -> Option<Vec<u8>> {
    paths.iter().find_map(|p| std::fs::read(p).ok())
}

/// Segoe UI from Windows' own fonts (Inter where it is not, as on the Linux this is tested on), egui's own
/// fonts behind it for the symbols and emoji. Nothing of a font goes in the app.
fn fonts(ctx: &egui::Context) {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let at = |name: &str| format!("{windir}\\Fonts\\{name}");
    let roles = [
        ("regular", vec![at("segoeui.ttf"), "/usr/share/fonts/opentype/inter/Inter-Regular.otf".into()]),
        ("semi", vec![at("seguisb.ttf"), "/usr/share/fonts/opentype/inter/Inter-SemiBold.otf".into()]),
        ("bold", vec![at("segoeuib.ttf"), "/usr/share/fonts/opentype/inter/Inter-Bold.otf".into()]),
        ("symbols", vec![at("seguisym.ttf")]),
    ];
    let mut defs = FontDefinitions::default();
    let fallback: Vec<String> = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut loaded = Vec::new();
    for (role, paths) in roles {
        let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
        if let Some(bytes) = first_font(&paths) {
            defs.font_data.insert(role.to_owned(), Arc::new(FontData::from_owned(bytes)));
            loaded.push(role);
        }
    }
    let family = |main: &str| {
        let mut list = Vec::new();
        if loaded.contains(&main) {
            list.push(main.to_owned());
        } else if loaded.contains(&"regular") {
            list.push("regular".to_owned());
        }
        if loaded.contains(&"symbols") {
            list.push("symbols".to_owned());
        }
        list.extend(fallback.iter().cloned());
        list
    };
    defs.families.insert(FontFamily::Proportional, family("regular"));
    defs.families.insert(FontFamily::Name("semi".into()), family("semi"));
    defs.families.insert(FontFamily::Name("bold".into()), family("bold"));
    ctx.set_fonts(defs);
}

pub fn theme(ctx: &egui::Context) {
    fonts(ctx);
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = CARD;
    v.extreme_bg_color = BG;
    v.faint_bg_color = CARD_HI;
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = CYAN;
    v.selection.bg_fill = PINK.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0_f32, PINK);
    v.window_corner_radius = CornerRadius::same(12);
    v.window_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(140) };
    v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(150) };
    v.window_stroke = Stroke::new(1.0_f32, LINE);
    let w = &mut v.widgets;
    for (state, fill, stroke) in [
        (&mut w.inactive, CARD_HI, LINE),
        (&mut w.hovered, Color32::from_rgb(0x3a, 0x26, 0x66), PURPLE),
        (&mut w.active, PINK, PINK),
        (&mut w.open, CARD_HI, PURPLE),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0_f32, stroke);
        state.corner_radius = CornerRadius::same(8);
        state.fg_stroke = Stroke::new(1.5_f32, TEXT);
    }
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    w.noninteractive.corner_radius = CornerRadius::same(8);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(10.0, 8.0);
        s.spacing.button_padding = Vec2::new(14.0, 7.0);
        s.spacing.interact_size.y = 30.0;
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(15.0));
        s.text_styles.insert(egui::TextStyle::Button, FontId::new(15.0, FontFamily::Name("semi".into())));
        s.text_styles.insert(egui::TextStyle::Small, FontId::proportional(13.0));
    });
}

/// A rounded card with a soft shadow, the width it is given.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::default()
        .fill(glass())
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(CornerRadius::same(14))
        .shadow(Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(90) })
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A card's title and the line under it.
pub fn card_title(ui: &mut Ui, title: &str, sub: &str) {
    ui.label(strong(title, 17.0, TEXT));
    if !sub.is_empty() {
        ui.label(text(sub, 13.0, DIM));
    }
    ui.add_space(8.0);
}

/// A section's small caps line above its card.
pub fn section(ui: &mut Ui, s: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(s.to_uppercase()).font(semi(12.0)).color(CYAN).extra_letter_spacing(1.2));
    ui.add_space(2.0);
}

/// `rect` filled left to right through `colors`, its corners rounded by `r` only as far as a mesh goes
/// (the gradient's own corners are square; a rounded frame is painted over it where wanted).
pub fn gradient(ui: &Ui, rect: Rect, colors: &[Color32]) {
    let mut mesh = egui::Mesh::default();
    let n = colors.len().max(2) - 1;
    for (i, c) in colors.iter().enumerate() {
        let x = rect.left() + rect.width() * i as f32 / n as f32;
        mesh.colored_vertex(Pos2::new(x, rect.top()), *c);
        mesh.colored_vertex(Pos2::new(x, rect.bottom()), *c);
    }
    for i in 0..n as u32 {
        let a = i * 2;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 2, a + 3);
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// `rect` filled top to bottom from `top` to `bottom`.
pub fn vgradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// A strip along `spine`, `width(t)` wide at each point (t from 0 to 1), in one color: a palm's trunk or frond.
fn strip(p: &egui::Painter, spine: &[Pos2], width: impl Fn(f32) -> f32, color: Color32) {
    if spine.len() < 2 {
        return;
    }
    let mut mesh = egui::Mesh::default();
    let n = spine.len() - 1;
    for (i, pt) in spine.iter().enumerate() {
        let a = spine[i.saturating_sub(1)];
        let b = spine[(i + 1).min(n)];
        let d = (b - a).normalized();
        let normal = Vec2::new(-d.y, d.x) * width(i as f32 / n as f32) / 2.0;
        mesh.colored_vertex(*pt + normal, color);
        mesh.colored_vertex(*pt - normal, color);
    }
    for i in 0..n as u32 {
        let k = i * 2;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 2, k + 3);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// A palm tree's silhouette: a leaning, tapering trunk and drooping fronds, `h` tall from `base`.
pub fn palm(p: &egui::Painter, base: Pos2, h: f32, lean: f32, color: Color32) {
    let top = Pos2::new(base.x + lean * h, base.y - h);
    let ctrl = Pos2::new(base.x + lean * h * 0.15, base.y - h * 0.55);
    let trunk: Vec<Pos2> = (0..=24)
        .map(|i| {
            let t = i as f32 / 24.0;
            let u = 1.0 - t;
            Pos2::new(u * u * base.x + 2.0 * u * t * ctrl.x + t * t * top.x, u * u * base.y + 2.0 * u * t * ctrl.y + t * t * top.y)
        })
        .collect();
    strip(p, &trunk, |t| h * (0.055 - 0.03 * t), color);
    // Fronds: arching out from the crown and hanging at the tips, each feathered with leaflets on both sides.
    let len = h * 0.34;
    let down = Vec2::new(0.0, 1.0);
    for k in 0..10 {
        let f = k as f32 / 9.0;
        let angle = -std::f32::consts::PI * (0.04 + 0.92 * f) + (k as f32 * 2.3).sin() * 0.08;
        let dir = Vec2::new(angle.cos(), angle.sin());
        let reach = len * (0.85 + 0.25 * (k as f32 * 1.7).cos().abs());
        let spine: Vec<Pos2> = (0..=20)
            .map(|i| {
                let t = i as f32 / 20.0;
                let droop = t * t * reach * (0.75 + 0.35 * dir.x.abs());
                top + dir * reach * t + down * droop
            })
            .collect();
        strip(p, &spine, |t| reach * 0.05 * (1.0 - t * 0.8), color);
        for i in 1..20 {
            let t = i as f32 / 20.0;
            let d = (spine[i + 1] - spine[i - 1]).normalized();
            let n = Vec2::new(-d.y, d.x);
            let l = reach * 0.22 * (1.0 - t).powf(0.6) * (t * 5.0).min(1.0);
            for side in [1.0_f32, -1.0] {
                let leaf = (n * side * 0.75 + d * 0.55 + down * 0.35).normalized();
                let from = spine[i];
                let to = from + leaf * l;
                let mid = from + leaf * l * 0.5 + down * l * 0.08;
                strip(p, &[from, mid, to], |u| (reach * 0.035) * (1.0 - u * 0.85), color);
            }
        }
    }
    p.circle_filled(top, h * 0.035, color);
}

/// A row of towers along `rect`'s bottom, some with antennas and a few lit windows.
pub fn skyline(p: &egui::Painter, rect: Rect, seed: u32, color: Color32, lit: Color32) {
    let mut x = rect.left();
    let mut s = seed;
    while x < rect.right() {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let w = rect.height() * (0.10 + (s >> 28) as f32 * 0.02);
        let h = rect.height() * (0.25 + ((s >> 20) & 0x3f) as f32 / 63.0 * 0.75);
        let tower = Rect::from_min_max(Pos2::new(x, rect.bottom() - h), Pos2::new(x + w, rect.bottom()));
        p.rect_filled(tower, 0.0, color);
        if s & 7 == 1 {
            p.line_segment([Pos2::new(tower.center().x, tower.top()), Pos2::new(tower.center().x, tower.top() - h * 0.15)], Stroke::new(1.5_f32, color));
        }
        let rows = (h / 9.0) as i32;
        for r in 1..rows {
            for c in 0..((w / 7.0) as i32).max(1) {
                let bits = s.rotate_left((r * 5 + c * 3) as u32);
                if bits & 0x1f == 3 {
                    let wr = Rect::from_min_size(Pos2::new(tower.left() + 3.0 + c as f32 * 7.0, tower.top() + r as f32 * 9.0), Vec2::new(2.5, 3.0));
                    p.rect_filled(wr, 0.0, lit);
                }
            }
        }
        x += w + 1.0;
    }
}

/// Glow: soft circles of `color` getting fainter outward from `center`.
pub fn glow(p: &egui::Painter, center: Pos2, radius: f32, color: Color32, strength: f32) {
    for i in (1..=14).rev() {
        let r = radius * i as f32 / 14.0;
        p.circle_filled(center, r, color.gamma_multiply(strength / 14.0));
    }
}

/// The sidebar's foot: the sky going pink behind the city and its palms.
pub fn sidebar_art(p: &egui::Painter, rect: Rect) {
    vgradient(p, rect, Color32::TRANSPARENT, Color32::from_rgb(0x5a, 0x12, 0x5c));
    glow(p, Pos2::new(rect.center().x, rect.bottom()), rect.width() * 0.8, PINK, 0.35);
    let back = Color32::from_rgb(0x3a, 0x10, 0x48);
    skyline(p, Rect::from_min_max(Pos2::new(rect.left(), rect.top() + rect.height() * 0.35), rect.right_bottom()), 7, back, PINK.gamma_multiply(0.6));
    let front = Color32::from_rgb(0x16, 0x06, 0x22);
    skyline(p, Rect::from_min_max(Pos2::new(rect.left(), rect.top() + rect.height() * 0.6), rect.right_bottom()), 99, front, ORANGE.gamma_multiply(0.7));
    palm(p, Pos2::new(rect.left() + rect.width() * 0.74, rect.bottom()), rect.height() * 0.80, -0.10, front);
    palm(p, Pos2::new(rect.left() + rect.width() * 0.16, rect.bottom()), rect.height() * 0.55, 0.16, front);
}

/// The page's backdrop: a pink haze at the top right, the city and palms on the right, all fading into the
/// panel on the left where the page's text is. `strength` from 0 (none) to 1.
pub fn backdrop(p: &egui::Painter, rect: Rect, strength: f32) {
    if strength <= 0.0 {
        return;
    }
    let k = strength;
    glow(p, Pos2::new(rect.right() - rect.width() * 0.18, rect.top() + rect.height() * 0.15), rect.height() * 0.85, Color32::from_rgb(0xc0, 0x1f, 0x7a), 0.55 * k);
    glow(p, Pos2::new(rect.right() - rect.width() * 0.05, rect.bottom()), rect.height() * 0.6, PURPLE, 0.35 * k);
    let far = Color32::from_rgb(0x2c, 0x0d, 0x3c).gamma_multiply(k);
    let near = Color32::from_rgb(0x12, 0x06, 0x1e).gamma_multiply(k.max(0.6));
    let city = Rect::from_min_max(Pos2::new(rect.left() + rect.width() * 0.40, rect.top() + rect.height() * 0.48), rect.right_bottom());
    skyline(p, city, 31, far, PINK.gamma_multiply(0.45 * k));
    let mid = Color32::from_rgb(0x1e, 0x08, 0x2e).gamma_multiply(k.max(0.6));
    let low = Rect::from_min_max(Pos2::new(rect.left() + rect.width() * 0.35, rect.top() + rect.height() * 0.72), rect.right_bottom());
    skyline(p, low, 77, mid, ORANGE.gamma_multiply(0.35 * k));
    palm(p, Pos2::new(rect.right() - rect.width() * 0.26, rect.bottom()), rect.height() * 0.78, -0.12, near);
    palm(p, Pos2::new(rect.right() - rect.width() * 0.05, rect.bottom()), rect.height() * 0.60, 0.10, near);
    palm(p, Pos2::new(rect.right() - rect.width() * 0.45, rect.bottom()), rect.height() * 0.42, 0.14, near);
    // Fade to the panel: left (behind the text) and bottom.
    let mut mesh = egui::Mesh::default();
    let mid = rect.left() + rect.width() * 0.62;
    for (x, c) in [(rect.left(), PANEL), (rect.left() + rect.width() * 0.40, PANEL), (mid, Color32::from_rgba_premultiplied(0x15, 0x0c, 0x26, 120)), (rect.right(), Color32::TRANSPARENT)] {
        mesh.colored_vertex(Pos2::new(x, rect.top()), c);
        mesh.colored_vertex(Pos2::new(x, rect.bottom()), c);
    }
    for i in 0..3u32 {
        let a = i * 2;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 2, a + 3);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// A step's badge: its number, lit when it is the next one, or a check when done.
pub fn step_badge(ui: &mut Ui, n: usize, done: bool, next: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
    let p = ui.painter();
    if done {
        p.rect_filled(rect, 8.0, GOOD.gamma_multiply(0.15));
        p.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, GOOD.gamma_multiply(0.6)), egui::StrokeKind::Inside);
        let c = rect.center();
        p.line_segment([c + Vec2::new(-7.0, 0.0), c + Vec2::new(-2.0, 5.0)], Stroke::new(2.5_f32, GOOD));
        p.line_segment([c + Vec2::new(-2.0, 5.0), c + Vec2::new(8.0, -6.0)], Stroke::new(2.5_f32, GOOD));
    } else if next {
        p.rect_filled(rect, 8.0, PINK);
        p.text(rect.center(), Align2::CENTER_CENTER, n.to_string(), bold(16.0), Color32::WHITE);
    } else {
        p.rect_filled(rect, 8.0, BG);
        p.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
        p.text(rect.center(), Align2::CENTER_CENTER, n.to_string(), bold(16.0), TEXT);
    }
}

/// An "i" in a circle.
pub fn info_icon(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
    ui.painter().circle_stroke(r.center(), 8.5, Stroke::new(1.5_f32, color));
    ui.painter().text(r.center() + Vec2::new(0.0, 0.5), Align2::CENTER_CENTER, "i", bold(12.0), color);
}

/// A button with a pink outline; true when clicked.
pub fn outline_button(ui: &mut Ui, label: &str) -> bool {
    let b = egui::Button::new(strong(label, 14.0, PINK))
        .fill(PINK.gamma_multiply(0.08))
        .stroke(Stroke::new(1.5_f32, PINK))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(0.0, 36.0));
    ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The fill of a card over the backdrop: the card's color, a little see-through.
pub fn glass() -> Color32 {
    Color32::from_rgba_unmultiplied(0x1f, 0x13, 0x38, 215)
}

/// An on/off switch; true when clicked.
pub fn switch(ui: &mut Ui, on: &mut bool) -> Response {
    let size = Vec2::new(46.0, 26.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let p = ui.painter();
    let off_fill = if resp.hovered() { Color32::from_rgb(0x3a, 0x26, 0x66) } else { CARD_HI };
    p.rect_filled(rect, 13.0, lerp(off_fill, PINK, t));
    p.rect_stroke(rect, 13.0, Stroke::new(1.0_f32, lerp(LINE, PINK, t)), egui::StrokeKind::Inside);
    let x = egui::lerp((rect.left() + 13.0)..=(rect.right() - 13.0), t);
    p.circle_filled(Pos2::new(x, rect.center().y), 9.5, Color32::WHITE);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Pills side by side, the chosen one lit; true when the value changed.
pub fn pills(ui: &mut Ui, choices: &[&str], value: &mut String, label: impl Fn(&str) -> String) -> bool {
    let mut changed = false;
    egui::Frame::default().fill(BG).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(3)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.horizontal(|ui| {
            for c in choices {
                let on = value.as_str() == *c;
                let galley = ui.painter().layout_no_wrap(label(c), semi(13.5), TEXT);
                let size = Vec2::new(galley.size().x + 22.0, 28.0);
                let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                let p = ui.painter();
                if on {
                    p.rect_filled(rect, 8.0, PINK);
                } else if resp.hovered() {
                    p.rect_filled(rect, 8.0, CARD_HI);
                }
                let color = if on { Color32::WHITE } else if resp.hovered() { TEXT } else { DIM };
                p.galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, color);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !on {
                    *value = (*c).to_owned();
                    changed = true;
                }
            }
        });
    });
    changed
}

/// A big call-to-action button with a pink to orange gradient and a glow; true when clicked.
pub fn big_button(ui: &mut Ui, label: &str, width: f32, height: f32, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let hover = enabled && resp.hovered();
    if enabled {
        // A soft pink glow under the button.
        for i in 1..=6 {
            let g = rect.expand(i as f32 * if hover { 2.2 } else { 1.6 }).translate(Vec2::new(0.0, 3.0));
            p.rect_filled(g, height / 2.6 + i as f32 * 2.0, Color32::from_rgba_unmultiplied(0xff, 0x3d, 0x9a, if hover { 14 } else { 9 }));
        }
    }
    let r = height / 2.6;
    if enabled {
        let (a, b) = if hover { (Color32::from_rgb(0xff, 0x55, 0xaa), Color32::from_rgb(0xff, 0x9c, 0x4a)) } else { (PINK, ORANGE) };
        rounded_gradient(p, rect, r, a, b);
    } else {
        p.rect_filled(rect, r, CARD_HI);
    }
    let color = if enabled { Color32::WHITE } else { DIM };
    p.text(rect.center(), Align2::CENTER_CENTER, label, bold(height * 0.36), color);
    enabled && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A rounded rectangle filled left to right from `a` to `b`: a fan from its center over its rounded outline.
pub fn rounded_gradient(p: &egui::Painter, rect: Rect, r: f32, a: Color32, b: Color32) {
    let at = |x: f32| {
        let t = ((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let m = |u: u8, v: u8| (u as f32 + (v as f32 - u as f32) * t).round() as u8;
        Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
    };
    let mut outline = Vec::new();
    let steps = 8;
    for (c, start) in [
        (Pos2::new(rect.right() - r, rect.top() + r), -90.0_f32),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0),
        (Pos2::new(rect.left() + r, rect.bottom() - r), 90.0),
        (Pos2::new(rect.left() + r, rect.top() + r), 180.0),
    ] {
        for i in 0..=steps {
            let ang = (start + 90.0 * i as f32 / steps as f32).to_radians();
            outline.push(c + Vec2::new(ang.cos(), ang.sin()) * r);
        }
    }
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), at(rect.center().x));
    for pt in &outline {
        mesh.colored_vertex(*pt, at(pt.x));
    }
    let n = outline.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// A small chip: a label on a tinted pill.
pub fn chip(ui: &mut Ui, label: &str, color: Color32) {
    egui::Frame::default()
        .fill(color.gamma_multiply(0.16))
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.55)))
        .corner_radius(CornerRadius::same(255))
        .inner_margin(Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.label(strong(label, 12.5, color));
        });
}

/// A number card: a small title over a big value.
pub fn stat(ui: &mut Ui, title: &str, value: &str, color: Color32, sub: &str) {
    egui::Frame::default()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(text(title, 12.5, DIM));
            ui.label(heading(value, 26.0, color));
            if !sub.is_empty() {
                ui.label(text(sub, 12.0, DIM));
            }
        });
}

/// A thin line across.
pub fn divider(ui: &mut Ui) {
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, LINE);
    ui.add_space(6.0);
}
