//! Small drawings of what an option does, beside it on Opções: they follow the value it has, and take their numbers from
//! the last game where there was one.

use crate::ui::*;
use eframe::egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sketch {
    /// Two cars at the same speed: the title's frames, and what is seen.
    Motion,
    /// The picture the card draws, inside the one on the screen.
    Points,
    /// A small picture with its flat parts painted two by two.
    Shading,
    /// The card's memory, and how much of it the last game used.
    Memory,
    /// The processor's threads, and those that work.
    Threads,
}

/// What a sketch draws with.
pub struct Facts<'a> {
    /// The option explained.
    pub key: &'a str,
    pub value: &'a dyn Fn(&str) -> String,
    /// The real frame rate of the last game.
    pub fps: Option<f64>,
    /// The most of the card's memory it used, and its budget, MB.
    pub memory: Option<(u32, u32)>,
    pub vram_mb: u64,
    pub threads: usize,
    /// The screen's points.
    pub screen: (f32, f32),
    pub t: f32,
}

pub fn of(key: &str) -> Option<Sketch> {
    Some(match key {
        "frame_generation" | "frame_generator" | "ritmo" => Sketch::Motion,
        "upscaler_mode" | "resolucao_dinamica" => Sketch::Points,
        "vrs" | "turbo" => Sketch::Shading,
        "texture_detail" | "stream_budget" | "kept_mips_mb" | "stream_loan" => Sketch::Memory,
        "async_compute" | "pipeline_workers" => Sketch::Threads,
        _ => return None,
    })
}

impl Sketch {
    /// Whether it moves.
    pub fn moves(self) -> bool {
        self == Sketch::Motion
    }

    pub fn height(self) -> f32 {
        match self {
            Sketch::Motion => 128.0,
            Sketch::Points | Sketch::Shading => 150.0,
            Sketch::Memory => 74.0,
            Sketch::Threads => 84.0,
        }
    }

    pub fn draw(self, p: &Painter, rect: Rect, f: &Facts) {
        match self {
            Sketch::Motion => motion(p, rect, f),
            Sketch::Points => points(p, rect, f),
            Sketch::Shading => shading(p, rect, f),
            Sketch::Memory => memory(p, rect, f),
            Sketch::Threads => threads(p, rect, f),
        }
    }
}

fn small(p: &Painter, at: Pos2, align: Align2, s: &str, color: Color32) -> Rect {
    p.text(at, align, s, FontId::proportional(12.5), color)
}

/// How many pictures are seen for each of the title's.
fn times(value: &str) -> u32 {
    match value {
        "off" => 1,
        v => v.trim_end_matches('x').parse().unwrap_or(2),
    }
}

/// The time the picture seen at `t` is of: `real` frames a second, `times` pictures for each, at even steps or all in the
/// first part of the frame.
fn seen(t: f32, real: f32, times: u32, even: bool) -> f32 {
    let frame = (t * real).floor();
    let part = (t * real).fract() * times as f32;
    let step = if even { part.floor() } else { (part * 2.6).floor() }.min(times as f32 - 1.0);
    (frame + step / times as f32) / real
}

fn car(p: &Painter, at: Pos2, color: Color32) {
    let b = |x: f32, y: f32| at + vec2(x, y);
    p.add(Shape::convex_polygon(vec![b(-11.0, -7.0), b(-6.0, -14.0), b(7.0, -14.0), b(14.0, -7.0)], color, Stroke::NONE));
    p.rect_filled(Rect::from_min_max(b(-22.0, -8.0), b(22.0, 0.0)), 3.0, color);
    for x in [-13.0, 13.0] {
        p.circle_filled(b(x, 0.0), 4.6, PAGE);
        p.circle_filled(b(x, 0.0), 3.2, color);
    }
}

