//! The look: Windows' own Segoe UI over plain, almost black violet, thin lines instead of boxes, and one accent, the
//! logo's pink. The scenery (a beach city at sunset) is on Jogar alone. And the few widgets the pages share.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, Response,
    RichText, Sense, Shadow, Stroke, Ui, Vec2,
};
use std::sync::Arc;

/// The bars at the top and the foot, and the wells cut in a page.
pub const BG: Color32 = Color32::from_rgb(0x0a, 0x07, 0x10);
pub const PAGE: Color32 = Color32::from_rgb(0x10, 0x0c, 0x19);
/// What can be pressed, and the same under the pointer.
pub const RAISED: Color32 = Color32::from_rgb(0x22, 0x1a, 0x31);
pub const RAISED_HI: Color32 = Color32::from_rgb(0x32, 0x27, 0x48);
pub const LINE: Color32 = Color32::from_rgb(0x28, 0x20, 0x39);
pub const PINK: Color32 = Color32::from_rgb(0xff, 0x3d, 0x9a);
pub const TEXT: Color32 = Color32::from_rgb(0xf4, 0xf0, 0xfb);
pub const DIM: Color32 = Color32::from_rgb(0xa8, 0x9c, 0xbc);
pub const GOOD: Color32 = Color32::from_rgb(0x4a, 0xde, 0x92);
pub const WARN: Color32 = Color32::from_rgb(0xff, 0xc1, 0x5c);
pub const BAD: Color32 = Color32::from_rgb(0xff, 0x5c, 0x6c);
/// The scenery's own lights.
const ORANGE: Color32 = Color32::from_rgb(0xff, 0x8a, 0x3d);
const PURPLE: Color32 = Color32::from_rgb(0x8b, 0x5c, 0xff);
const CYAN: Color32 = Color32::from_rgb(0x2e, 0xe6, 0xff);

/// The bold family, for titles and numbers.
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// The heaviest family, for the pages' titles and the big numbers.
pub fn black(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("black".into()))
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
    RichText::new(s).font(black(size)).color(color)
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
        ("black", vec![at("seguibl.ttf"), at("segoeuib.ttf"), "/usr/share/fonts/opentype/inter/Inter-Black.otf".into()]),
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
    defs.families.insert(FontFamily::Name("black".into()), family("black"));
    ctx.set_fonts(defs);
}

