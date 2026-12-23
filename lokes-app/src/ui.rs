//! The look: Windows' own Segoe UI, a beach city at sunset (purple, pink,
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
/// A control's edge, lighter than a card's.
pub const EDGE: Color32 = Color32::from_rgb(0x48, 0x32, 0x74);
pub const PINK: Color32 = Color32::from_rgb(0xff, 0x3d, 0x9a);
pub const ORANGE: Color32 = Color32::from_rgb(0xff, 0x8a, 0x3d);
pub const PURPLE: Color32 = Color32::from_rgb(0x8b, 0x5c, 0xff);
pub const CYAN: Color32 = Color32::from_rgb(0x2e, 0xe6, 0xff);
pub const TEXT: Color32 = Color32::from_rgb(0xf4, 0xee, 0xff);
pub const DIM: Color32 = Color32::from_rgb(0xb3, 0xa4, 0xd2);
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
    // Dark on a light Windows too: the look below is for the theme in use.
    ctx.set_theme(egui::Theme::Dark);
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
    let shown = egui::Frame::default()
        .fill(glass())
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(CornerRadius::same(14))
        .shadow(Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(70) })
        .inner_margin(Margin::symmetric(20, 18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
    // Light along the top edge, as on glass.
    let r = shown.response.rect;
    let line = Rect::from_min_size(r.min + Vec2::new(16.0, 0.0), Vec2::new(r.width() - 32.0, 1.0));
    hgradient(ui.painter(), line, &[Color32::TRANSPARENT, light(PINK, 0.55), light(CYAN, 0.35), Color32::TRANSPARENT]);
    shown.inner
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

/// `rect` filled left to right through `colors`.
pub fn hgradient(p: &egui::Painter, rect: Rect, colors: &[Color32]) {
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
    p.add(egui::Shape::mesh(mesh));
}

/// The scenery's pictures (drawn by arte/cenario.py): the city, and the shapes of the far and the near palms.
pub struct Scenery {
    city: egui::TextureHandle,
    far: egui::TextureHandle,
    near: egui::TextureHandle,
}

/// The scenery's pixels, and its horizon and sun in them.
const ART: Vec2 = Vec2::new(1920.0, 1200.0);
const HORIZON: f32 = 800.0;
const SUN_X: f32 = 1390.0;

pub fn scenery(ctx: &egui::Context) -> Option<Scenery> {
    let shape = |name: &str, bytes: &[u8]| {
        let img = image::load_from_memory(bytes).ok()?.to_luma8();
        let size = [img.width() as usize, img.height() as usize];
        let pixels = img.as_raw().iter().map(|&a| Color32::from_white_alpha(a)).collect();
        Some(ctx.load_texture(name, egui::ColorImage { size, pixels }, egui::TextureOptions::LINEAR))
    };
    let img = image::load_from_memory(include_bytes!("../assets/cenario.jpg")).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let city = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(Scenery {
        city: ctx.load_texture("cenario", city, egui::TextureOptions::LINEAR),
        far: shape("palmas-longe", include_bytes!("../assets/palmas-longe.png"))?,
        near: shape("palmas-perto", include_bytes!("../assets/palmas-perto.png"))?,
    })
}

/// The part of the scenery a window shows, slid by `shift` (-1 to 1 each way) times `depth`.
fn window_on(rect: Rect, shift: Vec2, depth: f32) -> Rect {
    // A little larger than the window, so that it has room to slide.
    let scale = (rect.width() / ART.x).max(rect.height() / ART.y) * 1.03;
    let (w, h) = (rect.width() / scale / ART.x, rect.height() / scale / ART.y);
    // The right edge (the sun and the palms) and the horizon stay in view at any window shape.
    let x = (1.0 - w) * 0.92 + shift.x * depth;
    let y = (1.0 - h) * 0.45 + shift.y * depth;
    Rect::from_min_size(Pos2::new(x.clamp(0.0, 1.0 - w), y.clamp(0.0, 1.0 - h)), Vec2::new(w, h))
}

/// How far the wind carries a palm's point at `at` (parts of the scenery) to the side, in its pixels: more the higher,
/// the whole palm slowly and its leaves faster.
fn wind(at: Pos2, t: f32, strength: f32) -> f32 {
    let height = (1.0 - at.y).clamp(0.0, 1.0);
    let trunk = (t * 0.55 + at.x * 3.0).sin() + 0.45 * (t * 0.93 + at.x * 5.0).sin();
    let leaves = (t * 2.1 + at.x * 38.0 + at.y * 17.0).sin();
    strength * height * height * (9.0 * trunk + 2.6 * leaves)
}

/// Palms of one color over `rect`, in the wind.
fn palms(p: &egui::Painter, rect: Rect, uv: Rect, tex: &egui::TextureHandle, color: Color32, t: f32, strength: f32) {
    let (nx, ny) = (36_u32, 24_u32);
    let mut mesh = egui::Mesh::with_texture(tex.id());
    for j in 0..=ny {
        for i in 0..=nx {
            let part = Vec2::new(i as f32 / nx as f32, j as f32 / ny as f32);
            let at = uv.min + uv.size() * part;
            let from = Pos2::new(at.x - wind(at, t, strength) / ART.x, at.y);
            mesh.vertices.push(egui::epaint::Vertex { pos: rect.min + rect.size() * part, uv: from, color });
        }
    }
    for j in 0..ny {
        for i in 0..nx {
            let a = j * (nx + 1) + i;
            mesh.add_triangle(a, a + 1, a + nx + 1);
            mesh.add_triangle(a + 1, a + nx + 1, a + nx + 2);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// The sun's glitter on the sea.
fn glitter(p: &egui::Painter, rect: Rect, uv: Rect, t: f32) {
    let to_screen = |x: f32, y: f32| rect.min + (Pos2::new(x / ART.x, y / ART.y) - uv.min) / uv.size() * rect.size();
    let scale = rect.width() / (uv.width() * ART.x);
    for n in 0..64_u32 {
        let part = |k: u32| (n.wrapping_mul(k).wrapping_add(k >> 2) % 997) as f32 / 997.0;
        let near = part(389).powf(1.4);
        let side = (part(743) - 0.5) + (part(211) - 0.5);
        let k = (t * (0.7 + 1.5 * part(617)) + n as f32 * 2.4).sin().max(0.0).powi(2);
        let at = to_screen(SUN_X + side * (90.0 + 420.0 * near) + 5.0 * (t * 0.8 + n as f32).sin(), HORIZON + 6.0 + near * 330.0);
        let half = Vec2::new(8.0 + 30.0 * near, 0.9 + 1.5 * near) * scale;
        let color = lerp(Color32::from_rgb(0xff, 0xc0, 0x7a), PINK, part(131));
        p.rect_filled(Rect::from_center_size(at, half * 2.0), half.y, light(color, 0.55 * k * (1.0 - 0.45 * near)));
    }
}

/// A plane that crosses the sky now and then, its lights blinking.
fn plane(p: &egui::Painter, rect: Rect, t: f32) {
    const EVERY: f32 = 48.0;
    const TAKES: f32 = 26.0;
    let go = (t + 30.0).rem_euclid(EVERY) / TAKES;
    if go >= 1.0 {
        return;
    }
    let at = rect.min + rect.size() * Vec2::new(1.02 - 0.92 * go, 0.20 - 0.09 * go);
    let blink = |speed: f32, turn: f32| (t * speed + turn).sin().max(0.0).powi(8);
    p.circle_filled(at, 1.1, light(Color32::WHITE, 0.7));
    p.circle_filled(at + Vec2::new(5.0, 1.0), 1.7, light(BAD, blink(4.0, 0.0)));
    p.circle_filled(at + Vec2::new(-3.0, 0.0), 2.6, light(Color32::WHITE, 0.9 * blink(4.0, 2.4)));
}

/// The window's background at time `t`: the city, the moving lights, the stars, the glitter, the palms in the wind,
/// then a shade that is `dim` strong all over and stronger still on the left, where the text is.
pub fn backdrop(p: &egui::Painter, rect: Rect, art: Option<&Scenery>, shift: Vec2, dim: f32, t: f32) {
    p.rect_filled(rect, 0.0, PANEL);
    // A minimized window has no size.
    let Some(art) = art.filter(|_| rect.is_positive()) else { return };
    // What is nearer slides farther.
    let uv = window_on(rect, shift, 0.006);
    p.image(art.city.id(), rect, uv, Color32::WHITE);
    aurora(p, rect, t, 0.9);
    stars(p, rect, t, 1.0);
    plane(p, rect, t);
    glitter(p, rect, uv, t);
    palms(p, rect, window_on(rect, shift, 0.009), &art.far, Color32::from_rgb(0x17, 0x08, 0x26), t + 4.0, 0.7);
    palms(p, rect, window_on(rect, shift, 0.013), &art.near, Color32::from_rgb(0x0a, 0x04, 0x12), t, 1.0);
    let shade = |a: f32| Color32::from_rgba_unmultiplied(0x0d, 0x07, 0x18, (a.clamp(0.0, 1.0) * 255.0) as u8);
    p.rect_filled(rect, 0.0, shade(dim));
    let left = Rect::from_min_max(rect.min, Pos2::new(rect.left() + rect.width() * 0.80, rect.bottom()));
    hgradient(p, left, &[shade(0.74), shade(0.58), shade(0.28), shade(0.0)]);
}

/// The points around a rounded rectangle, clockwise from its top right corner.
fn outline(rect: Rect, r: f32) -> Vec<Pos2> {
    let mut out = Vec::new();
    for (c, start) in [
        (Pos2::new(rect.right() - r, rect.top() + r), -90.0_f32),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0),
        (Pos2::new(rect.left() + r, rect.bottom() - r), 90.0),
        (Pos2::new(rect.left() + r, rect.top() + r), 180.0),
    ] {
        for i in 0..=8 {
            let ang = (start + 90.0 * i as f32 / 8.0).to_radians();
            out.push(c + Vec2::new(ang.cos(), ang.sin()) * r);
        }
    }
    out
}

/// A color of the app's gradient, pink to orange to purple and round again.
fn turning(at: f32) -> Color32 {
    let at = at.rem_euclid(1.0) * 3.0;
    let ring = [PINK, ORANGE, PURPLE, PINK];
    let i = (at as usize).min(2);
    lerp(ring[i], ring[i + 1], at - i as f32)
}

/// A line around `rect` whose colors run round it.
fn running_edge(p: &egui::Painter, rect: Rect, r: f32, width: f32, t: f32, strength: f32) {
    let points = outline(rect, r);
    let mut mesh = egui::Mesh::default();
    let n = points.len();
    for pt in &points {
        let away = *pt - rect.center();
        let color = turning(away.y.atan2(away.x) / std::f32::consts::TAU - t * 0.10).gamma_multiply(strength);
        let out = (*pt - pt.clamp(rect.min + Vec2::splat(r), rect.max - Vec2::splat(r))).normalized();
        for (d, c) in [(1.0, Color32::TRANSPARENT), (0.0, color), (-width, color), (-width - 1.0, Color32::TRANSPARENT)] {
            mesh.colored_vertex(*pt + out * d, c);
        }
    }
    for i in 0..n {
        let (a, b) = (4 * i as u32, 4 * ((i + 1) % n) as u32);
        for k in 0..3 {
            mesh.add_triangle(a + k, b + k, a + k + 1);
            mesh.add_triangle(b + k, a + k + 1, b + k + 1);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// A mode to choose, as a card: true when clicked. The chosen one has a line of moving colors round it.
pub fn mode_card(ui: &mut Ui, ic: Icon, name: &str, about: &str, tag: Option<&str>, size: Vec2, on: bool) -> bool {
    let (place, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover = ui.ctx().animate_bool_responsive(resp.id, resp.hovered() || resp.has_focus());
    let chosen = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, 0.22);
    let rect = place.translate(Vec2::new(0.0, -3.0 * hover.max(chosen * 0.6)));
    let p = ui.painter();
    let now = clock(ui.ctx());
    if chosen > 0.0 {
        let glow = Shadow { offset: [0, 5], blur: 26, spread: 0, color: PINK.gamma_multiply(chosen * (0.34 + 0.08 * (now * 1.6).sin())) };
        p.add(glow.as_shape(rect, CornerRadius::same(16)));
    }
    let fill = lerp(Color32::from_rgb(0x18, 0x0f, 0x2c), Color32::from_rgb(0x3a, 0x15, 0x48), chosen.max(0.35 * hover));
    p.rect_filled(rect, 16.0, Color32::from_rgba_unmultiplied(fill.r(), fill.g(), fill.b(), 226));
    p.rect_stroke(rect, 16.0, Stroke::new(1.0_f32, lerp(LINE, PURPLE, hover)), egui::StrokeKind::Inside);
    if chosen > 0.0 {
        running_edge(p, rect, 16.0, 1.8, now, chosen);
    }
    let badge = Rect::from_min_size(rect.min + Vec2::new(16.0, 15.0), Vec2::splat(36.0));
    if chosen > 0.0 {
        rounded_gradient(p, badge, 11.0, lerp(CARD_HI, PINK, chosen), lerp(CARD_HI, ORANGE, chosen));
    } else {
        p.rect_filled(badge, 11.0, CARD_HI);
    }
    icon(p, ic, badge.center(), 18.0, lerp(DIM, Color32::WHITE, chosen.max(hover)));
    if let Some(tag) = tag {
        let g = p.layout_no_wrap(tag.to_owned(), semi(11.0), GOOD);
        let r = Rect::from_min_size(Pos2::new(rect.right() - g.size().x - 28.0, rect.top() + 14.0), g.size() + Vec2::new(14.0, 7.0));
        p.rect_filled(r, r.height() / 2.0, GOOD.gamma_multiply(0.14));
        p.galley(r.center() - g.size() / 2.0, g, GOOD);
    }
    p.text(rect.min + Vec2::new(16.0, 62.0), Align2::LEFT_TOP, name, bold(17.5), Color32::WHITE);
    let g = p.layout(about.to_owned(), FontId::proportional(12.5), lerp(DIM, TEXT, 0.4 * chosen), rect.width() - 30.0);
    p.galley(rect.min + Vec2::new(16.0, 87.0), g, DIM);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A small line of glass with a mark and what is ready.
pub fn ready(ui: &mut Ui, label: &str) {
    let g = ui.painter().layout_no_wrap(label.to_owned(), semi(13.0), TEXT);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(g.size().x + 42.0, 36.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 11.0, glass());
    p.rect_stroke(rect, 11.0, Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
    let c = Pos2::new(rect.left() + 18.0, rect.center().y);
    p.circle_filled(c, 7.5, GOOD.gamma_multiply(0.20));
    p.line(vec![c + Vec2::new(-3.2, 0.2), c + Vec2::new(-0.9, 2.6), c + Vec2::new(3.4, -2.4)], Stroke::new(1.7_f32, GOOD));
    p.galley(Pos2::new(rect.left() + 31.0, rect.center().y - g.size().y / 2.0), g, TEXT);
}

/// A dial: `part` (0 to 1) of a ring filled in the app's colors, `value` in it over `unit`.
pub fn dial(p: &egui::Painter, c: Pos2, r: f32, part: f32, value: &str, unit: &str) {
    const FROM: f32 = 0.75 * std::f32::consts::PI;
    const SPAN: f32 = 1.5 * std::f32::consts::PI;
    let n = 60;
    let at = |i: usize| {
        let a = FROM + SPAN * i as f32 / n as f32;
        c + Vec2::new(a.cos(), a.sin()) * r
    };
    p.add(egui::Shape::line((0..=n).map(at).collect(), Stroke::new(6.0_f32, LINE)));
    let filled = ((part.clamp(0.0, 1.0) * n as f32).round() as usize).max(1);
    for i in 0..filled {
        let color = lerp(PINK, ORANGE, i as f32 / n as f32);
        p.line_segment([at(i), at(i + 1)], Stroke::new(6.0_f32, color));
    }
    for (i, color) in [(0, PINK), (filled, lerp(PINK, ORANGE, filled as f32 / n as f32))] {
        p.circle_filled(at(i), 3.0, color);
    }
    p.text(c - Vec2::new(0.0, 3.0), Align2::CENTER_CENTER, value, bold(22.0), Color32::WHITE);
    p.text(c + Vec2::new(0.0, 15.0), Align2::CENTER_CENTER, unit, FontId::proportional(11.0), DIM);
}

/// Values as a curve over a fill that fades down.
pub fn curve(p: &egui::Painter, points: &[Pos2], bottom: f32) {
    if points.len() < 2 {
        return;
    }
    let top = points.iter().map(|q| q.y).fold(f32::MAX, f32::min);
    let mut mesh = egui::Mesh::default();
    for q in points {
        let k = 0.42 * ((bottom - q.y) / (bottom - top).max(1.0)).clamp(0.15, 1.0);
        mesh.colored_vertex(*q, PINK.gamma_multiply(k));
        mesh.colored_vertex(Pos2::new(q.x, bottom), Color32::TRANSPARENT);
    }
    for i in 0..points.len() as u32 - 1 {
        let a = 2 * i;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 2, a + 3);
    }
    p.add(egui::Shape::mesh(mesh));
    p.add(egui::Shape::line(points.to_vec(), Stroke::new(2.0_f32, PINK)));
}

/// Light added over what is there (a premultiplied color with no alpha).
fn light(c: Color32, k: f32) -> Color32 {
    let m = |v: u8| (f32::from(v) * k.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_premultiplied(m(c.r()), m(c.g()), m(c.b()), 0)
}

/// One soft light of [`aurora`]: its color and strength, its place and size as parts of the window, how far it
/// drifts, and how fast (radians a second).
struct Glow(Color32, f32, [f32; 2], [f32; 2], [f32; 2], [f32; 2]);

const GLOWS: [Glow; 5] = [
    Glow(PINK, 0.34, [0.30, 0.10], [0.34, 0.42], [0.22, 0.12], [0.31, 0.23]),
    Glow(PURPLE, 0.42, [0.62, 0.30], [0.40, 0.50], [0.26, 0.20], [0.23, 0.37]),
    Glow(CYAN, 0.20, [0.45, 0.85], [0.36, 0.34], [0.34, 0.12], [0.27, 0.19]),
    Glow(ORANGE, 0.20, [0.90, 0.60], [0.28, 0.36], [0.12, 0.24], [0.17, 0.29]),
    Glow(PINK, 0.26, [0.08, 0.88], [0.32, 0.38], [0.14, 0.16], [0.21, 0.33]),
];

/// The color the glows add at `at` (parts of the window) at time `t`.
fn glow_at(at: [f32; 2], t: f32, strength: f32) -> Color32 {
    let mut sum = [0.0_f32; 3];
    for (i, Glow(c, k, place, size, drift, speed)) in GLOWS.iter().enumerate() {
        let turn = i as f32 * 1.9;
        let x = (at[0] - place[0] - drift[0] * (t * speed[0] + turn).sin()) / size[0];
        let y = (at[1] - place[1] - drift[1] * (t * speed[1] + turn * 1.7).cos()) / size[1];
        let breath = 0.82 + 0.18 * (t * 0.45 + turn).sin();
        let k = k * strength * breath * (-(x * x + y * y) * 1.6).exp();
        for (s, v) in sum.iter_mut().zip([c.r(), c.g(), c.b()]) {
            *s += f32::from(v) * k;
        }
    }
    let [r, g, b] = sum.map(|v| v.min(255.0).round() as u8);
    Color32::from_rgba_premultiplied(r, g, b, 0)
}

/// Slow colored lights over the scenery at time `t`: a coarse grid the card blends between.
fn aurora(p: &egui::Painter, rect: Rect, t: f32, strength: f32) {
    if !rect.is_positive() {
        return;
    }
    let (nx, ny) = (28_u32, 18_u32);
    let mut mesh = egui::Mesh::default();
    for j in 0..=ny {
        for i in 0..=nx {
            let at = [i as f32 / nx as f32, j as f32 / ny as f32];
            mesh.colored_vertex(rect.min + rect.size() * Vec2::new(at[0], at[1]), glow_at(at, t, strength));
        }
    }
    for j in 0..ny {
        for i in 0..nx {
            let a = j * (nx + 1) + i;
            mesh.add_triangle(a, a + 1, a + nx + 1);
            mesh.add_triangle(a + 1, a + nx + 1, a + nx + 2);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Stars that twinkle in the sky left of the palms, and a shooting one now and then.
fn stars(p: &egui::Painter, rect: Rect, t: f32, strength: f32) {
    if !rect.is_positive() {
        return;
    }
    let sky = Rect::from_min_max(rect.min + rect.size() * Vec2::new(0.19, 0.01), rect.min + rect.size() * Vec2::new(0.68, 0.40));
    let part = |n: u32, k: u32| (n.wrapping_mul(k).wrapping_add(k >> 3) % 9973) as f32 / 9973.0;
    for n in 1..=46_u32 {
        let at = sky.min + sky.size() * Vec2::new(part(n, 7_919), part(n, 104_729));
        let k = (0.5 + 0.5 * (t * (0.6 + 1.6 * part(n, 3_571)) + n as f32).sin()).powi(3) * strength;
        p.circle_filled(at, 0.8 + 0.9 * part(n, 15_485), light(Color32::WHITE, 0.85 * k));
    }
    const EVERY: f32 = 11.0;
    let (turn, age) = ((t / EVERY).floor() as u32, t.rem_euclid(EVERY));
    if turn > 0 && age < 0.9 {
        let go = age / 0.9;
        let from = sky.min + sky.size() * Vec2::new(0.10 + 0.55 * part(turn, 6_007), 0.05 + 0.30 * part(turn, 2_741));
        let way = Vec2::new(0.93, 0.36);
        let head = from + way * (rect.width() * 0.26 * go);
        let k = (go * std::f32::consts::PI).sin() * strength;
        let side = Vec2::new(-way.y, way.x) * 1.2;
        let mut tail = egui::Mesh::default();
        tail.colored_vertex(head + side, light(Color32::WHITE, 0.9 * k));
        tail.colored_vertex(head - side, light(Color32::WHITE, 0.9 * k));
        tail.colored_vertex(head - way * 110.0, light(PINK, 0.0));
        tail.add_triangle(0, 1, 2);
        p.add(egui::Shape::mesh(tail));
        p.circle_filled(head, 1.6, light(Color32::WHITE, k));
    }
}

/// The animations' clock, kept by [`crate::App`]: it stands still while the game runs or the window is behind another.
pub fn clock(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp(egui::Id::new("clock"))).unwrap_or(0.0)
}

pub fn set_clock(ctx: &egui::Context, t: f32) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("clock"), t));
}

/// A band of light that crosses `rect` from left to right every few seconds, within its round corners.
fn sheen(p: &egui::Painter, rect: Rect, r: f32, t: f32) {
    const EVERY: f32 = 4.5;
    let go = t.rem_euclid(EVERY) / 1.1;
    if go >= 1.0 {
        return;
    }
    let (half, lean) = (rect.height() * 0.55, rect.height() * 0.35);
    let (left, right) = (rect.left() + r, rect.right() - r);
    let x = left - half + (right - left + 2.0 * half) * go;
    let k = 0.42 * (go * std::f32::consts::PI).sin();
    let mut mesh = egui::Mesh::default();
    for (dx, k) in [(-half, 0.0), (0.0, k), (half, 0.0)] {
        mesh.colored_vertex(Pos2::new(x + dx + lean, rect.top()), light(Color32::WHITE, k));
        mesh.colored_vertex(Pos2::new(x + dx - lean, rect.bottom()), light(Color32::WHITE, k));
    }
    for a in [0, 2] {
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 2, a + 3);
    }
    let inside = Rect::from_min_max(Pos2::new(left, rect.top()), Pos2::new(right, rect.bottom()));
    p.with_clip_rect(inside.intersect(p.clip_rect())).add(egui::Shape::mesh(mesh));
}

/// The icons, drawn as lines so that they look the same on every Windows.
#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Play,
    Sliders,
    Disk,
    Timer,
    Chart,
    Folder,
    Console,
    Chip,
    Bolt,
    Scale,
    Gem,
    Reload,
    Close,
}

/// `icon` in a square `s` wide around `c`.
pub fn icon(p: &egui::Painter, icon: Icon, c: Pos2, s: f32, color: Color32) {
    let k = s / 20.0;
    let at = |x: f32, y: f32| c + Vec2::new(x, y) * k;
    let st = Stroke::new((1.7 * k).max(1.2), color);
    let line = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::line(pts.iter().map(|(x, y)| at(*x, *y)).collect(), st));
    };
    let shut = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::closed_line(pts.iter().map(|(x, y)| at(*x, *y)).collect(), st));
    };
    let boxed = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        p.rect_stroke(Rect::from_min_max(at(x0, y0), at(x1, y1)), r * k, st, egui::StrokeKind::Middle);
    };
    match icon {
        Icon::Play => {
            p.add(egui::Shape::convex_polygon(vec![at(-5.0, -7.5), at(8.0, 0.0), at(-5.0, 7.5)], color, Stroke::new(2.0 * k, color)));
        }
        Icon::Sliders => {
            for (y, x) in [(-6.0, 3.0), (0.0, -4.0), (6.0, 1.0)] {
                line(&[(-8.0, y), (x - 2.4, y)]);
                line(&[(x + 2.4, y), (8.0, y)]);
                p.circle_stroke(at(x, y), 2.4 * k, st);
            }
        }
        Icon::Disk => {
            shut(&[(-7.5, -7.5), (4.0, -7.5), (7.5, -4.0), (7.5, 7.5), (-7.5, 7.5)]);
            line(&[(-3.5, -7.5), (-3.5, -3.0), (2.5, -3.0), (2.5, -7.5)]);
            line(&[(-4.0, 7.5), (-4.0, 1.5), (4.0, 1.5), (4.0, 7.5)]);
        }
        Icon::Timer => {
            p.circle_stroke(at(0.0, 1.5), 7.0 * k, st);
            line(&[(0.0, 1.5), (0.0, -2.5)]);
            line(&[(-2.5, -8.5), (2.5, -8.5)]);
            line(&[(5.6, -5.4), (7.2, -7.0)]);
        }
        Icon::Chart => {
            line(&[(-8.0, -8.0), (-8.0, 8.0), (8.0, 8.0)]);
            line(&[(-4.5, 3.0), (-1.0, -1.5), (2.0, 1.0), (7.0, -5.5)]);
        }
        Icon::Folder => shut(&[(-8.0, -6.0), (-2.5, -6.0), (-0.5, -3.5), (8.0, -3.5), (8.0, 6.5), (-8.0, 6.5)]),
        Icon::Console => {
            boxed(-8.0, -5.5, 8.0, 5.5, 5.0);
            line(&[(-5.5, 0.0), (-1.5, 0.0)]);
            line(&[(-3.5, -2.0), (-3.5, 2.0)]);
            p.circle_filled(at(2.7, 1.2), 1.3 * k, color);
            p.circle_filled(at(5.2, -1.2), 1.3 * k, color);
        }
        Icon::Chip => {
            boxed(-5.5, -5.5, 5.5, 5.5, 1.5);
            boxed(-2.0, -2.0, 2.0, 2.0, 0.5);
            for v in [-3.0, 0.0, 3.0] {
                line(&[(v, -8.5), (v, -5.5)]);
                line(&[(v, 5.5), (v, 8.5)]);
                line(&[(-8.5, v), (-5.5, v)]);
                line(&[(5.5, v), (8.5, v)]);
            }
        }
        Icon::Bolt => shut(&[(1.5, -8.5), (-5.5, 1.5), (-0.5, 1.5), (-1.5, 8.5), (5.5, -2.0), (0.5, -2.0)]),
        Icon::Scale => {
            line(&[(0.0, -8.0), (0.0, 7.5)]);
            line(&[(-4.0, 7.5), (4.0, 7.5)]);
            line(&[(-6.5, -5.5), (6.5, -5.5)]);
            shut(&[(-6.5, -5.5), (-9.0, 1.0), (-4.0, 1.0)]);
            shut(&[(6.5, -5.5), (4.0, 1.0), (9.0, 1.0)]);
        }
        Icon::Gem => {
            shut(&[(-4.5, -7.0), (4.5, -7.0), (8.5, -2.0), (0.0, 8.0), (-8.5, -2.0)]);
            line(&[(-8.5, -2.0), (8.5, -2.0)]);
            line(&[(-3.0, -2.0), (0.0, 8.0), (3.0, -2.0)]);
        }
        Icon::Close => {
            line(&[(-6.0, -6.0), (6.0, 6.0)]);
            line(&[(6.0, -6.0), (-6.0, 6.0)]);
        }
        Icon::Reload => {
            let arc: Vec<Pos2> = (0..=24).map(|i| (-20.0 + 300.0 * i as f32 / 24.0_f32).to_radians()).map(|a| at(a.cos() * 7.5, a.sin() * 7.5)).collect();
            p.add(egui::Shape::line(arc, st));
            line(&[(7.6, -8.6), (7.4, -2.8), (1.8, -3.2)]);
        }
    }
}

/// A quiet button: an icon and a word on dark glass; true when clicked.
pub fn quiet_button(ui: &mut Ui, ic: Option<Icon>, label: &str) -> bool {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), semi(14.0), TEXT);
    let lead = if ic.is_some() { 24.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + lead + 28.0, 36.0), Sense::click());
    let t = ui.ctx().animate_bool_responsive(resp.id, resp.hovered() || resp.has_focus());
    let p = ui.painter();
    p.rect_filled(rect, 9.0, lerp(CARD_HI, Color32::from_rgb(0x43, 0x2c, 0x75), t));
    p.rect_stroke(rect, 9.0, Stroke::new(1.0_f32, lerp(EDGE, PURPLE, t)), egui::StrokeKind::Inside);
    if let Some(ic) = ic {
        icon(p, ic, Pos2::new(rect.left() + 22.0, rect.center().y), 15.0, lerp(DIM, TEXT, t));
    }
    p.galley(Pos2::new(rect.left() + 14.0 + lead, rect.center().y - galley.size().y / 2.0), galley, TEXT);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A step's badge: its icon, lit when it is the next one, with a check on its corner when done.
