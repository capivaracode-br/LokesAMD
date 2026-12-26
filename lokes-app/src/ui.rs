//! The look: dark glass over the bay (cena.rs), one accent, the logo's pink, and two voices. Kanit, leaning as the logo
//! does, says the titles and the numbers; Windows' own Segoe UI says all the rest. And the widgets the pages share.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, Response,
    RichText, Sense, Shadow, Stroke, StrokeKind, TextureId, Ui, Vec2,
};
use std::sync::Arc;

/// Under everything, where the bay is not.
pub const PAGE: Color32 = Color32::from_rgb(0x0b, 0x08, 0x13);
/// A list that opens over a page.
pub const POPUP: Color32 = Color32::from_rgb(0x1d, 0x17, 0x2d);
/// Light and shade laid on whatever hour's colour is behind: a well, a panel, what can be pressed, the same under the
/// pointer, a line.
pub const WELL: Color32 = Color32::from_black_alpha(92);
pub const PANEL: Color32 = Color32::from_rgba_premultiplied(11, 11, 11, 11);
pub const RAISED: Color32 = Color32::from_rgba_premultiplied(25, 25, 25, 25);
pub const RAISED_HI: Color32 = Color32::from_rgba_premultiplied(44, 44, 44, 44);
pub const LINE: Color32 = Color32::from_rgba_premultiplied(20, 20, 20, 20);
pub const PINK: Color32 = Color32::from_rgb(0xff, 0x3d, 0x9a);
pub const TEXT: Color32 = Color32::from_rgb(0xf6, 0xf2, 0xff);
pub const DIM: Color32 = Color32::from_rgb(0xb9, 0xae, 0xce);
pub const GOOD: Color32 = Color32::from_rgb(0x4a, 0xde, 0x92);
pub const WARN: Color32 = Color32::from_rgb(0xff, 0xc1, 0x5c);
pub const BAD: Color32 = Color32::from_rgb(0xff, 0x6b, 0x7a);

/// The titles' and the numbers' family.
pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}

/// "Botão direito" of "botão direito".
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// The bold family, for the parts of a page.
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
    RichText::new(s).font(display(size)).color(color)
}

/// Kanit goes in the app (OFL, assets/Kanit-OFL.txt). Segoe UI comes from Windows' own fonts (Inter where it is not, as
/// on the Linux this is tested on), with egui's own fonts behind it for the symbols and emoji.
fn fonts(ctx: &egui::Context) {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let at = |name: &str| format!("{windir}\\Fonts\\{name}");
    let inter = |weight: &str| format!("/usr/share/fonts/opentype/inter/Inter-{weight}.otf");
    let roles = [
        ("regular", vec![at("segoeui.ttf"), inter("Regular")]),
        ("semi", vec![at("seguisb.ttf"), inter("SemiBold")]),
        ("bold", vec![at("segoeuib.ttf"), inter("Bold")]),
        ("symbols", vec![at("seguisym.ttf")]),
    ];
    let mut defs = FontDefinitions::default();
    let fallback: Vec<String> = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut loaded = vec!["display"];
    defs.font_data.insert("display".to_owned(), Arc::new(FontData::from_static(include_bytes!("../assets/Kanit-ExtraBoldItalic.ttf"))));
    for (role, paths) in roles {
        if let Some(bytes) = paths.iter().find_map(|p| std::fs::read(p).ok()) {
            defs.font_data.insert(role.to_owned(), Arc::new(FontData::from_owned(bytes)));
            loaded.push(role);
        }
    }
    let family = |main: &str| {
        let own = [main, "regular", "symbols"].into_iter().filter(|r| loaded.contains(r)).map(str::to_owned);
        own.chain(fallback.iter().cloned()).collect::<Vec<_>>()
    };
    defs.families.insert(FontFamily::Proportional, family("regular"));
    for name in ["semi", "bold", "display"] {
        defs.families.insert(FontFamily::Name(name.into()), family(name));
    }
    ctx.set_fonts(defs);
}

