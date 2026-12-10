//! Renderização de texto: os contornos dos glifos (TrueType/OpenType, lidos
//! pelo `ab_glyph`) são convertidos em caminhos vetoriais e preenchidos pelo
//! tiny-skia com anti-aliasing. Assim o texto escala para qualquer tamanho e a
//! mesma implementação serve Windows e macOS.
//!
//! A fonte vem de um arquivo do sistema (ex.: `C:\Windows\Fonts\segoeui.ttf`,
//! `/System/Library/Fonts/Helvetica.ttc`); o backend resolve o caminho.

use ab_glyph::{Font, FontArc, GlyphId, OutlineCurve};
use rustzoom_core::color::Color;
use std::sync::{Arc, OnceLock};
use tiny_skia::{FillRule, PathBuilder, Pixmap, Transform};

/// Fonte carregada (barata de clonar).
#[derive(Clone)]
pub struct FontHandle {
    font: FontArc,
    pub path: Arc<str>,
}

impl std::fmt::Debug for FontHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FontHandle({})", self.path)
    }
}

impl FontHandle {
    /// Carrega um arquivo .ttf/.otf, ou a primeira fonte de uma coleção .ttc.
    pub fn load(path: &std::path::Path) -> Result<FontHandle, String> {
        let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let font = FontArc::try_from_vec(data.clone())
            .or_else(|_| ab_glyph::FontVec::try_from_vec_and_index(data, 0).map(FontArc::new))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(FontHandle {
            font,
            path: Arc::from(path.display().to_string()),
        })
    }

    fn scale(&self, size: f32) -> f32 {
        scale_of(&self.font, size)
    }

    /// Fonte e glifo para `c`: a fonte escolhida, ou uma fonte de reserva do
    /// sistema quando ela não tem o caractere (ex.: a Helvetica do macOS não
    /// tem as setas ↑↓←→, que apareciam como quadradinhos).
    fn resolve(&self, c: char) -> (&FontArc, GlyphId) {
        let id = self.font.glyph_id(c);
        if id.0 != 0 || c.is_whitespace() || c.is_control() {
            return (&self.font, id);
        }
        fallback_fonts()
            .iter()
            .map(|f| (f, f.glyph_id(c)))
            .find(|(_, g)| g.0 != 0)
            .unwrap_or((&self.font, id))
    }
}

// `size` = tamanho "em" em pixels (como o tamanho de fonte em CSS).
fn scale_of(font: &FontArc, size: f32) -> f32 {
    size / font.units_per_em().unwrap_or(1000.0).max(1.0)
}

/// Fontes de reserva com boa cobertura de símbolos, carregadas só na
/// primeira vez que faltar um glifo (algumas têm dezenas de MB).
fn fallback_fonts() -> &'static [FontArc] {
    static FALLBACKS: OnceLock<Vec<FontArc>> = OnceLock::new();
    FALLBACKS.get_or_init(|| {
        let candidates: &[&str] = if cfg!(windows) {
            &[
                "C:\\Windows\\Fonts\\segoeui.ttf",
                "C:\\Windows\\Fonts\\seguisym.ttf",
                "C:\\Windows\\Fonts\\arial.ttf",
            ]
        } else if cfg!(target_os = "macos") {
            &[
                "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
                "/System/Library/Fonts/Apple Symbols.ttf",
                "/System/Library/Fonts/Menlo.ttc",
            ]
        } else {
            &[
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                "/usr/share/fonts/dejavu/DejaVuSans.ttf",
                "/usr/share/fonts/TTF/DejaVuSans.ttf",
                "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
                "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
                "/usr/share/fonts/noto/NotoSansSymbols2-Regular.ttf",
            ]
        };
        candidates
            .iter()
            .filter_map(|p| FontHandle::load(std::path::Path::new(p)).ok())
            .map(|h| h.font)
            .collect()
    })
}

/// Altura de linha = 1,25 × tamanho (igual ao modelo do núcleo).
pub const LINE_SPACING: f32 = 1.25;

/// Percorre os glifos de uma linha chamando `visit(fonte, glifo, x, escala)`
/// com o avanço (e o kerning entre glifos da mesma fonte) já aplicados.
/// Retorna a largura da linha.
fn layout_line(
    f: &FontHandle,
    line: &str,
    size: f32,
    mut visit: impl FnMut(&FontArc, GlyphId, f32, f32),
) -> f32 {
    let mut pen = 0.0;
    let mut prev: Option<(*const FontArc, GlyphId)> = None;
    for c in line.chars() {
        let (font, id) = f.resolve(c);
        let s = scale_of(font, size);
        if let Some((pf, pid)) = prev {
            if std::ptr::eq(pf, font) {
                pen += font.kern_unscaled(pid, id) * s;
            }
        }
        visit(font, id, pen, s);
        pen += font.h_advance_unscaled(id) * s;
        prev = Some((font as *const FontArc, id));
    }
    pen
}

fn line_width(f: &FontHandle, line: &str, size: f32) -> f32 {
    layout_line(f, line, size, |_, _, _, _| {})
}

/// Largura e altura do bloco de texto (multilinha).
pub fn measure(f: &FontHandle, text: &str, size: f32) -> (f32, f32) {
    let lines: Vec<&str> = text.split('\n').collect();
    let w = lines
        .iter()
        .map(|l| line_width(f, l, size))
        .fold(0.0, f32::max);
    (w, lines.len() as f32 * size * LINE_SPACING)
}

