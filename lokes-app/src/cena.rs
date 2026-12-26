//! The bay behind the window (cena/, drawn by the card from the pictures of arte/baia.py), lit by the hour it is. It is
//! drawn into a picture of its own, and again only when something in it changed; a small blurred copy of it is what
//! the glass panels show. Where the card's OpenGL cannot, a still picture of it stands there.

use eframe::egui::{self, Color32, Rect, TextureId, Vec2};
use eframe::egui_glow::{self, ShaderVersion};
use eframe::glow::{self, HasContext as _};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

/// What the bay looks like now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    /// The hour, 0 to 24.
    pub hour: f32,
    /// Days since 2000 began: another sky each day, and the moon as old as it is.
    pub day: f32,
    /// The animations' clock, seconds.
    pub t: f32,
    /// How it leans to the pointer, -1 to 1 each way.
    pub lean: Vec2,
    /// 0: the bay; 1: the eyes on the sky over it.
    pub up: f32,
}

/// The pictures, read off their files on a thread.
struct Pictures {
    city: image::RgbaImage,
    lights: image::RgbImage,
    palms: image::RgbImage,
    shapes: image::GrayImage,
}

fn pictures() -> Option<Pictures> {
    let read = |bytes: &[u8]| image::load_from_memory(bytes).ok();
    Some(Pictures {
        city: read(include_bytes!("../assets/cidade.png"))?.to_rgba8(),
        lights: read(include_bytes!("../assets/luzes.png"))?.to_rgb8(),
        palms: read(include_bytes!("../assets/palmas.jpg"))?.to_rgb8(),
        shapes: read(include_bytes!("../assets/palmas-a.png"))?.to_luma8(),
    })
}

/// A picture the card draws into.
struct Canvas {
    texture: glow::Texture,
    into: glow::Framebuffer,
    size: [i32; 2],
}

struct Card {
    none: glow::VertexArray,
    bay: glow::Program,
    blur: glow::Program,
    window: glow::Program,
    noise: glow::Texture,
    /// The city, its lights, the palms and their shapes, once they are read.
    drawn: Option<[glow::Texture; 4]>,
    coming: Receiver<Option<Pictures>>,
    whole: Canvas,
    half: Canvas,
    glass: Canvas,
    /// What `whole` shows.
    shows: Option<(Look, [i32; 2])>,
}

pub struct Bay {
    card: Option<Arc<Mutex<Card>>>,
    /// The blurred copy, as egui knows it.
    glass: Option<TextureId>,
    /// The picture that stands for it, and why there is no other.
    still: Option<egui::TextureHandle>,
    pub failed: Option<String>,
}

/// The parts of the bay's own height it is never drawn above: a 4K window gets it enlarged.
const TALLEST: f32 = 1440.0;

