//! # rustzoom-render
//!
//! Compositor em software, compartilhado por Windows, macOS e Linux.
//!
//! ## Formato de pixel
//!
//! Os três sistemas entregam capturas de tela em **BGRA 8 bits** (Windows: DIB
//! de 32 bits; macOS: CGImage little-endian / `kCVPixelFormatType_32BGRA`;
//! Linux/X11: `ZPixmap` de 32 bpp com visual TrueColor `0xFF0000/0xFF00/0xFF`
//! em ordem LSBFirst = bytes B,G,R,X — outros layouts são convertidos pelo backend).
//! O tiny-skia trabalha em "RGBA pré-multiplicado", mas redimensionar e compor
//! é simétrico em relação aos canais R e B. Por isso guardamos os bytes
//! **BGRA diretamente** nos `Pixmap`s e apenas trocamos R↔B ao criar cores de
//! pincel ([`paint_color`]). Isso evita converter ~8 MiB por quadro numa tela
//! 1080p e permite entregar o buffer direto à API de desenho do sistema
//! (`SetDIBitsToDevice` / `CGImage` / `XPutImage`).
//!
//! ## Cache
//!
//! A cena é composta em duas camadas:
//! - `base`: fundo (captura ampliada ou quadro branco/negro) + anotações já
//!   confirmadas. Só é recalculada quando a vista de zoom ou o `Canvas` mudam.
//! - `frame`: cópia de `base` + traço em andamento + texto em edição + cursor.
//!
//! Durante o desenho, cada movimento do mouse custa um `memcpy` do tamanho da
//! tela mais o desenho do traço atual — não a reamostragem da captura.

pub mod icon;
pub mod text;

use rustzoom_core::annotation::{Background, Item, ShapeKind, Stroke};
use rustzoom_core::color::Color;
use rustzoom_core::geometry::{PixelRect, Rect};
use rustzoom_core::session::{Mode, Session, SessionKind};
use tiny_skia::{
    BlendMode, FillRule, FilterQuality, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint,
    Transform,
};

pub use text::FontHandle;
pub use tiny_skia::Pixmap as RawPixmap;

/// Converte uma cor RGBA do núcleo para o "RGBA" do tiny-skia que, na
/// verdade, guarda BGRA (ver documentação do crate).
pub fn paint_color(c: Color) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(c.b, c.g, c.r, c.a)
}

fn solid_paint(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(paint_color(c));
    p.anti_alias = true;
    p
}

/// Imagem BGRA em memória (linhas de cima para baixo, `stride = width*4`).
#[derive(Clone, Debug)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

impl Image {
    /// Garante alfa opaco. Capturas GDI deixam o byte de alfa em 0.
    pub fn force_opaque(&mut self) {
        for px in self.bgra.chunks_exact_mut(4) {
            px[3] = 255;
        }
    }

    /// Recorta uma região (clipada aos limites da imagem).
    pub fn crop(&self, r: PixelRect) -> Image {
        let x = r.x.min(self.width);
        let y = r.y.min(self.height);
        let w = r.w.min(self.width - x);
        let h = r.h.min(self.height - y);
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for row in y..y + h {
            let start = ((row * self.width + x) * 4) as usize;
            out.extend_from_slice(&self.bgra[start..start + (w * 4) as usize]);
        }
        Image {
            width: w,
            height: h,
            bgra: out,
        }
    }

    fn into_pixmap(self) -> Pixmap {
        let size = tiny_skia::IntSize::from_wh(self.width.max(1), self.height.max(1)).unwrap();
        Pixmap::from_vec(self.bgra, size).expect("buffer BGRA com tamanho inconsistente")
    }
}