/// Posição (x, topo) do cursor de texto ao final de `text`.
pub fn caret_position(f: &FontHandle, text: &str, x: f32, y: f32, size: f32) -> (f32, f32) {
    let lines: Vec<&str> = text.split('\n').collect();
    let last = lines.last().copied().unwrap_or("");
    (
        x + line_width(f, last, size),
        y + (lines.len() as f32 - 1.0) * size * LINE_SPACING,
    )
}

/// Desenha texto com o canto superior esquerdo em (x, y). Retorna (largura, altura).
pub fn draw_text(
    pm: &mut Pixmap,
    f: &FontHandle,
    text: &str,
    x: f32,
    y: f32,
    size: f32,
    color: Color,
) -> (f32, f32) {
    let s = f.scale(size);
    // Centraliza o glifo verticalmente na linha de 1,25 em.
    let ascent =
        f.font.ascent_unscaled() * s + (size * LINE_SPACING - f.font.height_unscaled() * s) / 2.0;
    let mut pb = PathBuilder::new();
    for (li, line) in text.split('\n').enumerate() {
        let baseline = y + ascent + li as f32 * size * LINE_SPACING;
        layout_line(f, line, size, |font, id, pen, gs| {
            if let Some(outline) = font.outline(id) {
                append_outline(&mut pb, &outline.curves, x + pen, baseline, gs);
            }
        });
    }
    if let Some(path) = pb.finish() {
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(crate::paint_color(color));
        paint.anti_alias = true;
        pm.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    measure(f, text, size)
}

fn append_outline(pb: &mut PathBuilder, curves: &[OutlineCurve], ox: f32, baseline: f32, s: f32) {
    // Coordenadas da fonte têm y para cima; a tela tem y para baixo.
    let tx = |p: ab_glyph::Point| (ox + p.x * s, baseline - p.y * s);
    let mut last_end: Option<ab_glyph::Point> = None;
    for c in curves {
        let start = match c {
            OutlineCurve::Line(a, _)
            | OutlineCurve::Quad(a, _, _)
            | OutlineCurve::Cubic(a, _, _, _) => *a,
        };
        if last_end.is_none_or(|e| (e.x - start.x).abs() > 1e-3 || (e.y - start.y).abs() > 1e-3) {
            if last_end.is_some() {
                pb.close();
            }
            let (x, y) = tx(start);
            pb.move_to(x, y);
        }
        match c {
            OutlineCurve::Line(_, b) => {
                let (x, y) = tx(*b);
                pb.line_to(x, y);
                last_end = Some(*b);
            }
            OutlineCurve::Quad(_, b, e) => {
                let (bx, by) = tx(*b);
                let (x, y) = tx(*e);
                pb.quad_to(bx, by, x, y);
                last_end = Some(*e);
            }
            OutlineCurve::Cubic(_, b, c2, e) => {
                let (bx, by) = tx(*b);
                let (cx, cy) = tx(*c2);
                let (x, y) = tx(*e);
                pb.cubic_to(bx, by, cx, cy, x, y);
                last_end = Some(*e);
            }
        }
    }
    if last_end.is_some() {
        pb.close();
    }
}

/// Procura uma fonte padrão conhecida do sistema (para testes e fallback).
pub fn default_system_font() -> Option<FontHandle> {
    let candidates: &[&str] = if cfg!(windows) {
        &[
            "C:\\Windows\\Fonts\\segoeui.ttf",
            "C:\\Windows\\Fonts\\arial.ttf",
        ]
    } else if cfg!(target_os = "macos") {
        &[
            "/System/Library/Fonts/Helvetica.ttc",
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/Library/Fonts/Arial.ttf",
        ]
    } else {
        // Caminhos usuais em Debian/Ubuntu, Fedora, Arch e openSUSE.
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/google-noto/NotoSans-Regular.ttf",
        ]
    };
    candidates
        .iter()
        .find_map(|p| FontHandle::load(std::path::Path::new(p)).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_text_with_system_font_when_available() {
        let Some(font) = default_system_font() else {
            eprintln!("nenhuma fonte do sistema encontrada; teste ignorado");
            return;
        };
        let mut pm = Pixmap::new(200, 60).unwrap();
        let (w, h) = draw_text(
            &mut pm,
            &font,
            "RustZoom",
            5.0,
            5.0,
            32.0,
            Color::rgb(255, 0, 0),
        );
        assert!(w > 60.0 && w < 200.0, "largura {w}");
        assert!((h - 32.0 * LINE_SPACING).abs() < 0.01);
        let painted = pm.data().chunks_exact(4).filter(|p| p[3] > 0).count();
        assert!(painted > 200, "pixels pintados: {painted}");
        let (w2, h2) = measure(&font, "a\nbb", 20.0);
        assert!(w2 > 0.0 && (h2 - 50.0).abs() < 0.01);
        let (cx, cy) = caret_position(&font, "a\n", 10.0, 10.0, 20.0);
        assert_eq!((cx, cy), (10.0, 35.0));
    }

    #[test]
    fn missing_glyphs_use_a_fallback_font() {
        let Some(font) = default_system_font() else {
            return;
        };
        if font.font.glyph_id('↑').0 != 0 || fallback_fonts().is_empty() {
            return; // a fonte principal já tem setas, ou não há reserva no sistema
        }
        let (f, id) = font.resolve('↑');
        assert_ne!(id.0, 0, "seta deveria vir de uma fonte de reserva");
        assert!(!std::ptr::eq(f, &font.font));
        assert_eq!(font.resolve('a').1, font.font.glyph_id('a'));
    }
}