impl Bay {
    pub fn new(ctx: &egui::Context, gl: Option<&Arc<glow::Context>>) -> Bay {
        let made = match gl {
            // SAFETY: the window's own context, current while the app is created.
            Some(gl) if std::env::var_os("LOKES_SEM_BAIA").is_none() => unsafe { Card::new(gl, ctx) },
            _ => Err("sem OpenGL".to_owned()),
        };
        match made {
            Ok(card) => Bay { card: Some(Arc::new(Mutex::new(card))), glass: None, still: None, failed: None },
            Err(why) => {
                let still = image::load_from_memory(include_bytes!("../assets/baia.jpg")).ok().map(|img| {
                    let img = img.to_rgba8();
                    let size = [img.width() as usize, img.height() as usize];
                    ctx.load_texture("baia", egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()), egui::TextureOptions::LINEAR)
                });
                Bay { card: None, glass: None, still, failed: Some(why) }
            }
        }
    }

    /// Its pictures are read, or there is nothing to wait for.
    pub fn ready(&self) -> bool {
        self.card.as_ref().is_none_or(|c| c.lock().is_ok_and(|c| c.drawn.is_some()))
    }

    /// Tells egui of the blurred copy, once; what the glass panels draw with.
    pub fn glass(&mut self, frame: &mut eframe::Frame) -> Option<TextureId> {
        let card = self.card.as_ref()?;
        if self.glass.is_none() {
            let texture = card.lock().ok()?.glass.texture;
            self.glass = Some(frame.register_native_glow_texture(texture));
        }
        self.glass
    }

    /// Paints it over `rect` (the whole window). `page`: 0 the bay itself, 1 the dark page over it; `shade`: how dark it
    /// is behind the words at the left.
    pub fn paint(&self, p: &egui::Painter, rect: Rect, look: Look, page: f32, shade: f32) {
        p.rect_filled(rect, 0.0, crate::ui::PAGE);
        if !rect.is_positive() {
            return;
        }
        if let Some(card) = &self.card {
            let card = card.clone();
            let draw = move |info: egui::PaintCallbackInfo, painter: &egui_glow::Painter| {
                if let Ok(mut card) = card.lock() {
                    // SAFETY: egui's own context, current while it paints.
                    unsafe { card.paint(painter.gl(), painter.intermediate_fbo(), &info, look, page, shade) }
                }
            };
            p.add(egui::PaintCallback { rect, callback: Arc::new(egui_glow::CallbackFn::new(draw)) });
        } else if let Some(still) = &self.still {
            // The right side and the water's edge stay in view at any window's shape.
            let art = still.size_vec2();
            let k = (rect.width() / art.x).max(rect.height() / art.y);
            let part = rect.size() / k / art;
            let uv = Rect::from_min_size(egui::pos2(1.0 - part.x, (1.0 - part.y) * 0.6), part);
            p.image(still.id(), rect, uv, Color32::WHITE);
            let dark = |a: f32| Color32::from_rgba_unmultiplied(7, 5, 14, (a.clamp(0.0, 1.0) * 255.0) as u8);
            crate::ui::hgradient(p, rect, &[dark(shade), dark(shade * 0.7), dark(0.0), dark(0.0)]);
            p.rect_filled(rect, 0.0, dark(page * 0.92));
        }
    }
}

