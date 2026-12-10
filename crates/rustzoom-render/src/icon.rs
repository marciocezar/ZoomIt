//! Ícone **original** do RustZoom, desenhado em código (vetorial), para não
//! depender de nenhum recurso de terceiros.
//!
//! Desenho: quadrado arredondado azul-petróleo, lente de lupa branca com um
//! traço laranja (anotação) dentro e cabo na diagonal. A variante
//! `Recording` acrescenta um ponto vermelho (estado de gravação na bandeja).

use crate::{Image, encode_png, paint_color};
use rustzoom_core::color::Color;
use tiny_skia::{FillRule, LineCap, Paint, PathBuilder, Pixmap, Stroke, Transform};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconVariant {
    Normal,
    Recording,
    /// Versão monocromática (template) para a barra de menus do macOS.
    Template,
}

fn paint(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(paint_color(c));
    p.anti_alias = true;
    p
}

/// Desenha o ícone em `size` x `size` pixels (BGRA pré-multiplicado).
pub fn draw_icon(size: u32, variant: IconVariant) -> Pixmap {
    let mut pm = Pixmap::new(size, size).unwrap();
    let s = size as f32 / 64.0; // desenho em grade de 64x64
    let t = Transform::from_scale(s, s);
    let template = variant == IconVariant::Template;
    let fg = if template {
        Color::rgb(0, 0, 0)
    } else {
        Color::rgb(255, 255, 255)
    };

    if !template {
        let mut bg = PathBuilder::new();
        let (r, x0, y0, x1, y1) = (12.0, 2.0, 2.0, 62.0, 62.0);
        bg.move_to(x0 + r, y0);
        bg.line_to(x1 - r, y0);
        bg.quad_to(x1, y0, x1, y0 + r);
        bg.line_to(x1, y1 - r);
        bg.quad_to(x1, y1, x1 - r, y1);
        bg.line_to(x0 + r, y1);
        bg.quad_to(x0, y1, x0, y1 - r);
        bg.line_to(x0, y0 + r);
        bg.quad_to(x0, y0, x0 + r, y0);
        bg.close();
        if let Some(p) = bg.finish() {
            pm.fill_path(
                &p,
                &paint(Color::rgb(18, 84, 110)),
                FillRule::Winding,
                t,
                None,
            );
        }
    }

    // Cabo da lupa
    let mut handle = PathBuilder::new();
    handle.move_to(39.0, 39.0);
    handle.line_to(54.0, 54.0);
    if let Some(p) = handle.finish() {
        let st = Stroke {
            width: 9.0,
            line_cap: LineCap::Round,
            ..Default::default()
        };
        pm.stroke_path(&p, &paint(fg), &st, t, None);
    }
    // Lente
    let mut lens = PathBuilder::new();
    lens.push_circle(27.0, 27.0, 16.0);
    if let Some(p) = lens.finish() {
        if !template {
            pm.fill_path(
                &p,
                &paint(Color::rgb(220, 240, 248)),
                FillRule::Winding,
                t,
                None,
            );
        }
        let st = Stroke {
            width: 6.0,
            ..Default::default()
        };
        pm.stroke_path(&p, &paint(fg), &st, t, None);
    }
    // Traço de anotação dentro da lente
    let mut ink = PathBuilder::new();
    ink.move_to(18.0, 31.0);
    ink.quad_to(23.0, 20.0, 27.0, 28.0);
    ink.quad_to(31.0, 35.0, 36.0, 23.0);
    if let Some(p) = ink.finish() {
        let st = Stroke {
            width: 4.0,
            line_cap: LineCap::Round,
            ..Default::default()
        };
        let c = if template {
            Color::rgb(0, 0, 0)
        } else {
            Color::rgb(255, 120, 0)
        };
        pm.stroke_path(&p, &paint(c), &st, t, None);
    }
    if variant == IconVariant::Recording {
        let mut dot = PathBuilder::new();
        dot.push_circle(50.0, 14.0, 11.0);
        if let Some(p) = dot.finish() {
            pm.fill_path(
                &p,
                &paint(Color::rgb(255, 255, 255)),
                FillRule::Winding,
                t,
                None,
            );
        }
        let mut dot = PathBuilder::new();
        dot.push_circle(50.0, 14.0, 8.5);
        if let Some(p) = dot.finish() {
            pm.fill_path(
                &p,
                &paint(Color::rgb(230, 20, 20)),
                FillRule::Winding,
                t,
                None,
            );
        }
    }
    pm
}

/// BGRA **não** pré-multiplicado (formato esperado por `CreateIconIndirect`).
pub fn icon_bgra_straight(size: u32, variant: IconVariant) -> Vec<u8> {
    let pm = draw_icon(size, variant);
    let mut out = pm.data().to_vec();
    for px in out.chunks_exact_mut(4) {
        let a = px[3] as u32;
        if a > 0 && a < 255 {
            for c in &mut px[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    out
}

/// PNG do ícone num tamanho.
pub fn icon_png(size: u32, variant: IconVariant) -> Vec<u8> {
    let pm = draw_icon(size, variant);
    encode_png(&Image {
        width: size,
        height: size,
        bgra: pm.data().to_vec(),
    })
    .expect("png")
}

/// Arquivo .ico com várias resoluções, cada uma armazenada como PNG
/// (formato suportado desde o Windows Vista).
pub fn build_ico(sizes: &[u32]) -> Vec<u8> {
    let images: Vec<(u32, Vec<u8>)> = sizes
        .iter()
        .map(|&s| (s, icon_png(s, IconVariant::Normal)))
        .collect();
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes()); // reservado
    out.extend_from_slice(&1u16.to_le_bytes()); // tipo: ícone
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (s, data) in &images {
        let dim = if *s >= 256 { 0u8 } else { *s as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes()); // planos
        out.extend_from_slice(&32u16.to_le_bytes()); // bits por pixel
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in images {
        out.extend_from_slice(&data);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_has_transparent_corners_and_opaque_center() {
        let pm = draw_icon(64, IconVariant::Normal);
        assert_eq!(pm.pixel(0, 0).unwrap().alpha(), 0);
        assert_eq!(pm.pixel(27, 27).unwrap().alpha(), 255);
    }

    #[test]
    fn ico_header_is_valid() {
        let ico = build_ico(&[16, 32, 256]);
        assert_eq!(&ico[0..6], &[0, 0, 1, 0, 3, 0]);
        assert_eq!(ico[6], 16);
        assert_eq!(ico[6 + 32], 0); // 256 => 0
        let off = u32::from_le_bytes(ico[18..22].try_into().unwrap()) as usize;
        assert_eq!(&ico[off + 1..off + 4], b"PNG");
    }
}