/// Codifica BGRA (opaco ou pré-multiplicado) como PNG RGBA.
pub fn encode_png(img: &Image) -> Result<Vec<u8>, png::EncodingError> {
    let mut rgba = Vec::with_capacity(img.bgra.len());
    for px in img.bgra.chunks_exact(4) {
        let (b, g, r, a) = (px[0], px[1], px[2], px[3]);
        if a == 255 || a == 0 {
            rgba.extend_from_slice(&[r, g, b, a]);
        } else {
            let un = |c: u8| ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8;
            rgba.extend_from_slice(&[un(r), un(g), un(b), a]);
        }
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.width, img.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut w = enc.write_header()?;
        w.write_image_data(&rgba)?;
    }
    Ok(out)
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct BaseKey {
    src: [u32; 4],
    level_bits: u32,
    revision: u64,
    background: Background,
}

/// Compositor de uma sessão de overlay.
pub struct Compositor {
    snapshot: Pixmap,
    base: Pixmap,
    frame: Pixmap,
    base_key: Option<BaseKey>,
    font: Option<FontHandle>,
}

impl Compositor {
    pub fn new(snapshot: Image, font: Option<FontHandle>) -> Self {
        let snap = pixmap_from_image(snapshot);
        let (w, h) = (snap.width(), snap.height());
        Self {
            base: Pixmap::new(w, h).unwrap(),
            frame: Pixmap::new(w, h).unwrap(),
            snapshot: snap,
            base_key: None,
            font,
        }
    }

    pub fn width(&self) -> u32 {
        self.snapshot.width()
    }
    pub fn height(&self) -> u32 {
        self.snapshot.height()
    }
    pub fn font(&self) -> Option<&FontHandle> {
        self.font.as_ref()
    }

    /// A captura original (sem zoom nem anotações).
    pub fn snapshot_image(&self) -> Image {
        Image {
            width: self.width(),
            height: self.height(),
            bgra: self.snapshot.data().to_vec(),
        }
    }

    /// A captura como `Pixmap` (para reutilizar como fundo).
    pub fn snapshot_pixmap(&self) -> &Pixmap {
        &self.snapshot
    }

    /// O último quadro renderizado.
    pub fn frame_image(&self) -> Image {
        Image {
            width: self.width(),
            height: self.height(),
            bgra: self.frame.data().to_vec(),
        }
    }

    /// Bytes BGRA do último quadro (para apresentar na janela).
    pub fn frame_bgra(&self) -> &[u8] {
        self.frame.data()
    }

    /// Renderiza a sessão. `with_cursor` desenha a ponta da caneta e o cursor
    /// de texto (use `false` ao exportar a imagem).
    pub fn render(&mut self, s: &Session, with_cursor: bool) -> &[u8] {
        self.render_base(s);
        self.frame.data_mut().copy_from_slice(self.base.data());

        if let Some(stroke) = &s.active {
            draw_stroke(&mut self.frame, stroke);
        }
        if let Mode::Typing(t) = &s.mode {
            if let Some(font) = &self.font {
                text::draw_text(
                    &mut self.frame,
                    font,
                    &t.text,
                    t.pos.x,
                    t.pos.y,
                    t.size,
                    t.color,
                );
                if with_cursor {
                    let (cx, cy) = text::caret_position(font, &t.text, t.pos.x, t.pos.y, t.size);
                    fill_rect(
                        &mut self.frame,
                        Rect::new(cx + 1.0, cy, (t.size / 16.0).max(2.0), t.size),
                        t.color,
                    );
                }
            }
        }
        if let SessionKind::Snip(_) = s.kind {
            self.draw_snip_overlay(s);
        }
        if with_cursor && s.mode == Mode::Drawing {
            self.draw_pen_tip(s);
        }
        self.frame.data()
    }

    fn render_base(&mut self, s: &Session) {
        let src = s.view.source_rect();
        let key = BaseKey {
            src: [
                src.x.to_bits(),
                src.y.to_bits(),
                src.w.to_bits(),
                src.h.to_bits(),
            ],
            level_bits: s.view.level.to_bits(),
            revision: s.canvas.revision(),
            background: s.canvas.background,
        };
        if self.base_key == Some(key) {
            return;
        }
        match s.canvas.background {
            Background::Whiteboard => self.base.fill(tiny_skia::Color::WHITE),
            Background::Blackboard => self.base.fill(paint_color(Color::rgb(24, 24, 24))),
            Background::Snapshot => {
                if s.view.level <= 1.0001 && src.x == 0.0 && src.y == 0.0 {
                    self.base.data_mut().copy_from_slice(self.snapshot.data());
                } else {
                    let t = Transform::from_translate(-src.x, -src.y)
                        .post_scale(s.view.level, s.view.level);
                    let paint = PixmapPaint {
                        quality: FilterQuality::Bilinear,
                        blend_mode: BlendMode::Source,
                        opacity: 1.0,
                    };
                    self.base
                        .draw_pixmap(0, 0, self.snapshot.as_ref(), &paint, t, None);
                }
            }
        }
        for item in s.canvas.items() {
            match item {
                Item::Stroke(st) => draw_stroke(&mut self.base, st),
                Item::Text(t) => {
                    if let Some(font) = &self.font {
                        text::draw_text(
                            &mut self.base,
                            font,
                            &t.text,
                            t.pos.x,
                            t.pos.y,
                            t.size,
                            t.color,
                        );
                    }
                }
            }
        }
        self.base_key = Some(key);
    }

    fn draw_pen_tip(&mut self, s: &Session) {
        let p = s.pointer;
        let mut pb = PathBuilder::new();
        if s.tool.eraser {
            pb.push_circle(p.x, p.y, 10.0);
            if let Some(path) = pb.finish() {
                let stroke = tiny_skia::Stroke {
                    width: 3.0,
                    ..Default::default()
                };
                self.frame.stroke_path(
                    &path,
                    &solid_paint(Color::rgb(255, 255, 255)),
                    &stroke,
                    Transform::identity(),
                    None,
                );
                let stroke = tiny_skia::Stroke {
                    width: 1.0,
                    ..Default::default()
                };
                self.frame.stroke_path(
                    &path,
                    &solid_paint(Color::rgb(0, 0, 0)),
                    &stroke,
                    Transform::identity(),
                    None,
                );
            }
            return;
        }
        let r = (s.tool.width * if s.tool.highlighter { 2.5 } else { 1.0 } / 2.0).max(1.5);
        pb.push_circle(p.x, p.y, r);
        if let Some(path) = pb.finish() {
            let alpha = if s.tool.highlighter { 140 } else { 255 };
            self.frame.fill_path(
                &path,
                &solid_paint(s.tool.color.with_alpha(alpha)),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
            // Contorno para manter a ponta visível em qualquer fundo.
            let stroke = tiny_skia::Stroke {
                width: 1.0,
                ..Default::default()
            };
            let c = s.tool.color;
            let outline = if c.r as u32 + c.g as u32 + c.b as u32 > 384 {
                Color::rgb(0, 0, 0)
            } else {
                Color::rgb(255, 255, 255)
            };
            self.frame.stroke_path(
                &path,
                &solid_paint(outline.with_alpha(160)),
                &stroke,
                Transform::identity(),
                None,
            );
        }
    }

    fn draw_snip_overlay(&mut self, s: &Session) {
        let (w, h) = (self.width() as f32, self.height() as f32);
        let dim = Color::rgb(0, 0, 0).with_alpha(110);
        match s.selection() {
            None => fill_rect(&mut self.frame, Rect::new(0.0, 0.0, w, h), dim),
            Some(r) => {
                // Escurece tudo menos a seleção (4 retângulos).
                fill_rect(&mut self.frame, Rect::new(0.0, 0.0, w, r.y), dim);
                fill_rect(
                    &mut self.frame,
                    Rect::new(0.0, r.bottom(), w, h - r.bottom()),
                    dim,
                );
                fill_rect(&mut self.frame, Rect::new(0.0, r.y, r.x, r.h), dim);
                fill_rect(
                    &mut self.frame,
                    Rect::new(r.right(), r.y, w - r.right(), r.h),
                    dim,
                );
                if let Some(rect) = tiny_skia::Rect::from_xywh(r.x, r.y, r.w.max(1.0), r.h.max(1.0))
                {
                    let path = PathBuilder::from_rect(rect);
                    let stroke = tiny_skia::Stroke {
                        width: 1.0,
                        ..Default::default()
                    };
                    self.frame.stroke_path(
                        &path,
                        &solid_paint(Color::rgb(0, 160, 255)),
                        &stroke,
                        Transform::identity(),
                        None,
                    );
                }
                if let Some(font) = &self.font {
                    let label = format!("{} × {}", r.w.round(), r.h.round());
                    let size = 16.0;
                    let ty = if r.y > 24.0 {
                        r.y - 22.0
                    } else {
                        r.bottom() + 4.0
                    };
                    let tw = text::measure(font, &label, size).0;
                    fill_rect(
                        &mut self.frame,
                        Rect::new(r.x, ty, tw + 8.0, size + 4.0),
                        Color::rgb(0, 0, 0).with_alpha(170),
                    );
                    text::draw_text(
                        &mut self.frame,
                        font,
                        &label,
                        r.x + 4.0,
                        ty + 2.0,
                        size,
                        Color::rgb(255, 255, 255),
                    );
                }
            }
        }
    }
}

fn fill_rect(pm: &mut Pixmap, r: Rect, c: Color) {
    if r.w > 0.0 && r.h > 0.0 {
        if let Some(rect) = tiny_skia::Rect::from_xywh(r.x, r.y, r.w, r.h) {
            pm.fill_rect(rect, &solid_paint(c), Transform::identity(), None);
        }
    }
}

/// Desenha um traço/forma do modelo de anotações.
pub fn draw_stroke(pm: &mut Pixmap, s: &Stroke) {
    let mut paint = solid_paint(s.color);
    let mut width = s.width;
    if s.highlighter {
        // Marca-texto: cor sólida em "multiply" (escurece como tinta de marcador
        // e mantém o texto legível) e ponta mais larga.
        paint.blend_mode = BlendMode::Multiply;
        width *= 2.5;
    }
    let stroke = tiny_skia::Stroke {
        width,
        line_cap: if s.highlighter {
            LineCap::Square
        } else {
            LineCap::Round
        },
        line_join: LineJoin::Round,
        ..Default::default()
    };
    let (a, b) = (s.start(), s.end());
    let mut pb = PathBuilder::new();
    match s.kind {
        ShapeKind::Freehand => {
            if s.points.len() <= 2 && a.distance(b) < 0.5 {
                // Clique simples: um ponto.
                pb.push_circle(a.x, a.y, width / 2.0);
                if let Some(path) = pb.finish() {
                    pm.fill_path(
                        &path,
                        &paint,
                        FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                }
                return;
            }
            pb.move_to(a.x, a.y);
            // Suaviza a caneta com curvas quadráticas entre pontos médios.
            let pts = &s.points;
            for i in 1..pts.len() - 1 {
                let mid = (
                    (pts[i].x + pts[i + 1].x) / 2.0,
                    (pts[i].y + pts[i + 1].y) / 2.0,
                );
                pb.quad_to(pts[i].x, pts[i].y, mid.0, mid.1);
            }
            pb.line_to(b.x, b.y);
        }
        ShapeKind::Line => {
            pb.move_to(a.x, a.y);
            pb.line_to(b.x, b.y);
        }
        ShapeKind::Rectangle => {
            let r = Rect::from_points(a, b);
            pb.move_to(r.x, r.y);
            pb.line_to(r.right(), r.y);
            pb.line_to(r.right(), r.bottom());
            pb.line_to(r.x, r.bottom());
            pb.close();
        }
        ShapeKind::Ellipse => {
            let r = Rect::from_points(a, b);
            if let Some(rect) = tiny_skia::Rect::from_xywh(r.x, r.y, r.w.max(0.5), r.h.max(0.5)) {
                pb.push_oval(rect);
            }
        }
        ShapeKind::Arrow => {
            // A haste termina antes da ponta para não "vazar" pela ponta.
            let len = a.distance(b).max(0.001);
            let head = (width * 3.0 + 10.0).min(len * 0.6);
            let (ux, uy) = ((b.x - a.x) / len, (b.y - a.y) / len);
            pb.move_to(a.x, a.y);
            pb.line_to(b.x - ux * head * 0.8, b.y - uy * head * 0.8);
            if let Some(path) = pb.finish() {
                pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
            }
            let (px, py) = (-uy, ux);
            let half = head * 0.55;
            let back = (b.x - ux * head, b.y - uy * head);
            let mut hb = PathBuilder::new();
            hb.move_to(b.x, b.y);
            hb.line_to(back.0 + px * half, back.1 + py * half);
            hb.line_to(back.0 - px * half, back.1 - py * half);
            hb.close();
            if let Some(path) = hb.finish() {
                pm.fill_path(
                    &path,
                    &paint,
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
            return;
        }
    }
    if let Some(path) = pb.finish() {
        pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

/// Estado exibido pela janela do temporizador.
pub struct TimerView<'a> {
    pub remaining: &'a str,
    pub fraction: f32,
    pub paused: bool,
    pub expired: bool,
    pub hint: &'a str,
}

/// Renderiza a tela do temporizador sobre a captura escurecida.
pub fn render_timer(
    target: &mut Pixmap,
    background: Option<&Pixmap>,
    font: Option<&FontHandle>,
    v: &TimerView,
) {
    let (w, h) = (target.width() as f32, target.height() as f32);
    match background {
        Some(bg) if bg.width() == target.width() && bg.height() == target.height() => {
            target.data_mut().copy_from_slice(bg.data());
            fill_rect(
                target,
                Rect::new(0.0, 0.0, w, h),
                Color::rgb(0, 0, 0).with_alpha(175),
            );
        }
        _ => target.fill(paint_color(Color::rgb(20, 20, 24))),
    }
    let accent = if v.expired {
        Color::rgb(255, 80, 80)
    } else if v.paused {
        Color::rgb(250, 200, 0)
    } else {
        Color::rgb(255, 255, 255)
    };
    // Barra de progresso
    let bar_w = w * 0.6;
    let bar = Rect::new((w - bar_w) / 2.0, h * 0.66, bar_w, (h * 0.012).max(6.0));
    fill_rect(target, bar, Color::rgb(255, 255, 255).with_alpha(50));
    fill_rect(
        target,
        Rect::new(bar.x, bar.y, bar.w * v.fraction.clamp(0.0, 1.0), bar.h),
        accent,
    );
    if let Some(font) = font {
        let size = h * 0.25;
        let (tw, _) = text::measure(font, v.remaining, size);
        text::draw_text(
            target,
            font,
            v.remaining,
            (w - tw) / 2.0,
            h * 0.36,
            size,
            accent,
        );
        let status = if v.expired {
            "Tempo esgotado"
        } else if v.paused {
            "Pausado"
        } else {
            ""
        };
        if !status.is_empty() {
            let s = h * 0.05;
            let (sw, _) = text::measure(font, status, s);
            text::draw_text(target, font, status, (w - sw) / 2.0, h * 0.26, s, accent);
        }
        let hs = (h * 0.022).max(13.0);
        let (hw, _) = text::measure(font, v.hint, hs);
        text::draw_text(
            target,
            font,
            v.hint,
            (w - hw) / 2.0,
            h * 0.72,
            hs,
            Color::rgb(210, 210, 210),
        );
    }
}

/// Cria um `Pixmap` a partir de uma imagem BGRA (alfa forçado para opaco).
pub fn pixmap_from_image(mut img: Image) -> Pixmap {
    img.force_opaque();
    img.into_pixmap()
}

pub fn new_pixmap(w: u32, h: u32) -> Pixmap {
    Pixmap::new(w.max(1), h.max(1)).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustzoom_core::geometry::Point;
    use rustzoom_core::session::{Button, InputEvent, Key, Mods, SessionConfig, SnipPurpose};

    fn cfg() -> SessionConfig {
        SessionConfig {
            animate: false,
            ..Default::default()
        }
    }

    fn checker(w: u32, h: u32) -> Image {
        let mut bgra = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let v = if (x / 8 + y / 8) % 2 == 0 { 255 } else { 0 };
                bgra.extend_from_slice(&[v, v, v, 0]); // alfa 0, como o GDI
            }
        }
        Image {
            width: w,
            height: h,
            bgra,
        }
    }

    fn px(c: &Compositor, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * c.width() + x) * 4) as usize;
        c.frame_bgra()[i..i + 4].try_into().unwrap()
    }

    #[test]
    fn level_one_reproduces_snapshot_and_forces_alpha() {
        let mut c = Compositor::new(checker(64, 48), None);
        let s = Session::new(SessionKind::Draw, 64.0, 48.0, Point::new(0.0, 0.0), cfg());
        c.render(&s, false);
        assert_eq!(px(&c, 0, 0), [255, 255, 255, 255]);
        assert_eq!(px(&c, 8, 0), [0, 0, 0, 255]);
    }

    #[test]
    fn zoom_magnifies_pixels() {
        let mut c = Compositor::new(checker(64, 64), None);
        let s = Session::new(
            SessionKind::Zoom,
            64.0,
            64.0,
            Point::new(0.0, 0.0),
            SessionConfig {
                initial_level: 4.0,
                ..cfg()
            },
        );
        c.render(&s, false);
        // Com 4x a partir da origem, o primeiro quadrado de 8px vira 32px.
        assert_eq!(px(&c, 20, 20), [255, 255, 255, 255]);
        assert_eq!(px(&c, 40, 10), [0, 0, 0, 255]);
    }

    #[test]
    fn strokes_use_bgra_order() {
        let img = Image {
            width: 40,
            height: 40,
            bgra: vec![255; 40 * 40 * 4],
        };
        let mut c = Compositor::new(img, None);
        let mut s = Session::new(
            SessionKind::Draw,
            40.0,
            40.0,
            Point::new(0.0, 0.0),
            SessionConfig {
                width: 6.0,
                ..cfg()
            },
        );
        let shift = Mods {
            shift: true,
            ..Mods::NONE
        };
        s.handle(InputEvent::MouseDown {
            pos: Point::new(5.0, 20.0),
            button: Button::Left,
            mods: shift,
        });
        s.handle(InputEvent::MouseMove {
            pos: Point::new(35.0, 20.0),
            mods: shift,
        });
        s.handle(InputEvent::MouseUp {
            pos: Point::new(35.0, 20.0),
            button: Button::Left,
            mods: Mods::NONE,
        });
        c.render(&s, false);
        // vermelho padrão (230,30,30) em BGRA
        assert_eq!(px(&c, 20, 20), [30, 30, 230, 255]);
    }

    #[test]
    fn all_shapes_render_without_panicking() {
        let img = Image {
            width: 120,
            height: 120,
            bgra: vec![128; 120 * 120 * 4],
        };
        let mut c = Compositor::new(img, None);
        let mut s = Session::new(SessionKind::Draw, 120.0, 120.0, Point::new(0.0, 0.0), cfg());
        let combos = [
            Mods::NONE,
            Mods {
                shift: true,
                ..Mods::NONE
            },
            Mods {
                ctrl: true,
                ..Mods::NONE
            },
            Mods {
                ctrl: true,
                shift: true,
                ..Mods::NONE
            },
        ];
        for m in combos {
            s.handle(InputEvent::MouseDown {
                pos: Point::new(10.0, 10.0),
                button: Button::Left,
                mods: m,
            });
            s.handle(InputEvent::MouseMove {
                pos: Point::new(60.0, 30.0),
                mods: m,
            });
            s.handle(InputEvent::MouseMove {
                pos: Point::new(100.0, 100.0),
                mods: m,
            });
            s.handle(InputEvent::MouseUp {
                pos: Point::new(100.0, 100.0),
                button: Button::Left,
                mods: m,
            });
        }
        s.handle(InputEvent::KeyDown {
            key: Key::Char('y'),
            mods: Mods {
                shift: true,
                ..Mods::NONE
            },
        });
        s.handle(InputEvent::MouseDown {
            pos: Point::new(5.0, 60.0),
            button: Button::Left,
            mods: Mods::NONE,
        });
        s.handle(InputEvent::MouseMove {
            pos: Point::new(110.0, 60.0),
            mods: Mods::NONE,
        });
        c.render(&s, true);
        assert_eq!(s.canvas.items().len(), 4);
    }

    #[test]
    fn whiteboard_and_png_export() {
        let mut c = Compositor::new(checker(16, 16), None);
        let mut s = Session::new(SessionKind::Draw, 16.0, 16.0, Point::new(0.0, 0.0), cfg());
        s.handle(InputEvent::KeyDown {
            key: Key::Char('k'),
            mods: Mods::NONE,
        });
        c.render(&s, false);
        assert_eq!(px(&c, 8, 0), [24, 24, 24, 255]);
        let png = encode_png(&c.frame_image()).unwrap();
        assert_eq!(&png[1..4], b"PNG");
    }

    #[test]
    fn crop_clips_to_bounds() {
        let img = checker(10, 10);
        let r = img.crop(PixelRect {
            x: 8,
            y: 8,
            w: 5,
            h: 5,
        });
        assert_eq!((r.width, r.height, r.bgra.len()), (2, 2, 16));
        let r = img.crop(PixelRect {
            x: 50,
            y: 0,
            w: 5,
            h: 5,
        });
        assert_eq!(r.width, 0);
    }

    #[test]
    fn snip_overlay_dims_outside_selection() {
        let img = Image {
            width: 50,
            height: 50,
            bgra: vec![200; 50 * 50 * 4],
        };
        let mut c = Compositor::new(img, None);
        let mut s = Session::new(
            SessionKind::Snip(SnipPurpose::Copy),
            50.0,
            50.0,
            Point::new(0.0, 0.0),
            cfg(),
        );
        s.handle(InputEvent::MouseDown {
            pos: Point::new(10.0, 10.0),
            button: Button::Left,
            mods: Mods::NONE,
        });
        s.handle(InputEvent::MouseMove {
            pos: Point::new(40.0, 40.0),
            mods: Mods::NONE,
        });
        c.render(&s, true);
        assert_eq!(px(&c, 25, 25), [200, 200, 200, 255]);
        assert!(px(&c, 2, 2)[0] < 150);
    }

    #[test]
    fn timer_renders_without_font() {
        let mut pm = new_pixmap(100, 60);
        render_timer(
            &mut pm,
            None,
            None,
            &TimerView {
                remaining: "01:00",
                fraction: 0.5,
                paused: false,
                expired: false,
                hint: "",
            },
        );
        // metade esquerda da barra preenchida em branco
        let y = (60.0 * 0.66) as u32 + 2;
        let i = ((y * 100 + 25) * 4) as usize;
        assert_eq!(pm.data()[i], 255);
    }
}