pub fn theme(ctx: &egui::Context) {
    fonts(ctx);
    // Dark on a light Windows too: the look below is for the theme in use.
    ctx.set_theme(egui::Theme::Dark);
    let mut v = egui::Visuals::dark();
    v.panel_fill = PAGE;
    v.window_fill = RAISED;
    v.extreme_bg_color = BG;
    v.faint_bg_color = RAISED;
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = PINK;
    v.selection.bg_fill = PINK.gamma_multiply(0.30);
    v.selection.stroke = Stroke::new(1.0_f32, PINK);
    v.window_corner_radius = CornerRadius::same(10);
    v.popup_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(170) };
    v.window_shadow = v.popup_shadow;
    v.window_stroke = Stroke::new(1.0_f32, RAISED_HI);
    let w = &mut v.widgets;
    for (state, fill, stroke) in
        [(&mut w.inactive, RAISED, RAISED), (&mut w.hovered, RAISED_HI, RAISED_HI), (&mut w.active, RAISED_HI, PINK), (&mut w.open, RAISED_HI, RAISED_HI)]
    {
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
    ui.add_space(22.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(RichText::new(name).font(bold(18.0)).color(TEXT));
    if !sub.is_empty() {
        ui.add(egui::Label::new(text(sub, 13.0, DIM)).wrap());
    }
    ui.spacing_mut().item_spacing.y = 8.0;
    ui.add_space(6.0);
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

/// Jogar's background at time `t`: the city, slow lights and stars over it, the glitter, the palms in the wind, and a
/// shade on the left, where the text is. `gone` (0 to 1) of it is under the plain page of the others.
pub fn backdrop(p: &egui::Painter, rect: Rect, art: Option<&Scenery>, shift: Vec2, gone: f32, t: f32) {
    p.rect_filled(rect, 0.0, PAGE);
    // A minimized window has no size.
    let Some(art) = art.filter(|_| rect.is_positive() && gone < 1.0) else { return };
    // What is nearer slides farther.
    let uv = window_on(rect, shift, 0.006);
    p.image(art.city.id(), rect, uv, Color32::WHITE);
    aurora(p, rect, t, 0.55);
    stars(p, rect, t, 0.8);
    glitter(p, rect, uv, t);
    palms(p, rect, window_on(rect, shift, 0.009), &art.far, Color32::from_rgb(0x17, 0x08, 0x26), t + 4.0, 0.7);
    palms(p, rect, window_on(rect, shift, 0.013), &art.near, Color32::from_rgb(0x0a, 0x04, 0x12), t, 1.0);
    let shade = |a: f32| Color32::from_rgba_unmultiplied(PAGE.r(), PAGE.g(), PAGE.b(), (a.clamp(0.0, 1.0) * 255.0) as u8);
    let left = Rect::from_min_max(rect.min, Pos2::new(rect.left() + rect.width() * 0.78, rect.bottom()));
    hgradient(p, left, &[shade(0.94), shade(0.88), shade(0.62), shade(0.22), shade(0.0)]);
    p.rect_filled(rect, 0.0, shade(gone));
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
    let (fill, color) = if !enabled {
        (RAISED, DIM)
    } else if resp.is_pointer_button_down_on() {
        (Color32::from_rgb(0xe0, 0x2b, 0x82), Color32::WHITE)
    } else {
        (lerp(PINK, Color32::from_rgb(0xff, 0x62, 0xae), t), Color32::WHITE)
    };
    p.rect_filled(rect, 9.0, fill);
    let tall = size.y >= 46.0;
    let g = p.layout_no_wrap(label.to_owned(), bold(if tall { 17.5 } else { 14.0 }), color);
    let mark = if tall { 16.0 } else { 14.0 };
    let lead = if ic.is_some() { mark + 10.0 } else { 0.0 };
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
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + lead + 28.0, 36.0), Sense::click());
    let t = ui.ctx().animate_bool_responsive(resp.id, resp.hovered() || resp.has_focus());
    let p = ui.painter();
    p.rect_filled(rect, 8.0, lerp(RAISED, RAISED_HI, t));
    if let Some(ic) = ic {
        icon(p, ic, Pos2::new(rect.left() + 21.0, rect.center().y), 14.5, lerp(DIM, TEXT, t));
    }
    p.galley(Pos2::new(rect.left() + 14.0 + lead, rect.center().y - g.size().y / 2.0), g, TEXT);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A word to press, with nothing round it.
pub fn link(ui: &mut Ui, label: &str) -> bool {
    let g = ui.painter().layout_no_wrap(label.to_owned(), semi(13.5), DIM);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 12.0, 32.0), Sense::click());
    let color = if resp.hovered() || resp.has_focus() { TEXT } else { DIM };
    ui.painter().galley_with_override_text_color(rect.center() - g.size() / 2.0, g, color);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A step's badge: a check when done, its number lit when it is the next one.
pub fn badge(p: &egui::Painter, c: Pos2, n: usize, done: bool, next: bool) {
    if done {
        p.circle_filled(c, 13.0, GOOD.gamma_multiply(0.16));
        p.line(vec![c + Vec2::new(-4.8, 0.3), c + Vec2::new(-1.3, 3.8), c + Vec2::new(5.0, -3.5)], Stroke::new(2.2_f32, GOOD));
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
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(44.0, 24.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let p = ui.painter();
    p.rect_filled(rect, 12.0, lerp(if resp.hovered() { Color32::from_rgb(0x40, 0x33, 0x5a) } else { RAISED_HI }, PINK, t));
    let x = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), t);
    p.circle_filled(Pos2::new(x, rect.center().y), 8.5, lerp(DIM, Color32::WHITE, t));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// How wide [`pills`] would be with these labels.
pub fn pills_width(ui: &Ui, labels: &[String]) -> f32 {
    labels.iter().map(|l| ui.painter().layout_no_wrap(l.clone(), semi(13.5), TEXT).size().x + PILL_PAD).sum::<f32>()
}

const PILL_PAD: f32 = 26.0;

/// Choices side by side in one well; the chosen one is raised over a pink line (both slide to it). True when the value
/// changed.
pub fn pills(ui: &mut Ui, choices: &[&str], value: &mut String, label: impl Fn(&str) -> String) -> bool {
    let galleys: Vec<_> = choices.iter().map(|c| ui.painter().layout_no_wrap(label(c), semi(13.5), TEXT)).collect();
    let width = galleys.iter().map(|g| g.size().x + PILL_PAD).sum::<f32>();
    let (rect, whole) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, 8.0, BG);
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
        p.rect_filled(Rect::from_min_size(Pos2::new(l, rect.top()), Vec2::new(w, rect.height())), 8.0, RAISED_HI);
        p.rect_filled(Rect::from_min_size(Pos2::new(l + 13.0, rect.bottom() - 4.0), Vec2::new(w - 26.0, 2.0)), 1.0, PINK);
    }
    for (i, (c, galley)) in choices.iter().zip(galleys).enumerate() {
        let resp = ui.interact(cells[i], whole.id.with(i), Sense::click());
        let on = value.as_str() == *c;
        let color = if on { Color32::WHITE } else if resp.hovered() || resp.has_focus() { TEXT } else { DIM };
        p.galley_with_override_text_color(cells[i].center() - galley.size() / 2.0 - Vec2::new(0.0, 0.5), galley, color);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !on {
            *value = (*c).to_owned();
            changed = true;
        }
    }
    changed
}

