//! Modelo de anotações: traços livres, formas, texto, fundo (quadro branco /
//! quadro negro) e histórico para desfazer.
//!
//! As anotações vivem em **coordenadas de tela do overlay**. Elas nunca tocam a
//! janela de outros aplicativos: são apenas dados desenhados pelo renderizador
//! na camada própria do RustZoom.

use crate::color::Color;
use crate::geometry::{Point, Rect, distance_to_segment};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    /// Caneta livre (lista de pontos).
    Freehand,
    /// Linha reta (Shift + arrastar).
    Line,
    /// Retângulo (Ctrl + arrastar).
    Rectangle,
    /// Elipse (Tab + arrastar).
    Ellipse,
    /// Seta (Ctrl+Shift + arrastar). A ponta fica no ponto final.
    Arrow,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub kind: ShapeKind,
    pub color: Color,
    pub width: f32,
    /// Marca-texto: desenhado em modo de mistura "multiply".
    pub highlighter: bool,
    /// Para `Freehand`: todos os pontos. Para as formas: `[início, fim]`.
    pub points: Vec<Point>,
}

impl Stroke {
    pub fn start(&self) -> Point {
        self.points[0]
    }
    pub fn end(&self) -> Point {
        *self.points.last().unwrap()
    }
    /// Caixa envolvente (sem a espessura).
    pub fn bounds(&self) -> Rect {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in &self.points {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }

    /// Teste de acerto aproximado usado pela borracha.
    pub fn hit(&self, p: Point, tolerance: f32) -> bool {
        let tol = self.width / 2.0 + tolerance;
        match self.kind {
            ShapeKind::Freehand => {
                if self.points.len() == 1 {
                    return p.distance(self.points[0]) <= tol;
                }
                self.points
                    .windows(2)
                    .any(|w| distance_to_segment(p, w[0], w[1]) <= tol)
            }
            ShapeKind::Line | ShapeKind::Arrow => {
                distance_to_segment(p, self.start(), self.end()) <= tol
            }
            ShapeKind::Rectangle => {
                let r = Rect::from_points(self.start(), self.end());
                let c = [
                    Point::new(r.x, r.y),
                    Point::new(r.right(), r.y),
                    Point::new(r.right(), r.bottom()),
                    Point::new(r.x, r.bottom()),
                ];
                (0..4).any(|i| distance_to_segment(p, c[i], c[(i + 1) % 4]) <= tol)
            }
            ShapeKind::Ellipse => {
                let r = Rect::from_points(self.start(), self.end());
                let (cx, cy, rx, ry) = (r.x + r.w / 2.0, r.y + r.h / 2.0, r.w / 2.0, r.h / 2.0);
                let pts: Vec<Point> = (0..=64)
                    .map(|i| {
                        let a = i as f32 / 64.0 * std::f32::consts::TAU;
                        Point::new(cx + rx * a.cos(), cy + ry * a.sin())
                    })
                    .collect();
                pts.windows(2)
                    .any(|w| distance_to_segment(p, w[0], w[1]) <= tol)
            }
        }
    }

    /// Uma forma é descartada se o usuário apenas clicou sem arrastar
    /// (exceto a caneta livre, onde um clique vira um ponto).
    pub fn is_degenerate(&self) -> bool {
        self.kind != ShapeKind::Freehand && self.start().distance(self.end()) < 2.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextItem {
    /// Canto superior esquerdo da primeira linha.
    pub pos: Point,
    pub text: String,
    /// Altura da linha em pixels.
    pub size: f32,
    pub color: Color,
}

impl TextItem {
    /// Caixa aproximada (largura média de 0,55 em por caractere).
    pub fn approx_bounds(&self) -> Rect {
        let lines: Vec<&str> = self.text.split('\n').collect();
        let max_chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
        Rect::new(
            self.pos.x,
            self.pos.y,
            max_chars * self.size * 0.55,
            lines.len() as f32 * self.size * 1.25,
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Stroke(Stroke),
    Text(TextItem),
}

impl Item {
    pub fn hit(&self, p: Point, tolerance: f32) -> bool {
        match self {
            Item::Stroke(s) => s.hit(p, tolerance),
            Item::Text(t) => t.approx_bounds().inflate(tolerance).contains(p),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Background {
    /// A imagem capturada da tela (com ou sem zoom).
    Snapshot,
    /// Quadro branco.
    Whiteboard,
    /// Quadro negro.
    Blackboard,
}

/// Uma operação no histórico, para que "desfazer" também desfaça a borracha
/// e o "apagar tudo".
#[derive(Clone, Debug, PartialEq)]
enum Op {
    Added,
    Removed(usize, Item),
    Cleared(Vec<Item>),
}

/// Conjunto de anotações de uma sessão.
#[derive(Clone, Debug)]
pub struct Canvas {
    items: Vec<Item>,
    history: Vec<Op>,
    pub background: Background,
    /// Incrementado a cada mudança: permite ao renderizador reaproveitar cache.
    revision: u64,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            history: Vec::new(),
            background: Background::Snapshot,
            revision: 0,
        }
    }
}

impl Canvas {
    pub fn items(&self) -> &[Item] {
        &self.items
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn push(&mut self, item: Item) {
        self.items.push(item);
        self.history.push(Op::Added);
        self.touch();
    }

    /// Desfaz a última operação. Retorna `false` se não havia nada a desfazer.
    pub fn undo(&mut self) -> bool {
        let Some(op) = self.history.pop() else {
            return false;
        };
        match op {
            Op::Added => {
                self.items.pop();
            }
            Op::Removed(i, item) => self.items.insert(i.min(self.items.len()), item),
            Op::Cleared(items) => self.items = items,
        }
        self.touch();
        true
    }

    /// Apaga tudo (pode ser desfeito).
    pub fn clear(&mut self) {
        if self.items.is_empty() {
            return;
        }
        let items = std::mem::take(&mut self.items);
        self.history.push(Op::Cleared(items));
        self.touch();
    }

    /// Remove o item mais recente sob `p` (borracha). Retorna `true` se removeu.
    pub fn erase_at(&mut self, p: Point, tolerance: f32) -> bool {
        if let Some(i) = self.items.iter().rposition(|it| it.hit(p, tolerance)) {
            let item = self.items.remove(i);
            self.history.push(Op::Removed(i, item));
            self.touch();
            return true;
        }
        false
    }

    pub fn set_background(&mut self, bg: Background) {
        if self.background != bg {
            self.background = bg;
            self.touch();
        }
    }

    /// Descarta tudo, inclusive o histórico (usado ao sair do modo desenho).
    pub fn reset(&mut self) {
        self.items.clear();
        self.history.clear();
        self.background = Background::Snapshot;
        self.touch();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Color;

    fn line(a: (f32, f32), b: (f32, f32), kind: ShapeKind) -> Item {
        Item::Stroke(Stroke {
            kind,
            color: Color::rgb(255, 0, 0),
            width: 4.0,
            highlighter: false,
            points: vec![Point::new(a.0, a.1), Point::new(b.0, b.1)],
        })
    }

    #[test]
    fn undo_add_erase_and_clear() {
        let mut c = Canvas::default();
        assert!(!c.undo());
        c.push(line((0.0, 0.0), (100.0, 0.0), ShapeKind::Line));
        c.push(line((0.0, 50.0), (100.0, 50.0), ShapeKind::Line));
        assert_eq!(c.items().len(), 2);

        assert!(c.erase_at(Point::new(50.0, 1.0), 2.0));
        assert_eq!(c.items().len(), 1);
        assert!(!c.erase_at(Point::new(50.0, 25.0), 2.0));

        c.clear();
        assert!(c.is_empty());
        assert!(c.undo()); // desfaz clear
        assert_eq!(c.items().len(), 1);
        assert!(c.undo()); // desfaz borracha
        assert_eq!(c.items().len(), 2);
        assert!(matches!(&c.items()[0], Item::Stroke(s) if s.start().y == 0.0));
        assert!(c.undo());
        assert!(c.undo());
        assert!(c.is_empty());
    }

    #[test]
    fn revision_changes_on_every_mutation() {
        let mut c = Canvas::default();
        let r0 = c.revision();
        c.push(line((0.0, 0.0), (1.0, 1.0), ShapeKind::Line));
        let r1 = c.revision();
        c.set_background(Background::Whiteboard);
        assert!(r0 != r1 && r1 != c.revision());
    }

    #[test]
    fn hit_tests() {
        let rect = line((10.0, 10.0), (110.0, 60.0), ShapeKind::Rectangle);
        assert!(rect.hit(Point::new(10.0, 30.0), 1.0));
        assert!(!rect.hit(Point::new(60.0, 35.0), 1.0)); // centro vazio
        let ell = line((0.0, 0.0), (100.0, 100.0), ShapeKind::Ellipse);
        assert!(ell.hit(Point::new(100.0, 50.0), 1.0));
        assert!(!ell.hit(Point::new(50.0, 50.0), 1.0));
        let t = Item::Text(TextItem {
            pos: Point::new(0.0, 0.0),
            text: "abc\nde".into(),
            size: 20.0,
            color: Color::rgb(0, 0, 0),
        });
        assert!(t.hit(Point::new(5.0, 30.0), 0.0));
        assert!(!t.hit(Point::new(200.0, 5.0), 0.0));
    }

    #[test]
    fn degenerate_shapes() {
        let Item::Stroke(s) = line((5.0, 5.0), (5.5, 5.0), ShapeKind::Rectangle) else {
            unreachable!()
        };
        assert!(s.is_degenerate());
        let Item::Stroke(f) = line((5.0, 5.0), (5.0, 5.0), ShapeKind::Freehand) else {
            unreachable!()
        };
        assert!(!f.is_degenerate());
    }
}