pub fn theme(ctx: &egui::Context) {
    fonts(ctx);
    // Dark on a light Windows too: the look below is for the theme in use.
    ctx.set_theme(egui::Theme::Dark);
    let mut v = egui::Visuals::dark();
    v.panel_fill = PAGE;
    v.window_fill = POPUP;
    v.extreme_bg_color = WELL;
    v.faint_bg_color = PANEL;
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = PINK;
    v.selection.bg_fill = PINK.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0_f32, PINK);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(12);
    v.popup_shadow = Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(150) };
    v.window_shadow = v.popup_shadow;
    v.window_stroke = Stroke::new(1.0_f32, RAISED_HI);
    let w = &mut v.widgets;
    for (state, fill, stroke) in
        [(&mut w.inactive, RAISED, Color32::TRANSPARENT), (&mut w.hovered, RAISED_HI, Color32::TRANSPARENT), (&mut w.active, RAISED_HI, PINK), (&mut w.open, RAISED_HI, Color32::TRANSPARENT)]
    {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0_f32, stroke);
        state.corner_radius = CornerRadius::same(10);
        state.fg_stroke = Stroke::new(1.5_f32, TEXT);
        state.expansion = 0.0;
    }
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    w.noninteractive.corner_radius = CornerRadius::same(10);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(10.0, 8.0);
        s.spacing.button_padding = Vec2::new(12.0, 7.0);
        s.spacing.interact_size.y = 34.0;
        s.spacing.scroll = egui::style::ScrollStyle { bar_width: 6.0, floating_allocated_width: 0.0, dormant_handle_opacity: 0.22, dormant_background_opacity: 0.0, active_background_opacity: 0.0, ..egui::style::ScrollStyle::floating() };
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(15.0));
        s.text_styles.insert(egui::TextStyle::Button, FontId::new(14.0, FontFamily::Name("semi".into())));
        s.text_styles.insert(egui::TextStyle::Small, FontId::proportional(13.0));
    });
}

/// A part of a page: its name, what it is in a line, and room under both.
pub fn section(ui: &mut Ui, name: &str, sub: &str) {
    ui.add_space(26.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(RichText::new(name).font(bold(18.0)).color(TEXT));
    if !sub.is_empty() {
        ui.add(egui::Label::new(text(sub, 13.5, DIM)).wrap());
    }
    ui.spacing_mut().item_spacing.y = 8.0;
    ui.add_space(8.0);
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

/// The bay's blurred copy (cena.rs), as the glass panels find it.
pub fn set_glass(ctx: &egui::Context, id: Option<TextureId>) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("glass"), id));
}

/// How much of the dark page is over the bay (0 to 1): the glass gets as dark with it.
pub fn set_veil(ctx: &egui::Context, k: f32) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("veil"), k));
}

/// Dark glass over the bay: what is behind it blurred, `dark` (0 to 1) of shade on it, and a light edge.
pub fn glass(p: &egui::Painter, rect: Rect, radius: u8, dark: f32) {
    let veil = p.ctx().data(|d| d.get_temp::<f32>(egui::Id::new("veil"))).unwrap_or(0.0);
    let dark = dark + (0.93 - dark).max(0.0) * veil;
    let shade = |a: f32| Color32::from_rgba_unmultiplied(0x0d, 0x08, 0x1a, (a.clamp(0.0, 1.0) * 255.0) as u8);
    let screen = p.ctx().screen_rect();
    match p.ctx().data(|d| d.get_temp::<Option<TextureId>>(egui::Id::new("glass"))).flatten().filter(|_| screen.is_positive()) {
        Some(id) => {
            let part = |q: Pos2| ((q - screen.min) / screen.size()).to_pos2();
            p.add(egui::epaint::RectShape::filled(rect, radius, Color32::WHITE).with_texture(id, Rect::from_min_max(part(rect.min), part(rect.max))));
            p.rect_filled(rect, radius, shade(dark));
        }
        None => {
            p.rect_filled(rect, radius, shade(dark.max(0.80)));
        }
    }
    if radius > 0 {
        p.rect_stroke(rect, radius, Stroke::new(1.0_f32, Color32::from_white_alpha(24)), StrokeKind::Inside);
    }
}

/// The mark of what the keyboard is on.
pub fn ring(p: &egui::Painter, rect: Rect, radius: f32, resp: &Response) {
    if resp.has_focus() {
        p.rect_stroke(rect.expand(3.0), radius + 3.0, Stroke::new(2.0_f32, TEXT), StrokeKind::Inside);
    }
}

