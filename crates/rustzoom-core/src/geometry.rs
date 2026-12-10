//! Tipos geométricos simples em `f32`.
//!
//! Convenção: todas as coordenadas de uma sessão estão em **pixels físicos do
//! monitor** onde o overlay está aberto, com origem no canto superior esquerdo
//! desse monitor. A conversão de coordenadas lógicas (DPI/Retina) para físicas
//! é responsabilidade do backend de plataforma.

/// Ponto 2D.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn distance(self, o: Point) -> f32 {
        ((self.x - o.x).powi(2) + (self.y - o.y).powi(2)).sqrt()
    }
}

/// Retângulo com origem no canto superior esquerdo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    /// Retângulo normalizado (largura/altura não negativas) entre dois cantos.
    pub fn from_points(a: Point, b: Point) -> Self {
        Self {
            x: a.x.min(b.x),
            y: a.y.min(b.y),
            w: (a.x - b.x).abs(),
            h: (a.y - b.y).abs(),
        }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.right() && p.y < self.bottom()
    }
    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }
    /// Expande o retângulo em `d` pixels em todas as direções.
    pub fn inflate(&self, d: f32) -> Rect {
        Rect::new(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
    /// Interseção com `[0,w)x[0,h)` arredondada para pixels inteiros.
    pub fn clamp_to_pixels(&self, w: u32, h: u32) -> PixelRect {
        let x0 = self.x.floor().clamp(0.0, w as f32) as u32;
        let y0 = self.y.floor().clamp(0.0, h as f32) as u32;
        let x1 = self.right().ceil().clamp(0.0, w as f32) as u32;
        let y1 = self.bottom().ceil().clamp(0.0, h as f32) as u32;
        PixelRect {
            x: x0,
            y: y0,
            w: x1.saturating_sub(x0),
            h: y1.saturating_sub(y0),
        }
    }
}

/// Retângulo em pixels inteiros (para recortes de imagem).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PixelRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// Distância de um ponto a um segmento.
pub fn distance_to_segment(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    if len2 <= f32::EPSILON {
        return p.distance(a);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0);
    p.distance(Point::new(a.x + t * dx, a.y + t * dy))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_from_points_is_normalized() {
        let r = Rect::from_points(Point::new(10.0, 20.0), Point::new(2.0, 5.0));
        assert_eq!(r, Rect::new(2.0, 5.0, 8.0, 15.0));
        assert!(r.contains(Point::new(2.0, 5.0)));
        assert!(!r.contains(Point::new(10.0, 20.0)));
    }

    #[test]
    fn clamp_to_pixels_clips_to_image() {
        let r = Rect::new(-5.0, 10.2, 30.0, 500.0);
        assert_eq!(
            r.clamp_to_pixels(20, 100),
            PixelRect {
                x: 0,
                y: 10,
                w: 20,
                h: 90
            }
        );
        assert_eq!(Rect::new(50.0, 50.0, 5.0, 5.0).clamp_to_pixels(10, 10).w, 0);
    }

    #[test]
    fn segment_distance() {
        let a = Point::new(0.0, 0.0);
        let b = Point::new(10.0, 0.0);
        assert_eq!(distance_to_segment(Point::new(5.0, 3.0), a, b), 3.0);
        assert_eq!(distance_to_segment(Point::new(-4.0, 3.0), a, b), 5.0);
        assert_eq!(distance_to_segment(Point::new(1.0, 1.0), a, a), 2f32.sqrt());
    }
}
