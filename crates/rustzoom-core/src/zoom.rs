//! Matemática do zoom estático centrado no cursor.
//!
//! O modelo é o mesmo para Windows e macOS: temos uma imagem congelada do
//! monitor (tamanho `screen_w` x `screen_h`) e mostramos um retângulo-fonte
//! dessa imagem ampliado `level` vezes para ocupar a tela inteira.
//!
//! O retângulo-fonte é escolhido de forma que **o ponto da imagem sob o cursor
//! continue sob o cursor** após a ampliação:
//!
//! ```text
//! origem_fonte = cursor * (1 - 1/level)
//! ```
//!
//! Assim, mover o mouse até a borda da tela revela a borda da imagem — o que dá
//! a sensação de "panorâmica" sem nenhum estado extra.

use crate::geometry::{Point, Rect};
use std::time::{Duration, Instant};

pub const MIN_LEVEL: f32 = 1.0;
pub const MAX_LEVEL: f32 = 32.0;

#[derive(Clone, Debug, PartialEq)]
pub struct ZoomView {
    pub screen_w: f32,
    pub screen_h: f32,
    /// Fator de ampliação (1.0 = sem zoom).
    pub level: f32,
    /// Posição do cursor em pixels de tela.
    pub cursor: Point,
}

impl ZoomView {
    pub fn new(screen_w: f32, screen_h: f32, level: f32, cursor: Point) -> Self {
        let mut v = Self {
            screen_w,
            screen_h,
            level: 1.0,
            cursor,
        };
        v.set_level(level);
        v.set_cursor(cursor);
        v
    }

    pub fn set_level(&mut self, level: f32) {
        self.level = if level.is_finite() {
            level.clamp(MIN_LEVEL, MAX_LEVEL)
        } else {
            MIN_LEVEL
        };
    }

    pub fn set_cursor(&mut self, p: Point) {
        self.cursor = Point::new(p.x.clamp(0.0, self.screen_w), p.y.clamp(0.0, self.screen_h));
    }

    /// Retângulo da imagem original que está visível.
    pub fn source_rect(&self) -> Rect {
        let sw = self.screen_w / self.level;
        let sh = self.screen_h / self.level;
        let x = (self.cursor.x * (1.0 - 1.0 / self.level)).clamp(0.0, self.screen_w - sw);
        let y = (self.cursor.y * (1.0 - 1.0 / self.level)).clamp(0.0, self.screen_h - sh);
        Rect::new(x, y, sw, sh)
    }

    /// Converte um ponto de tela para coordenadas da imagem original.
    pub fn screen_to_source(&self, p: Point) -> Point {
        let s = self.source_rect();
        Point::new(s.x + p.x / self.level, s.y + p.y / self.level)
    }

    /// Converte um ponto da imagem original para coordenadas de tela.
    pub fn source_to_screen(&self, p: Point) -> Point {
        let s = self.source_rect();
        Point::new((p.x - s.x) * self.level, (p.y - s.y) * self.level)
    }

    /// Próximo nível ao aplicar `steps` passos (positivo = aproxima) com fator `step`.
    pub fn stepped_level(&self, steps: f32, step: f32) -> f32 {
        (self.level * step.max(1.01).powf(steps)).clamp(MIN_LEVEL, MAX_LEVEL)
    }
}

/// Animação linear (com suavização) entre dois níveis de zoom.
#[derive(Clone, Debug)]
pub struct ZoomAnimation {
    pub from: f32,
    pub to: f32,
    pub start: Instant,
    pub duration: Duration,
}

impl ZoomAnimation {
    /// Nível no instante `now` e se a animação terminou.
    pub fn level_at(&self, now: Instant) -> (f32, bool) {
        if self.duration.is_zero() {
            return (self.to, true);
        }
        let t = (now.saturating_duration_since(self.start).as_secs_f32()
            / self.duration.as_secs_f32())
        .clamp(0.0, 1.0);
        // ease-out cúbico
        let e = 1.0 - (1.0 - t).powi(3);
        (self.from + (self.to - self.from) * e, t >= 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_point_is_fixed_under_zoom() {
        for &(cx, cy) in &[(0.0, 0.0), (960.0, 540.0), (1919.0, 1079.0), (300.0, 900.0)] {
            let v = ZoomView::new(1920.0, 1080.0, 4.0, Point::new(cx, cy));
            let src = v.screen_to_source(Point::new(cx, cy));
            assert!(
                (src.x - cx).abs() < 1e-3 && (src.y - cy).abs() < 1e-3,
                "{cx},{cy} -> {src:?}"
            );
        }
    }

    #[test]
    fn source_rect_stays_inside_image() {
        let v = ZoomView::new(1920.0, 1080.0, 2.0, Point::new(5000.0, -10.0));
        let s = v.source_rect();
        assert!(s.x >= 0.0 && s.y >= 0.0);
        assert!(s.right() <= 1920.0 + 1e-3 && s.bottom() <= 1080.0 + 1e-3);
        assert_eq!(s.w, 960.0);
    }

    #[test]
    fn level_one_is_identity() {
        let v = ZoomView::new(800.0, 600.0, 1.0, Point::new(123.0, 456.0));
        assert_eq!(v.source_rect(), Rect::new(0.0, 0.0, 800.0, 600.0));
        let p = Point::new(10.0, 20.0);
        assert_eq!(v.source_to_screen(v.screen_to_source(p)), p);
    }

    #[test]
    fn roundtrip_conversion() {
        let v = ZoomView::new(2560.0, 1440.0, 3.0, Point::new(700.0, 300.0));
        let p = Point::new(100.0, 1000.0);
        let q = v.source_to_screen(v.screen_to_source(p));
        assert!((p.x - q.x).abs() < 1e-3 && (p.y - q.y).abs() < 1e-3);
    }

    #[test]
    fn level_is_clamped_and_stepped() {
        let mut v = ZoomView::new(100.0, 100.0, 100.0, Point::default());
        assert_eq!(v.level, MAX_LEVEL);
        v.set_level(f32::NAN);
        assert_eq!(v.level, MIN_LEVEL);
        v.set_level(2.0);
        assert!((v.stepped_level(1.0, 1.25) - 2.5).abs() < 1e-5);
        assert_eq!(v.stepped_level(-100.0, 1.25), MIN_LEVEL);
    }

    #[test]
    fn animation_reaches_target() {
        let start = Instant::now();
        let a = ZoomAnimation {
            from: 1.0,
            to: 2.0,
            start,
            duration: Duration::from_millis(100),
        };
        let (mid, done) = a.level_at(start + Duration::from_millis(50));
        assert!(mid > 1.5 && mid < 2.0 && !done);
        assert_eq!(a.level_at(start + Duration::from_millis(200)), (2.0, true));
    }
}