/// The animations' clock, kept by [`crate::App`]: it stands still while the game runs or the window is behind another.
pub fn clock(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp(egui::Id::new("clock"))).unwrap_or(0.0)
}

pub fn set_clock(ctx: &egui::Context, t: f32) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("clock"), t));
}

/// The icons, drawn as lines so that they look the same on every Windows.
#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Play,
    Disk,
    Timer,
    Bolt,
    Scale,
    Gem,
    Reload,
    Close,
    Search,
    Sun,
    Moon,
    Check,
    Box,
    Copy,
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
    match icon {
        Icon::Play => {
            p.add(egui::Shape::convex_polygon(vec![at(-5.0, -7.5), at(8.0, 0.0), at(-5.0, 7.5)], color, Stroke::new(2.0 * k, color)));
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
        Icon::Search => {
            p.circle_stroke(at(-1.5, -1.5), 5.5 * k, st);
            line(&[(2.6, 2.6), (7.5, 7.5)]);
        }
        Icon::Sun => {
            p.circle_stroke(c, 4.0 * k, st);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                line(&[(a.cos() * 6.6, a.sin() * 6.6), (a.cos() * 9.0, a.sin() * 9.0)]);
            }
        }
        Icon::Moon => {
            // Two arcs that meet at their ends: the disc's edge, and the shadow's.
            let arc = |x: f32, r: f32, from: f32, to: f32| (0..=16).map(move |i| (from + (to - from) * i as f32 / 16.0).to_radians()).map(move |a| (x + a.cos() * r, a.sin() * r));
            let pts: Vec<(f32, f32)> = arc(0.0, 7.6, 50.0, 310.0).chain(arc(4.2, 5.86, 276.8, 83.2)).collect();
            shut(&pts);
        }
        Icon::Check => line(&[(-6.5, 0.5), (-2.0, 5.0), (6.5, -5.0)]),
        Icon::Box => {
            shut(&[(0.0, -8.5), (7.5, -4.5), (7.5, 4.5), (0.0, 8.5), (-7.5, 4.5), (-7.5, -4.5)]);
            line(&[(-7.5, -4.5), (0.0, -0.5), (7.5, -4.5)]);
            line(&[(0.0, -0.5), (0.0, 8.5)]);
        }
        Icon::Copy => {
            shut(&[(-3.0, -3.0), (7.5, -3.0), (7.5, 7.5), (-3.0, 7.5)]);
            line(&[(-5.5, 3.0), (-7.5, 3.0), (-7.5, -7.5), (3.0, -7.5), (3.0, -5.5)]);
        }
        Icon::Reload => {
            let arc: Vec<Pos2> = (0..=24).map(|i| (-20.0 + 300.0 * i as f32 / 24.0_f32).to_radians()).map(|a| at(a.cos() * 7.5, a.sin() * 7.5)).collect();
            p.add(egui::Shape::line(arc, st));
            line(&[(7.6, -8.6), (7.4, -2.8), (1.8, -3.2)]);
        }
    }
}