pub fn step_badge(p: &egui::Painter, rect: Rect, ic: Icon, done: bool, next: bool) {
    if next {
        rounded_gradient(p, rect, 11.0, PINK, ORANGE);
    } else {
        p.rect_filled(rect, 11.0, CARD_HI);
        p.rect_stroke(rect, 11.0, Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
    }
    icon(p, ic, rect.center(), 19.0, if next { Color32::WHITE } else { TEXT });
    if done {
        let c = rect.right_bottom() - Vec2::splat(4.0);
        p.circle_filled(c, 9.5, BG);
        p.circle_filled(c, 7.5, GOOD);
        let tick = vec![c + Vec2::new(-3.2, 0.2), c + Vec2::new(-0.8, 2.6), c + Vec2::new(3.4, -2.4)];
        p.add(egui::Shape::line(tick, Stroke::new(1.8_f32, BG)));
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
    Color32::from_rgba_unmultiplied(0x18, 0x0e, 0x2d, 222)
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

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// How wide [`pills`] would be with these labels.
pub fn pills_width(ui: &Ui, labels: &[String]) -> f32 {
    labels.iter().map(|l| ui.painter().layout_no_wrap(l.clone(), semi(13.5), TEXT).size().x + PILL_PAD).sum::<f32>() + 6.0
}

const PILL_PAD: f32 = 24.0;

/// Pills side by side, the chosen one lit (the light slides to it); true when the value changed.
pub fn pills(ui: &mut Ui, choices: &[&str], value: &mut String, label: impl Fn(&str) -> String) -> bool {
    let galleys: Vec<_> = choices.iter().map(|c| ui.painter().layout_no_wrap(label(c), semi(13.5), TEXT)).collect();
    let width = galleys.iter().map(|g| g.size().x + PILL_PAD).sum::<f32>() + 6.0;
    let (rect, whole) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, 11.0, BG.gamma_multiply(0.85));
    p.rect_stroke(rect, 11.0, Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
    let mut x = rect.left() + 3.0;
    let cells: Vec<Rect> = galleys
        .iter()
        .map(|g| {
            let r = Rect::from_min_size(Pos2::new(x, rect.top() + 3.0), Vec2::new(g.size().x + PILL_PAD, 30.0));
            x = r.right();
            r
        })
        .collect();
    let mut changed = false;
    if let Some(i) = choices.iter().position(|c| *c == value.as_str()) {
        let l = ui.ctx().animate_value_with_time(whole.id.with("l"), cells[i].left() - rect.left(), 0.14);
        let w = ui.ctx().animate_value_with_time(whole.id.with("w"), cells[i].width(), 0.14);
        p.rect_filled(Rect::from_min_size(Pos2::new(rect.left() + l, cells[i].top()), Vec2::new(w, 30.0)), 9.0, PINK);
    }
    for (i, (c, galley)) in choices.iter().zip(galleys).enumerate() {
        let resp = ui.interact(cells[i], whole.id.with(i), Sense::click());
        let on = value.as_str() == *c;
        let color = if on { Color32::WHITE } else if resp.hovered() || resp.has_focus() { TEXT } else { DIM };
        p.galley_with_override_text_color(cells[i].center() - galley.size() / 2.0, galley, color);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !on {
            *value = (*c).to_owned();
            changed = true;
        }
    }
    changed
}

/// A big call-to-action button with a pink to orange gradient and a soft shadow of its color; true when clicked.
pub fn big_button(ui: &mut Ui, ic: Option<Icon>, label: &str, size: Vec2, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let t = ui.ctx().animate_bool_responsive(resp.id, enabled && (resp.hovered() || resp.has_focus()));
    let p = ui.painter();
    let r = (size.y * 0.27).min(16.0);
    // The page's main button breathes and catches the light.
    let (tall, now) = (size.y >= 50.0, clock(ui.ctx()));
    if enabled {
        let blur = (size.y * 0.55) as u8;
        let glow = Shadow { offset: [0, (size.y * 0.12) as i8], blur, spread: 0, color: PINK.gamma_multiply(0.32 + 0.28 * t + if tall { 0.12 * (now * 1.6).sin() } else { 0.0 }) };
        p.add(glow.as_shape(rect, CornerRadius::same(r as u8)));
        let press = if resp.is_pointer_button_down_on() { 0.88 } else { 1.0 };
        let a = lerp(PINK, Color32::from_rgb(0xff, 0x5c, 0xac), t).gamma_multiply(press);
        let b = lerp(ORANGE, Color32::from_rgb(0xff, 0xa2, 0x55), t).gamma_multiply(press);
        rounded_gradient(p, rect, r, a.to_opaque(), b.to_opaque());
        if tall {
            sheen(p, rect, r, now);
        }
    } else {
        p.rect_filled(rect, r, CARD_HI.gamma_multiply(0.9));
        p.rect_stroke(rect, r, Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
    }
    let color = if enabled { Color32::WHITE } else { DIM };
    let galley = p.layout_no_wrap(label.to_owned(), bold((size.y * 0.36).max(14.5)), color);
    let mark = size.y * 0.36;
    let lead = if ic.is_some() { mark + size.y * 0.20 } else { 0.0 };
    let x = rect.center().x - (galley.size().x + lead) / 2.0;
    if let Some(ic) = ic {
        icon(p, ic, Pos2::new(x + mark / 2.0, rect.center().y), mark, color);
    }
    p.galley(Pos2::new(x + lead, rect.center().y - galley.size().y / 2.0), galley, color);
    enabled && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A rounded rectangle filled left to right from `a` to `b`: a fan from its center over its rounded outline.
pub fn rounded_gradient(p: &egui::Painter, rect: Rect, r: f32, a: Color32, b: Color32) {
    let at = |x: f32| {
        let t = ((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let m = |u: u8, v: u8| (u as f32 + (v as f32 - u as f32) * t).round() as u8;
        Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
    };
    let outline = outline(rect, r);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), at(rect.center().x));
    for pt in &outline {
        mesh.colored_vertex(*pt, at(pt.x));
    }
    let n = outline.len() as u32;
    // A last ring, one pixel out and clear, softens the edge.
    for pt in &outline {
        let out = (*pt - pt.clamp(rect.min + Vec2::splat(r), rect.max - Vec2::splat(r))).normalized();
        mesh.colored_vertex(*pt + out, Color32::TRANSPARENT);
    }
    for i in 0..n {
        let j = (i + 1) % n;
        mesh.add_triangle(0, 1 + i, 1 + j);
        mesh.add_triangle(1 + i, 1 + n + i, 1 + j);
        mesh.add_triangle(1 + j, 1 + n + i, 1 + n + j);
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
pub fn stat(ui: &mut Ui, title: &str, value: &str, color: Color32) {
    egui::Frame::default()
        .fill(glass())
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(16, 13))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add(egui::Label::new(text(title, 12.5, DIM)).truncate());
            ui.label(heading(value, 27.0, color));
        });
}

/// A thin line across.
pub fn divider(ui: &mut Ui) {
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, LINE);
    ui.add_space(6.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glows_move_and_never_hide_the_text() {
        let mut seen = std::collections::HashSet::new();
        for step in 0..600 {
            let t = step as f32 * 0.5;
            for (i, j) in (0..9).flat_map(|i| (0..9).map(move |j| (i, j))) {
                let c = glow_at([i as f32 / 8.0, j as f32 / 8.0], t, 1.0);
                assert_eq!(c.a(), 0, "light added, nothing covered");
                // Rec. 709 weights: well under the text's own light.
                let y = 0.2126 * f32::from(c.r()) + 0.7152 * f32::from(c.g()) + 0.0722 * f32::from(c.b());
                assert!(y < 110.0, "{y} at {i},{j}, {t} s");
                if (i, j) == (4, 4) {
                    seen.insert(c.to_array());
                }
            }
        }
        assert!(seen.len() > 100);
    }

    #[test]
    fn the_wind_moves_the_leaves_and_not_the_roots() {
        for step in 0..400 {
            let t = step as f32 * 0.25;
            assert_eq!(wind(Pos2::new(0.8, 1.0), t, 1.0), 0.0);
            assert!(wind(Pos2::new(0.8, 0.2), t, 1.0).abs() < 12.0);
        }
        assert_ne!(wind(Pos2::new(0.8, 0.2), 0.0, 1.0), wind(Pos2::new(0.8, 0.2), 1.0, 1.0));
    }

    #[test]
    fn the_view_stays_on_the_scenery() {
        for size in [Vec2::new(900.0, 620.0), Vec2::new(1920.0, 1080.0), Vec2::new(3440.0, 1000.0), Vec2::new(900.0, 1600.0)] {
            for shift in [Vec2::splat(-1.0), Vec2::ZERO, Vec2::splat(1.0)] {
                let uv = window_on(Rect::from_min_size(Pos2::ZERO, size), shift, 0.013);
                assert!(uv.min.x >= 0.0 && uv.min.y >= 0.0 && uv.max.x <= 1.0001 && uv.max.y <= 1.0001, "{size} {shift}: {uv}");
            }
        }
    }
}