impl Card {
    unsafe fn new(gl: &glow::Context, ctx: &egui::Context) -> Result<Card, String> {
        unsafe {
            let version = ShaderVersion::get(gl);
            if !version.is_new_shader_interface() {
                return Err("OpenGL antigo demais".to_owned());
            }
            let plain = "out vec2 v_uv;\nvoid main() {\n    v_uv = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));\n    gl_Position = vec4(v_uv * 2.0 - 1.0, 0.0, 1.0);\n}\n";
            let program = |name: &str, vertex: &str, fragment: &str| program(gl, version, vertex, fragment).map_err(|e| format!("{name}: {e}"));
            let grain = program("ruido", plain, include_str!("../cena/ruido.frag"))?;
            let bay = program("baia", include_str!("../cena/hora.vert"), include_str!("../cena/baia.frag"))?;
            let blur = program("borra", plain, include_str!("../cena/borra.frag"))?;
            let window = program("tela", plain, include_str!("../cena/tela.frag"))?;
            let none = gl.create_vertex_array()?;

            // The noise, once.
            let noise = canvas(gl)?;
            resize(gl, &noise, [512, 512]);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.bind_vertex_array(Some(none));
            gl.use_program(Some(grain));
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(noise.into));
            let whole = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
            gl.viewport(0, 0, 512, 512);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.bind_vertex_array(None);
            gl.use_program(None);
            gl.delete_program(grain);
            if !whole {
                return Err("a placa não desenha em textura".to_owned());
            }
            gl.bind_texture(glow::TEXTURE_2D, Some(noise.texture));
            gl.generate_mipmap(glow::TEXTURE_2D);
            filter(gl, true, true);
            gl.bind_texture(glow::TEXTURE_2D, None);

            let (send, coming) = channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = send.send(pictures());
                ctx.request_repaint();
            });
            Ok(Card { none, bay, blur, window, noise: noise.texture, drawn: None, coming, whole: canvas(gl)?, half: canvas(gl)?, glass: canvas(gl)?, shows: None })
        }
    }

    unsafe fn paint(&mut self, gl: &glow::Context, screen: Option<glow::Framebuffer>, info: &egui::PaintCallbackInfo, look: Look, page: f32, shade: f32) {
        unsafe {
            if self.drawn.is_none() && let Ok(Some(p)) = self.coming.try_recv() {
                let size = |w: u32, h: u32| [w as i32, h as i32];
                self.drawn = Some([
                    texture(gl, size(p.city.width(), p.city.height()), glow::RGBA8, glow::RGBA, p.city.as_raw()),
                    texture(gl, size(p.lights.width(), p.lights.height()), glow::RGB8, glow::RGB, p.lights.as_raw()),
                    texture(gl, size(p.palms.width(), p.palms.height()), glow::RGB8, glow::RGB, p.palms.as_raw()),
                    texture(gl, size(p.shapes.width(), p.shapes.height()), glow::R8, glow::RED, p.shapes.as_raw()),
                ]);
            }
            let at = info.viewport_in_pixels();
            let Some(drawn) = self.drawn.filter(|_| at.width_px > 0 && at.height_px > 0) else { return };
            let k = (TALLEST / at.height_px as f32).min(1.0);
            let size = [(at.width_px as f32 * k).round().max(1.0) as i32, (at.height_px as f32 * k).round().max(1.0) as i32];
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.bind_vertex_array(Some(self.none));
            if self.shows != Some((look, size)) {
                self.shows = Some((look, size));
                resize(gl, &self.whole, size);
                self.whole.size = size;
                let small = size.map(|v| (v / 8).max(1));
                if self.glass.size != small {
                    resize(gl, &self.half, small);
                    resize(gl, &self.glass, small);
                    (self.half.size, self.glass.size) = (small, small);
                }
                gl.use_program(Some(self.bay));
                for (i, (name, t)) in ["u_noise", "u_city", "u_lights", "u_palms", "u_shapes"].iter().zip([self.noise, drawn[0], drawn[1], drawn[2], drawn[3]]).enumerate() {
                    self.with(gl, self.bay, i as u32, name, t);
                }
                let set = |name: &str| gl.get_uniform_location(self.bay, name);
                gl.uniform_2_f32(set("u_px").as_ref(), size[0] as f32, size[1] as f32);
                gl.uniform_1_f32(set("u_hour").as_ref(), look.hour);
                gl.uniform_1_f32(set("u_day").as_ref(), look.day);
                gl.uniform_1_f32(set("u_t").as_ref(), look.t);
                gl.uniform_2_f32(set("u_lean").as_ref(), look.lean.x, look.lean.y);
                gl.uniform_1_f32(set("u_up").as_ref(), look.up);
                self.draw(gl, Some(self.whole.into), [0, 0, size[0], size[1]]);
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(self.whole.texture));
                gl.generate_mipmap(glow::TEXTURE_2D);
                filter(gl, true, false);
                // Blurred across, then down (and turned over: egui counts from the top).
                gl.use_program(Some(self.blur));
                let set = |name: &str| gl.get_uniform_location(self.blur, name);
                self.with(gl, self.blur, 0, "u_from", self.whole.texture);
                gl.uniform_2_f32(set("u_step").as_ref(), 1.0 / small[0] as f32, 0.0);
                gl.uniform_1_f32(set("u_level").as_ref(), 3.0);
                gl.uniform_1_f32(set("u_over").as_ref(), 0.0);
                self.draw(gl, Some(self.half.into), [0, 0, small[0], small[1]]);
                self.with(gl, self.blur, 0, "u_from", self.half.texture);
                gl.uniform_2_f32(set("u_step").as_ref(), 0.0, 1.0 / small[1] as f32);
                gl.uniform_1_f32(set("u_level").as_ref(), 0.0);
                gl.uniform_1_f32(set("u_over").as_ref(), 1.0);
                self.draw(gl, Some(self.glass.into), [0, 0, small[0], small[1]]);
            }
            gl.use_program(Some(self.window));
            self.with(gl, self.window, 0, "u_bay", self.whole.texture);
            self.with(gl, self.window, 1, "u_glass", self.glass.texture);
            self.with(gl, self.window, 2, "u_noise", self.noise);
            let set = |name: &str| gl.get_uniform_location(self.window, name);
            gl.uniform_2_f32(set("u_px").as_ref(), info.viewport.width(), info.viewport.height());
            gl.uniform_1_f32(set("u_page").as_ref(), page);
            gl.uniform_1_f32(set("u_shade").as_ref(), shade);
            self.draw(gl, screen, [at.left_px, at.from_bottom_px, at.width_px, at.height_px]);
            for i in (0..5).rev() {
                gl.active_texture(glow::TEXTURE0 + i);
                gl.bind_texture(glow::TEXTURE_2D, None);
            }
            gl.bind_vertex_array(None);
        }
    }

    unsafe fn with(&self, gl: &glow::Context, program: glow::Program, unit: u32, name: &str, t: glow::Texture) {
        unsafe {
            gl.active_texture(glow::TEXTURE0 + unit);
            gl.bind_texture(glow::TEXTURE_2D, Some(t));
            gl.uniform_1_i32(gl.get_uniform_location(program, name).as_ref(), unit as i32);
        }
    }

    unsafe fn draw(&self, gl: &glow::Context, into: Option<glow::Framebuffer>, [x, y, w, h]: [i32; 4]) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, into);
            gl.viewport(x, y, w, h);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }
}