/// The app's one loud button; true when clicked.
pub fn main_button(ui: &mut Ui, ic: Option<Icon>, label: &str, size: Vec2, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let t = ui.ctx().animate_bool_responsive(resp.id, enabled && (resp.hovered() || resp.has_focus()));
    let p = ui.painter();
    let tall = size.y >= 46.0;
    let radius: u8 = if tall { 14 } else { 10 };
    let down = resp.is_pointer_button_down_on();
    let color = if enabled { Color32::WHITE } else { DIM };
    if enabled {
        let fill = if down { Color32::from_rgb(0xe0, 0x2b, 0x82) } else { lerp(PINK, Color32::from_rgb(0xff, 0x62, 0xae), t) };
        if tall {
            // It lights what is under it.
            let glow = Shadow { offset: [0, 6], blur: 34, spread: 0, color: PINK.gamma_multiply(0.30 + 0.30 * t) };
            p.add(glow.as_shape(rect, CornerRadius::same(radius)));
        }
        p.rect_filled(rect, radius, fill);
        p.rect_stroke(rect, radius, Stroke::new(1.0_f32, Color32::from_white_alpha(46)), StrokeKind::Inside);
    } else {
        p.rect_filled(rect, radius, RAISED);
    }
    ring(p, rect, f32::from(radius), &resp);
    let font = if tall { display(23.0) } else { bold(14.0) };
    let g = p.layout_no_wrap(label.to_owned(), font, color);
    let mark = if tall { 17.0 } else { 14.0 };
    let lead = if ic.is_some() { mark + if tall { 12.0 } else { 9.0 } } else { 0.0 };
    let x = rect.center().x - (g.size().x + lead) / 2.0;
    if let Some(ic) = ic {
        icon(p, ic, Pos2::new(x + mark / 2.0, rect.center().y), mark, color);
    }
    p.galley(Pos2::new(x + lead, rect.center().y - g.size().y / 2.0), g, color);
    enabled && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A quiet button: an icon and a word; true when clicked.
pub fn button(ui: &mut Ui, ic: Option<Icon>, label: &str) -> bool {
    let g = ui.painter().layout_no_wrap(label.to_owned(), semi(14.0), TEXT);
    let lead = if ic.is_some() { 23.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + lead + 30.0, 36.0), Sense::click());
    let t = ui.ctx().animate_bool_responsive(resp.id, resp.hovered() || resp.has_focus());
    let p = ui.painter();
    p.rect_filled(rect, 10.0, lerp(RAISED, RAISED_HI, t));
    ring(p, rect, 10.0, &resp);
    if let Some(ic) = ic {
        icon(p, ic, Pos2::new(rect.left() + 22.0, rect.center().y), 14.5, lerp(DIM, TEXT, t));
    }
    p.galley(Pos2::new(rect.left() + 15.0 + lead, rect.center().y - g.size().y / 2.0), g, TEXT);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A word to press, with nothing round it.
pub fn link(ui: &mut Ui, label: &str) -> bool {
    let g = ui.painter().layout_no_wrap(label.to_owned(), semi(13.5), DIM);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 12.0, 32.0), Sense::click());
    let color = if resp.hovered() || resp.has_focus() { TEXT } else { DIM };
    ui.painter().galley_with_override_text_color(rect.center() - g.size() / 2.0, g, color);
    ring(ui.painter(), rect.shrink(3.0), 6.0, &resp);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A step's badge: a check when done, its number lit when it is the next one.
pub fn badge(p: &egui::Painter, c: Pos2, n: usize, done: bool, next: bool) {
    if done {
        p.circle_filled(c, 13.0, GOOD.gamma_multiply(0.18));
        icon(p, Icon::Check, c, 14.0, GOOD);
    } else {
        p.circle_filled(c, 13.0, if next { PINK } else { RAISED });
        p.text(c, Align2::CENTER_CENTER, n.to_string(), bold(13.5), if next { Color32::WHITE } else { DIM });
    }
}

/// An "i" in a circle.
pub fn info_icon(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
    ui.painter().circle_stroke(r.center(), 8.5, Stroke::new(1.5_f32, color));
    ui.painter().text(r.center() + Vec2::new(0.0, 0.5), Align2::CENTER_CENTER, "i", bold(12.0), color);
}