fn motion(p: &Painter, rect: Rect, f: &Facts) {
    let p = p.with_clip_rect(rect);
    let real = f.fps.unwrap_or(26.0).clamp(12.0, 60.0) as f32;
    let n = times(&(f.value)("frame_generation"));
    let even = (f.value)("ritmo") != "off" || n < 3;
    let lanes = [(rect.top() + 40.0, 1, true, DIM, format!("{real:.0} fps reais")), (rect.top() + 100.0, n, even, PINK, format!("{}{:.0} na tela", if n > 1 { "até " } else { "" }, real * n as f32))];
    for (y, n, even, color, name) in lanes {
        let run = rect.width() + 60.0;
        let x = (seen(f.t, real, n, even) * 150.0 + rect.width() * 0.5).rem_euclid(run) - 30.0;
        p.line_segment([pos2(rect.left(), y + 5.5), pos2(rect.right(), y + 5.5)], Stroke::new(1.0_f32, RAISED_HI));
        small(&p, pos2(rect.left(), y - 34.0), Align2::LEFT_TOP, &name, color);
        car(&p, pos2(rect.left() + x, y), color);
    }
}

/// The part of the screen's sides the card draws.
pub fn scale(mode: &str, vram_mb: u64) -> Option<f32> {
    Some(match mode {
        "native" => 1.0,
        "ultra_quality" => 0.77,
        "quality" => 0.6667,
        "balanced" => 0.58,
        "performance" => 0.5,
        "ultra_performance" => 0.3334,
        // As launch.ps1 picks it.
        "auto" if vram_mb > 0 && vram_mb < 9728 => 0.5,
        "auto" if vram_mb > 0 && vram_mb < 15872 => 0.6667,
        _ => return None,
    })
}

fn points(p: &Painter, rect: Rect, f: &Facts) {
    let (w, h) = f.screen;
    let tall = rect.height() - 26.0;
    let size = vec2(tall * w / h, tall).min(vec2(rect.width(), tall));
    let out = Rect::from_min_size(rect.min, size);
    p.rect_filled(out, 6.0, WELL);
    let mode = (f.value)("upscaler_mode");
    let Some(k) = scale(&mode, f.vram_mb) else {
        small(p, out.center(), Align2::CENTER_CENTER, "Quem decide é o F10, no jogo", DIM);
        p.rect_stroke(out, 6.0, Stroke::new(1.5_f32, RAISED_HI), StrokeKind::Inside);
        return;
    };
    let inside = Rect::from_min_size(pos2(out.left(), out.bottom() - size.y * k), size * k);
    p.rect_filled(inside, 6.0, PINK.gamma_multiply(0.34));
    p.rect_stroke(out, 6.0, Stroke::new(1.5_f32, RAISED_HI), StrokeKind::Inside);
    p.rect_stroke(inside, 6.0, Stroke::new(1.5_f32, PINK), StrokeKind::Inside);
    p.text(inside.left_bottom() + vec2(9.0, -8.0), Align2::LEFT_BOTTOM, format!("{:.0}x{:.0}", w * k, h * k), semi(13.0), TEXT);
    if k < 0.72 {
        p.text(out.right_top() + vec2(-9.0, 8.0), Align2::RIGHT_TOP, format!("{w:.0}x{h:.0}"), semi(13.0), DIM);
    }
    small(p, pos2(rect.left(), rect.bottom()), Align2::LEFT_BOTTOM, &format!("A placa desenha {:.0}% dos pontos da tela", k * k * 100.0), DIM);
}