unsafe fn program(gl: &glow::Context, version: ShaderVersion, vertex: &str, fragment: &str) -> Result<glow::Program, String> {
    unsafe {
        let top = match version {
            ShaderVersion::Es300 => "precision highp float;\nprecision highp int;\nprecision highp sampler2D;\n",
            _ => "",
        };
        let program = gl.create_program()?;
        for (kind, source) in [(glow::VERTEX_SHADER, vertex), (glow::FRAGMENT_SHADER, fragment)] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, &format!("{}{top}{source}", version.version_declaration()));
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader));
            }
            gl.attach_shader(program, shader);
            // (It goes with the program.)
            gl.delete_shader(shader);
        }
        gl.link_program(program);
        if gl.get_program_link_status(program) { Ok(program) } else { Err(gl.get_program_info_log(program)) }
    }
}

/// Smooth between the points of the texture bound now; `small`: and in its smaller copies.
unsafe fn filter(gl: &glow::Context, small: bool, repeat: bool) {
    unsafe {
        let min = if small { glow::LINEAR_MIPMAP_LINEAR } else { glow::LINEAR };
        let edge = if repeat { glow::REPEAT } else { glow::CLAMP_TO_EDGE };
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, min as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, edge as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, edge as i32);
    }
}

unsafe fn texture(gl: &glow::Context, [w, h]: [i32; 2], inside: u32, format: u32, bytes: &[u8]) -> glow::Texture {
    unsafe {
        let t = gl.create_texture().expect("a texture");
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        gl.tex_image_2d(glow::TEXTURE_2D, 0, inside as i32, w, h, 0, format, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(bytes)));
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        gl.generate_mipmap(glow::TEXTURE_2D);
        filter(gl, true, false);
        gl.bind_texture(glow::TEXTURE_2D, None);
        t
    }
}

unsafe fn canvas(gl: &glow::Context) -> Result<Canvas, String> {
    unsafe {
        let (texture, into) = (gl.create_texture()?, gl.create_framebuffer()?);
        let c = Canvas { texture, into, size: [1, 1] };
        resize(gl, &c, [1, 1]);
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(into));
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        Ok(c)
    }
}

/// Room for `size` points in it, unless it has them already.
unsafe fn resize(gl: &glow::Context, c: &Canvas, size: [i32; 2]) {
    if c.size == size && size != [1, 1] {
        return;
    }
    unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(c.texture));
        gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, size[0], size[1], 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
        filter(gl, false, false);
        gl.bind_texture(glow::TEXTURE_2D, None);
    }
}