/// An on/off switch; true when clicked.
pub fn switch(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(46.0, 26.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let p = ui.painter();
    p.rect_filled(rect, 13.0, lerp(if resp.hovered() { RAISED_HI } else { RAISED }, PINK, t));
    ring(p, rect, 13.0, &resp);
    let x = egui::lerp((rect.left() + 13.0)..=(rect.right() - 13.0), t);
    p.circle_filled(Pos2::new(x, rect.center().y), 9.5, lerp(DIM, Color32::WHITE, t));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Between two colours, whatever light and shade they are.
pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_premultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

/// How wide [`pills`] would be with these labels.
pub fn pills_width(ui: &Ui, labels: &[String]) -> f32 {
    labels.iter().map(|l| ui.painter().layout_no_wrap(l.clone(), semi(13.5), TEXT).size().x + PILL_PAD).sum::<f32>()
}

const PILL_PAD: f32 = 26.0;

/// Choices side by side in one well; the chosen one is lit (the light slides to it). True when the value changed.
pub fn pills(ui: &mut Ui, choices: &[&str], value: &mut String, label: impl Fn(&str) -> String) -> bool {
    let galleys: Vec<_> = choices.iter().map(|c| ui.painter().layout_no_wrap(label(c), semi(13.5), TEXT)).collect();
    let width = galleys.iter().map(|g| g.size().x + PILL_PAD).sum::<f32>();
    let (rect, whole) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, 11.0, WELL);
    let mut x = rect.left();
    let cells: Vec<Rect> = galleys
        .iter()
        .map(|g| {
            let r = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(g.size().x + PILL_PAD, rect.height()));
            x = r.right();
            r
        })
        .collect();
    let mut changed = false;
    if let Some(i) = choices.iter().position(|c| *c == value.as_str()) {
        let l = rect.left() + ui.ctx().animate_value_with_time(whole.id.with("l"), cells[i].left() - rect.left(), 0.14);
        let w = ui.ctx().animate_value_with_time(whole.id.with("w"), cells[i].width(), 0.14);
        let lit = Rect::from_min_size(Pos2::new(l, rect.top()), Vec2::new(w, rect.height())).shrink(3.0);
        p.rect_filled(lit, 8.5, Color32::from_white_alpha(222));
    }
    for (i, (c, galley)) in choices.iter().zip(galleys).enumerate() {
        let resp = ui.interact(cells[i], whole.id.with(i), Sense::click());
        let on = value.as_str() == *c;
        let color = if on { PAGE } else if resp.hovered() || resp.has_focus() { TEXT } else { DIM };
        ring(&p, cells[i].shrink(4.0), 7.0, &resp);
        p.galley_with_override_text_color(cells[i].center() - galley.size() / 2.0 - Vec2::new(0.0, 0.5), galley, color);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !on {
            *value = (*c).to_owned();
            changed = true;
        }
    }
    changed
}

/// Numbers side by side: each value, and what it is under it.
pub fn numbers(ui: &mut Ui, all: &[(&str, String, Color32)]) {
    let gap = 34.0;
    let laid: Vec<_> = all
        .iter()
        .map(|(name, value, color)| {
            let p = ui.painter();
            (p.layout_no_wrap(value.clone(), display(31.0), *color), p.layout_no_wrap((*name).to_owned(), FontId::proportional(13.0), DIM))
        })
        .collect();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 58.0), Sense::hover());
    let mut x = rect.left();
    for (value, name) in laid {
        let wide = value.size().x.max(name.size().x);
        // What does not fit is left out, not cut.
        if x + wide > rect.right() {
            break;
        }
        ui.painter().galley(Pos2::new(x, rect.top() + 38.0), name, DIM);
        ui.painter().galley(Pos2::new(x - 1.0, rect.top()), value, TEXT);
        x += wide + gap;
    }
}

/// `part` (0 to 1) of a thin bar in the accent.
pub fn progress(p: &egui::Painter, rect: Rect, part: f32) {
    let r = rect.height() / 2.0;
    p.rect_filled(rect, r, RAISED);
    let w = (rect.width() * part.clamp(0.0, 1.0)).max(rect.height());
    p.rect_filled(Rect::from_min_size(rect.min, Vec2::new(w, rect.height())), r, PINK);
}

/// `values` from left to right as a small line, `top` at its top.
pub fn spark(p: &egui::Painter, rect: Rect, values: &[f32], top: f32, color: Color32) {
    if values.len() < 2 {
        return;
    }
    let at = |i: usize| {
        let x = rect.left() + rect.width() * i as f32 / (values.len() - 1) as f32;
        Pos2::new(x, rect.bottom() - (values[i] / top.max(1.0)).clamp(0.0, 1.0) * rect.height())
    };
    let mut under = egui::Mesh::default();
    for i in 0..values.len() {
        let q = at(i);
        under.colored_vertex(q, color.gamma_multiply(0.30));
        under.colored_vertex(Pos2::new(q.x, rect.bottom()), Color32::TRANSPARENT);
        if i > 0 {
            let a = i as u32 * 2;
            under.add_triangle(a - 2, a - 1, a);
            under.add_triangle(a - 1, a, a + 1);
        }
    }
    p.add(egui::Shape::mesh(under));
    p.add(egui::Shape::line((0..values.len()).map(at).collect(), Stroke::new(1.6_f32, color)));
}

/// A thin line across, between two rows.
pub fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, LINE);
}