/// The small picture the shading is shown on: a sun over water, a hill and a cloud.
fn picture(x: usize, y: usize) -> [f32; 3] {
    let odd = ((x * 7 + y * 5) % 3) as f32;
    let (x, y) = (x as f32, y as f32);
    let hill = y < 9.0 && y > 9.0 - 6.2 * (1.0 - ((x - 7.0) / 5.6).powi(2)).max(0.0).sqrt();
    if hill {
        [0.16, 0.08, 0.24]
    } else if y < 9.0 && (x - 19.0).hypot(y - 5.0) < 3.6 {
        [1.0, 0.82, 0.48]
    } else if y < 9.0 {
        // The cloud is a little uneven, and the rest of the sky smooth.
        let k = y / 9.0;
        let cloud = if y < 4.0 && ((x - 7.0) / 6.5).hypot((y - 1.6) / 2.2) < 1.0 { 0.06 + 0.07 * odd } else { 0.0 };
        [0.30 + 0.62 * k + cloud, 0.12 + 0.28 * k + cloud, 0.42 + 0.02 * k + cloud]
    } else if (x - 19.0).abs() < 2.0 + (y - 9.0) * 0.4 && odd == 0.0 {
        [1.0, 0.68, 0.46]
    } else {
        // Ripples, away from the shore's still water at the left.
        let ripple = if x > 9.0 { 0.055 * odd } else { 0.0 };
        [0.34 + ripple, 0.12 + ripple, 0.38 + ripple]
    }
}

const ACROSS: usize = 28;
const DOWN: usize = 14;

/// Whether the four points at `x`, `y` are painted as one.
fn as_one(x: usize, y: usize, vrs: &str) -> bool {
    let four = [picture(x, y), picture(x + 1, y), picture(x, y + 1), picture(x + 1, y + 1)];
    let apart = (0..3).map(|c| four.iter().map(|v| v[c]).fold(0.0, f32::max) - four.iter().map(|v| v[c]).fold(1.0, f32::min)).fold(0.0, f32::max);
    match vrs {
        "off" => false,
        "forte" => apart < 0.30,
        _ => apart < 0.075,
    }
}

fn shading(p: &Painter, rect: Rect, f: &Facts) {
    let vrs = (f.value)("vrs");
    let tall = rect.height() - 26.0;
    let s = (tall / DOWN as f32).min(rect.width() / ACROSS as f32).floor();
    let mut mesh = Mesh::default();
    let mut lines = Vec::new();
    for (x, y) in (0..DOWN / 2).flat_map(|y| (0..ACROSS / 2).map(move |x| (x * 2, y * 2))) {
        let at = |x: usize, y: usize| rect.min + vec2(x as f32 * s, y as f32 * s);
        let one = as_one(x, y, &vrs);
        let points: &[(usize, usize)] = if one { &[(0, 0)] } else { &[(0, 0), (1, 0), (0, 1), (1, 1)] };
        for &(dx, dy) in points {
            let c = picture(x + dx, y + dy).map(|v| (v * 255.0) as u8);
            let size = if one { 2.0 * s } else { s };
            mesh.add_colored_rect(Rect::from_min_size(at(x + dx, y + dy), Vec2::splat(size - 1.0)), Color32::from_rgb(c[0], c[1], c[2]));
        }
        if one {
            lines.push(Rect::from_min_size(at(x, y), Vec2::splat(2.0 * s - 1.0)));
        }
    }
    p.add(Shape::mesh(mesh));
    for r in lines {
        p.rect_stroke(r, 0.0, Stroke::new(1.0_f32, Color32::from_white_alpha(38)), StrokeKind::Inside);
    }
    let say = match vrs.as_str() {
        "off" => "Cada ponto pintado um a um",
        "forte" => "Quatro de uma vez em quase tudo que é liso",
        _ => "Quatro de uma vez onde a imagem é lisa",
    };
    small(p, pos2(rect.left(), rect.bottom()), Align2::LEFT_BOTTOM, say, DIM);
}