/// One of a few things to choose, as a line of its own: `on` has the pink mark at its left. True when clicked.
pub fn choice(ui: &mut Ui, ic: Icon, name: &str, about: &str, tag: Option<&str>, on: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 62.0), Sense::click());
    let hover = ui.ctx().animate_bool_responsive(resp.id, resp.hovered() || resp.has_focus());
    let chosen = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, 0.16);
    let p = ui.painter();
    let lit = chosen.max(0.45 * hover);
    p.rect_filled(rect, 10.0, light(Color32::from_rgb(0xe6, 0xd8, 0xff), 0.085 * lit));
    let tall = 34.0 * chosen;
    p.rect_filled(Rect::from_center_size(Pos2::new(rect.left() + 1.5, rect.center().y), Vec2::new(3.0, tall)), 1.5, PINK);
    icon(p, ic, Pos2::new(rect.left() + 32.0, rect.center().y), 20.0, if on { PINK } else { lerp(DIM, TEXT, hover) });
    let g = p.layout_no_wrap(name.to_owned(), bold(17.0), TEXT);
    let at = Pos2::new(rect.left() + 60.0, rect.top() + 10.0);
    let end = g.size().x;
    p.galley_with_override_text_color(at, g, if on { Color32::WHITE } else { lerp(DIM, TEXT, 0.6 + 0.4 * hover) });
    if let Some(tag) = tag {
        p.text(at + Vec2::new(end + 12.0, 11.5), Align2::LEFT_CENTER, tag, semi(12.5), GOOD);
    }
    p.text(at + Vec2::new(0.0, 24.0), Align2::LEFT_TOP, about, FontId::proportional(13.5), DIM);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Big numbers side by side, a thin line between them: what each is, and its value.
pub fn numbers(ui: &mut Ui, all: &[(&str, String, Color32)]) {
    let gap = 44.0;
    let laid: Vec<_> = all
        .iter()
        .map(|(name, value, color)| {
            let p = ui.painter();
            (p.layout_no_wrap((*name).to_owned(), FontId::proportional(13.0), DIM), p.layout_no_wrap(value.clone(), black(30.0), *color))
        })
        .collect();
    let wide = |i: usize| laid[i].0.size().x.max(laid[i].1.size().x);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 58.0), Sense::hover());
    let mut x = rect.left();
    for (i, (name, value)) in laid.iter().enumerate() {
        // What does not fit is left out, not cut.
        if x + wide(i) > rect.right() {
            break;
        }
        if i > 0 {
            let at = x - gap / 2.0;
            ui.painter().line_segment([Pos2::new(at, rect.top() + 6.0), Pos2::new(at, rect.bottom() - 6.0)], Stroke::new(1.0_f32, RAISED_HI));
        }
        ui.painter().galley(Pos2::new(x, rect.top()), name.clone(), DIM);
        ui.painter().galley(Pos2::new(x, rect.top() + 19.0), value.clone(), TEXT);
        x += wide(i) + gap;
    }
}

/// `part` (0 to 1) of a thin bar in the accent.
pub fn progress(p: &egui::Painter, rect: Rect, part: f32) {
    let r = rect.height() / 2.0;
    p.rect_filled(rect, r, RAISED_HI);
    let w = (rect.width() * part.clamp(0.0, 1.0)).max(rect.height());
    p.rect_filled(Rect::from_min_size(rect.min, Vec2::new(w, rect.height())), r, PINK);
}

/// A thin line across, between two rows.
pub fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, LINE);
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