fn memory(p: &Painter, rect: Rect, f: &Facts) {
    let gb = |mb: f32| format!("{:.1}", mb / 1024.0).replace('.', ",");
    let bar = Rect::from_min_size(rect.min + vec2(0.0, 4.0), vec2(rect.width(), 22.0));
    p.rect_filled(bar, 7.0, RAISED);
    let Some((used, budget)) = f.memory.map(|(u, b)| (u as f32, b as f32)) else {
        let say = if f.vram_mb > 0 { format!("A placa tem {} GB. Jogue uma vez para ver o uso.", gb(f.vram_mb as f32)) } else { "Jogue uma vez para ver o uso.".to_owned() };
        small(p, bar.left_bottom() + vec2(0.0, 10.0), Align2::LEFT_TOP, &say, DIM);
        return;
    };
    let whole = (f.vram_mb as f32).max(budget).max(used);
    let color = if used > budget { BAD } else { PINK };
    p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * used / whole, bar.height())), 7.0, color);
    let line = bar.left() + bar.width() * budget / whole;
    p.line_segment([pos2(line, bar.top() - 4.0), pos2(line, bar.bottom() + 4.0)], Stroke::new(2.0_f32, TEXT));
    let say = if used > budget { "Passou do limite na última partida" } else { "Coube na última partida" };
    small(p, bar.left_bottom() + vec2(0.0, 10.0), Align2::LEFT_TOP, &format!("{say}: {} de {} GB", gb(used), gb(budget)), DIM);
}

/// How many of `n` threads an option puts to work (as larp counts them), and at what.
fn at_work(key: &str, value: &str, n: usize) -> (usize, &'static str) {
    if key == "async_compute" {
        return (match value { "on" => 5, "6" => 6, _ => 8 }, "gravam os comandos da placa");
    }
    let of = match value {
        "low" => (n / 4).max(1),
        "medium" => (n / 2).max(2),
        "high" => (n * 3 / 4).clamp(2, 24),
        "max" => n.clamp(2, 32),
        _ => (n * 3 / 4).clamp(2, 8),
    };
    (of, "preparam os shaders")
}

fn threads(p: &Painter, rect: Rect, f: &Facts) {
    let n = f.threads.clamp(4, 32);
    let (busy, at) = at_work(f.key, &(f.value)(f.key), n);
    let across = n.min(16);
    let s = ((rect.width() + 5.0) / across as f32 - 5.0).min(20.0);
    for i in 0..n {
        let at = rect.min + vec2((i % across) as f32 * (s + 5.0), (i / across) as f32 * (s + 5.0));
        p.rect_filled(Rect::from_min_size(at, Vec2::splat(s)), 5.0, if i < busy { PINK } else { RAISED });
    }
    let below = rect.top() + n.div_ceil(across) as f32 * (s + 5.0) + 8.0;
    small(p, pos2(rect.left(), below), Align2::LEFT_TOP, &format!("{busy} das {n} threads {at}"), DIM);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_seen_goes_forward_in_the_right_steps() {
        for (n, even) in [(1, true), (2, true), (4, true), (4, false)] {
            let mut steps = std::collections::BTreeSet::new();
            let mut last = 0.0;
            for i in 0..=1000 {
                let s = seen(i as f32 / 1000.0, 25.0, n, even);
                assert!(s >= last && s <= i as f32 / 1000.0 + 0.04, "{n} {even}");
                last = s;
                steps.insert((s * 1e4) as i32);
            }
            // A second of 25 frames, and the first of the next one.
            assert_eq!(steps.len(), 25 * n as usize + 1, "{n} {even}");
        }
        assert_eq!(["off", "2x", "4x", "auto"].map(times), [1, 2, 4, 2]);
    }

    #[test]
    fn the_threads_are_larps_own_count() {
        assert_eq!(["low", "medium", "high", "max", "default"].map(|v| at_work("pipeline_workers", v, 12).0), [3, 6, 9, 12, 8]);
        assert_eq!(["off", "on", "6"].map(|v| at_work("async_compute", v, 12).0), [8, 5, 6]);
    }

    #[test]
    fn a_stronger_shading_paints_more_at_once() {
        let count = |v: &str| (0..DOWN / 2).flat_map(|y| (0..ACROSS / 2).map(move |x| (x * 2, y * 2))).filter(|(x, y)| as_one(*x, *y, v)).count();
        let (off, on, more) = (count("off"), count("on"), count("forte"));
        assert!(off == 0 && on > 25 && more > on + 10 && more < DOWN * ACROSS / 4, "{off} {on} {more}");
    }
}
