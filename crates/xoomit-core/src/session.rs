//! Máquina de estados de uma **sessão de overlay**.
//!
//! Uma sessão começa quando o usuário aciona Zoom (Ctrl+1), Desenhar (Ctrl+2)
//! ou Recorte (Ctrl+6) e termina quando ele sai (Esc / botão direito).
//! O backend de plataforma:
//!
//! 1. captura a tela do monitor sob o cursor;
//! 2. abre uma janela de tela cheia;
//! 3. converte eventos nativos em [`InputEvent`] e chama [`Session::handle`];
//! 4. obedece à [`Response`] (redesenhar, sair, copiar, salvar...).
//!
//! Toda a lógica de interação fica aqui, portanto é idêntica no Windows e no
//! macOS e é testável sem abrir janelas.

use crate::annotation::{Background, Canvas, Item, ShapeKind, Stroke, TextItem};
use crate::color::{Color, color_for_key};
use crate::geometry::{Point, Rect};
use crate::zoom::{ZoomAnimation, ZoomView};
use std::time::{Duration, Instant};

/// Teclas relevantes para as sessões (independentes de plataforma).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Escape,
    Enter,
    Backspace,
    Space,
    Tab,
    Up,
    Down,
    Left,
    Right,
    /// Letra ou dígito, sempre em minúscula.
    Char(char),
    Other,
}

/// Estado dos modificadores. `meta` = tecla Windows / Command.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

impl Mods {
    pub const NONE: Mods = Mods {
        ctrl: false,
        shift: false,
        alt: false,
        meta: false,
    };
    /// Modificador "principal" de atalhos de edição: Ctrl no Windows, Ctrl ou Cmd no macOS.
    pub fn primary(&self) -> bool {
        self.ctrl || self.meta
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

#[derive(Clone, Debug, PartialEq)]
pub enum InputEvent {
    MouseMove {
        pos: Point,
        mods: Mods,
    },
    MouseDown {
        pos: Point,
        button: Button,
        mods: Mods,
    },
    MouseUp {
        pos: Point,
        button: Button,
        mods: Mods,
    },
    /// `notches` > 0 = roda para cima.
    Wheel {
        pos: Point,
        notches: f32,
        mods: Mods,
    },
    KeyDown {
        key: Key,
        mods: Mods,
    },
    KeyUp {
        key: Key,
        mods: Mods,
    },
    /// Caractere de texto já traduzido pelo layout de teclado do sistema.
    Text(char),
    /// Pulso de relógio enquanto [`Session::needs_ticks`] for verdadeiro.
    Tick(Instant),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionKind {
    /// Zoom estático (Ctrl+1): começa visualizando, clique esquerdo passa a desenhar.
    Zoom,
    /// Desenhar sem zoom (Ctrl+2).
    Draw,
    /// Seleção de região (Ctrl+6 e variantes).
    Snip(SnipPurpose),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnipPurpose {
    /// Copiar a região para a área de transferência.
    Copy,
    /// Salvar a região em PNG (e copiar).
    Save,
    /// Gravar vídeo desta região.
    Record,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Mode {
    /// Navegando no zoom (sem desenhar).
    Viewing,
    /// Desenhando. A vista de zoom fica travada.
    Drawing,
    /// Digitando texto.
    Typing(TextItem),
    /// Selecionando uma região (sessão de recorte).
    Selecting { anchor: Option<Point> },
}

/// Pedido feito pela sessão ao backend.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// Copiar a imagem atualmente exibida (zoom + anotações).
    CopyFrame,
    /// Salvar a imagem atualmente exibida em PNG.
    SaveFrame,
    /// Região escolhida na sessão de recorte (coordenadas do overlay).
    Region { rect: Rect, purpose: SnipPurpose },
}

/// Formato de cursor que o backend deve exibir.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorStyle {
    Arrow,
    Crosshair,
    /// Oculto: o renderizador desenha a "ponta da caneta".
    Hidden,
    IBeam,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Response {
    pub redraw: bool,
    pub exit: bool,
    pub request: Option<Request>,
}

impl Response {
    fn redraw() -> Self {
        Self {
            redraw: true,
            ..Default::default()
        }
    }
    fn exit() -> Self {
        Self {
            exit: true,
            ..Default::default()
        }
    }
    fn request(r: Request) -> Self {
        Self {
            request: Some(r),
            ..Default::default()
        }
    }
}

/// Ferramenta atual.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolState {
    pub color: Color,
    pub width: f32,
    pub highlighter: bool,
    pub font_size: f32,
    pub eraser: bool,
}

/// Parâmetros vindos das preferências.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionConfig {
    pub initial_level: f32,
    pub zoom_step: f32,
    pub animate: bool,
    pub animation: Duration,
    pub color: Color,
    pub width: f32,
    pub font_size: f32,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            initial_level: 2.0,
            zoom_step: 1.25,
            animate: true,
            animation: Duration::from_millis(160),
            color: crate::color::PALETTE[0].color,
            width: 5.0,
            font_size: 36.0,
        }
    }
}

pub const MIN_WIDTH: f32 = 1.0;
pub const MAX_WIDTH: f32 = 80.0;
pub const MIN_FONT: f32 = 8.0;
pub const MAX_FONT: f32 = 300.0;

#[derive(Clone, Debug)]
pub struct Session {
    pub kind: SessionKind,
    pub mode: Mode,
    pub view: ZoomView,
    pub canvas: Canvas,
    pub tool: ToolState,
    /// Traço em andamento (botão esquerdo pressionado).
    pub active: Option<Stroke>,
    /// Última posição conhecida do mouse.
    pub pointer: Point,
    animation: Option<ZoomAnimation>,
    cfg: SessionConfig,
    tab_down: bool,
    /// Caractere da tecla que acabou de abrir o modo texto ("t"): o evento
    /// `Text` correspondente que o sistema envia em seguida deve ser ignorado.
    swallow_text: Option<char>,
}

impl Session {
    /// Cria uma sessão para um monitor de `w` x `h` pixels com o cursor em `cursor`.
    pub fn new(kind: SessionKind, w: f32, h: f32, cursor: Point, cfg: SessionConfig) -> Self {
        let start_level = match kind {
            SessionKind::Zoom if cfg.animate => 1.0,
            SessionKind::Zoom => cfg.initial_level,
            _ => 1.0,
        };
        let animation = (kind == SessionKind::Zoom && cfg.animate).then(|| ZoomAnimation {
            from: 1.0,
            to: cfg
                .initial_level
                .clamp(crate::zoom::MIN_LEVEL, crate::zoom::MAX_LEVEL),
            start: Instant::now(),
            duration: cfg.animation,
        });
        let mode = match kind {
            SessionKind::Zoom => Mode::Viewing,
            SessionKind::Draw => Mode::Drawing,
            SessionKind::Snip(_) => Mode::Selecting { anchor: None },
        };
        Self {
            kind,
            mode,
            view: ZoomView::new(w, h, start_level, cursor),
            canvas: Canvas::default(),
            tool: ToolState {
                color: cfg.color,
                width: cfg.width.clamp(MIN_WIDTH, MAX_WIDTH),
                highlighter: false,
                font_size: cfg.font_size.clamp(MIN_FONT, MAX_FONT),
                eraser: false,
            },
            active: None,
            pointer: cursor,
            animation,
            cfg,
            tab_down: false,
            swallow_text: None,
        }
    }

    /// Cria uma sessão de zoom já em modo desenho num nível fixo
    /// (usado para "desenhar sobre o Live Zoom").
    pub fn new_zoom_drawing(w: f32, h: f32, cursor: Point, level: f32, cfg: SessionConfig) -> Self {
        let mut s = Self::new(
            SessionKind::Zoom,
            w,
            h,
            cursor,
            SessionConfig {
                animate: false,
                ..cfg
            },
        );
        s.view.set_level(level);
        s.mode = Mode::Drawing;
        s
    }

    /// O backend deve enviar [`InputEvent::Tick`] (~60 Hz) enquanto isto for verdadeiro.
    pub fn needs_ticks(&self) -> bool {
        self.animation.is_some()
    }

    pub fn cursor_style(&self) -> CursorStyle {
        match self.mode {
            Mode::Viewing => CursorStyle::Arrow,
            Mode::Drawing => CursorStyle::Hidden,
            Mode::Typing(_) => CursorStyle::IBeam,
            Mode::Selecting { .. } => CursorStyle::Crosshair,
        }
    }

    /// Retângulo de seleção atual (sessão de recorte).
    pub fn selection(&self) -> Option<Rect> {
        match self.mode {
            Mode::Selecting { anchor: Some(a) } => Some(Rect::from_points(a, self.pointer)),
            _ => None,
        }
    }

    pub fn is_drawing_mode(&self) -> bool {
        matches!(self.mode, Mode::Drawing | Mode::Typing(_))
    }

    /// Processa um evento e diz ao backend o que fazer.
    pub fn handle(&mut self, ev: InputEvent) -> Response {
        match ev {
            InputEvent::Tick(now) => self.tick(now),
            InputEvent::KeyUp { key: Key::Tab, .. } => {
                self.tab_down = false;
                Response::default()
            }
            InputEvent::KeyUp { .. } => Response::default(),
            InputEvent::KeyDown { key: Key::Tab, .. } => {
                self.tab_down = true;
                Response::default()
            }
            InputEvent::Text(c)
                if self
                    .swallow_text
                    .take()
                    .is_some_and(|s| s.eq_ignore_ascii_case(&c)) =>
            {
                Response::default()
            }
            other => match self.mode.clone() {
                Mode::Viewing => self.on_viewing(other),
                Mode::Drawing => self.on_drawing(other),
                Mode::Typing(t) => self.on_typing(other, t),
                Mode::Selecting { anchor } => self.on_selecting(other, anchor),
            },
        }
    }

    fn tick(&mut self, now: Instant) -> Response {
        if let Some(a) = &self.animation {
            let (lvl, done) = a.level_at(now);
            self.view.set_level(lvl);
            if done {
                self.animation = None;
            }
            return Response::redraw();
        }
        Response::default()
    }

    fn zoom_steps(&mut self, steps: f32) -> Response {
        let target = match &self.animation {
            Some(a) => {
                let mut v = self.view.clone();
                v.set_level(a.to);
                v.stepped_level(steps, self.cfg.zoom_step)
            }
            None => self.view.stepped_level(steps, self.cfg.zoom_step),
        };
        if self.cfg.animate {
            self.animation = Some(ZoomAnimation {
                from: self.view.level,
                to: target,
                start: Instant::now(),
                duration: self.cfg.animation,
            });
        } else {
            self.view.set_level(target);
        }
        Response::redraw()
    }

    /// Teclas comuns a visualização e desenho.
    fn common_keys(&mut self, key: Key, mods: Mods) -> Option<Response> {
        match key {
            Key::Char('c') if mods.primary() => Some(Response::request(Request::CopyFrame)),
            Key::Char('s') if mods.primary() => Some(Response::request(Request::SaveFrame)),
            _ => None,
        }
    }

    fn on_viewing(&mut self, ev: InputEvent) -> Response {
        match ev {
            InputEvent::MouseMove { pos, .. } => {
                self.pointer = pos;
                self.view.set_cursor(pos);
                Response::redraw()
            }
            InputEvent::Wheel { notches, pos, .. } => {
                self.pointer = pos;
                self.view.set_cursor(pos);
                self.zoom_steps(notches.signum())
            }
            InputEvent::MouseDown {
                button: Button::Left,
                pos,
                mods,
            } => {
                // Primeiro clique trava a vista e começa a desenhar.
                self.finish_animation();
                self.mode = Mode::Drawing;
                self.on_drawing(InputEvent::MouseDown {
                    button: Button::Left,
                    pos,
                    mods,
                })
            }
            InputEvent::MouseDown {
                button: Button::Right,
                ..
            } => Response::exit(),
            InputEvent::KeyDown { key, mods } => {
                if let Some(r) = self.common_keys(key, mods) {
                    return r;
                }
                match key {
                    Key::Escape => Response::exit(),
                    Key::Up => self.zoom_steps(1.0),
                    Key::Down => self.zoom_steps(-1.0),
                    // Teclas de desenho entram no modo desenho automaticamente.
                    Key::Char(c) if !mods.primary() && is_drawing_key(c) => {
                        self.finish_animation();
                        self.mode = Mode::Drawing;
                        self.on_drawing(InputEvent::KeyDown { key, mods })
                    }
                    _ => Response::default(),
                }
            }
            _ => Response::default(),
        }
    }

    fn finish_animation(&mut self) {
        if let Some(a) = self.animation.take() {
            self.view.set_level(a.to);
        }
    }

    fn shape_for(&self, mods: Mods, fallback: ShapeKind) -> ShapeKind {
        match (mods.primary(), mods.shift, self.tab_down) {
            (true, true, _) => ShapeKind::Arrow,
            (true, false, _) => ShapeKind::Rectangle,
            (false, true, _) => ShapeKind::Line,
            (false, false, true) => ShapeKind::Ellipse,
            _ => fallback,
        }
    }

    fn leave_drawing(&mut self) -> Response {
        if self.kind == SessionKind::Zoom {
            // Volta para a navegação de zoom; anotações em coordenadas de tela
            // deixariam de coincidir com a imagem, então são descartadas.
            self.active = None;
            self.canvas.reset();
            self.tool.eraser = false;
            self.mode = Mode::Viewing;
            self.view.set_cursor(self.pointer);
            Response::redraw()
        } else {
            Response::exit()
        }
    }

    fn on_drawing(&mut self, ev: InputEvent) -> Response {
        match ev {
            InputEvent::MouseDown {
                button: Button::Left,
                pos,
                mods,
            } => {
                self.pointer = pos;
                if self.tool.eraser {
                    self.canvas.erase_at(pos, 6.0);
                    return Response::redraw();
                }
                self.active = Some(Stroke {
                    kind: self.shape_for(mods, ShapeKind::Freehand),
                    color: self.tool.color,
                    width: self.tool.width,
                    highlighter: self.tool.highlighter,
                    points: vec![pos, pos],
                });
                Response::redraw()
            }
            InputEvent::MouseMove { pos, mods } => {
                self.pointer = pos;
                let tab = self.tab_down;
                if let Some(s) = &mut self.active {
                    if s.kind == ShapeKind::Freehand {
                        if s.end().distance(pos) >= 0.75 {
                            s.points.push(pos);
                        }
                    } else {
                        // Permite trocar a forma enquanto arrasta, como no ZoomIt.
                        let start = s.start();
                        s.kind = match (mods.primary(), mods.shift, tab) {
                            (true, true, _) => ShapeKind::Arrow,
                            (true, false, _) => ShapeKind::Rectangle,
                            (false, true, _) => ShapeKind::Line,
                            (false, false, true) => ShapeKind::Ellipse,
                            _ => s.kind,
                        };
                        s.points = vec![start, pos];
                    }
                }
                Response::redraw()
            }
            InputEvent::MouseUp {
                button: Button::Left,
                pos,
                ..
            } => {
                self.pointer = pos;
                if let Some(s) = self.active.take() {
                    if !s.is_degenerate() {
                        self.canvas.push(Item::Stroke(s));
                    }
                }
                Response::redraw()
            }
            InputEvent::MouseDown {
                button: Button::Right,
                ..
            } => self.leave_drawing(),
            InputEvent::Wheel { notches, pos, .. } => {
                self.pointer = pos;
                self.tool.width = (self.tool.width
                    + notches.signum() * width_step(self.tool.width))
                .clamp(MIN_WIDTH, MAX_WIDTH);
                Response::redraw()
            }
            InputEvent::KeyDown { key, mods } => {
                if let Some(r) = self.common_keys(key, mods) {
                    return r;
                }
                match key {
                    Key::Escape => self.leave_drawing(),
                    Key::Char('z') if mods.primary() => {
                        self.canvas.undo();
                        Response::redraw()
                    }
                    Key::Up => {
                        self.tool.width =
                            (self.tool.width + width_step(self.tool.width)).min(MAX_WIDTH);
                        Response::redraw()
                    }
                    Key::Down => {
                        self.tool.width =
                            (self.tool.width - width_step(self.tool.width)).max(MIN_WIDTH);
                        Response::redraw()
                    }
                    Key::Char(c) if !mods.primary() && !mods.alt => self.drawing_char(c, mods),
                    _ => Response::default(),
                }
            }
            _ => Response::default(),
        }
    }

    fn drawing_char(&mut self, c: char, mods: Mods) -> Response {
        if let Some(color) = color_for_key(c) {
            self.tool.color = color;
            self.tool.highlighter = mods.shift;
            self.tool.eraser = false;
            return Response::redraw();
        }
        match c {
            'e' => self.canvas.clear(),
            'w' => self
                .canvas
                .set_background(toggle(self.canvas.background, Background::Whiteboard)),
            'k' => self
                .canvas
                .set_background(toggle(self.canvas.background, Background::Blackboard)),
            'd' => self.tool.eraser = !self.tool.eraser,
            't' => {
                self.active = None;
                self.tool.eraser = false;
                self.mode = Mode::Typing(self.new_text(self.pointer));
                self.swallow_text = Some('t');
            }
            _ => return Response::default(),
        }
        Response::redraw()
    }

    fn new_text(&self, pos: Point) -> TextItem {
        TextItem {
            pos,
            text: String::new(),
            size: self.tool.font_size,
            color: self.tool.color,
        }
    }

    fn commit_text(&mut self, t: TextItem) {
        if !t.text.trim().is_empty() {
            self.canvas.push(Item::Text(t));
        }
    }

    fn on_typing(&mut self, ev: InputEvent, mut t: TextItem) -> Response {
        match ev {
            InputEvent::Text(c) if !c.is_control() => {
                t.text.push(c);
                self.mode = Mode::Typing(t);
                Response::redraw()
            }
            InputEvent::KeyDown {
                key: Key::Backspace,
                ..
            } => {
                t.text.pop();
                self.mode = Mode::Typing(t);
                Response::redraw()
            }
            InputEvent::KeyDown {
                key: Key::Enter, ..
            } => {
                t.text.push('\n');
                self.mode = Mode::Typing(t);
                Response::redraw()
            }
            InputEvent::KeyDown {
                key: Key::Escape, ..
            }
            | InputEvent::MouseDown {
                button: Button::Right,
                ..
            } => {
                self.commit_text(t);
                self.mode = Mode::Drawing;
                Response::redraw()
            }
            InputEvent::KeyDown { key: Key::Up, .. } => self.resize_text(t, 1.0),
            InputEvent::KeyDown { key: Key::Down, .. } => self.resize_text(t, -1.0),
            InputEvent::Wheel { notches, .. } => self.resize_text(t, notches.signum()),
            InputEvent::KeyDown {
                key: Key::Char('z'),
                mods,
            } if mods.primary() => {
                // Desfaz: primeiro descarta o texto em edição, depois o histórico.
                if t.text.is_empty() {
                    self.canvas.undo();
                } else {
                    t.text.clear();
                }
                self.mode = Mode::Typing(t);
                Response::redraw()
            }
            InputEvent::KeyDown { key, mods }
                if mods.primary() && matches!(key, Key::Char('c') | Key::Char('s')) =>
            {
                self.mode = Mode::Typing(t);
                self.common_keys(key, mods).unwrap_or_default()
            }
            InputEvent::MouseDown {
                button: Button::Left,
                pos,
                ..
            } => {
                // Clique confirma o texto atual e reposiciona.
                self.commit_text(t);
                self.pointer = pos;
                self.mode = Mode::Typing(self.new_text(pos));
                Response::redraw()
            }
            InputEvent::MouseMove { pos, .. } => {
                self.pointer = pos;
                self.mode = Mode::Typing(t);
                Response::default()
            }
            _ => {
                self.mode = Mode::Typing(t);
                Response::default()
            }
        }
    }

    fn resize_text(&mut self, mut t: TextItem, dir: f32) -> Response {
        let step = (t.size * 0.1).max(2.0);
        t.size = (t.size + dir * step).clamp(MIN_FONT, MAX_FONT);
        self.tool.font_size = t.size;
        self.mode = Mode::Typing(t);
        Response::redraw()
    }

    fn on_selecting(&mut self, ev: InputEvent, anchor: Option<Point>) -> Response {
        let SessionKind::Snip(purpose) = self.kind else {
            return Response::exit();
        };
        match ev {
            InputEvent::MouseDown {
                button: Button::Left,
                pos,
                ..
            } => {
                self.pointer = pos;
                self.mode = Mode::Selecting { anchor: Some(pos) };
                Response::redraw()
            }
            InputEvent::MouseMove { pos, .. } => {
                self.pointer = pos;
                Response::redraw()
            }
            InputEvent::MouseUp {
                button: Button::Left,
                pos,
                ..
            } => {
                self.pointer = pos;
                let Some(a) = anchor else {
                    return Response::default();
                };
                let rect = Rect::from_points(a, pos);
                if rect.w < 2.0 || rect.h < 2.0 {
                    self.mode = Mode::Selecting { anchor: None };
                    return Response::redraw();
                }
                Response {
                    exit: true,
                    redraw: false,
                    request: Some(Request::Region { rect, purpose }),
                }
            }
            InputEvent::MouseDown {
                button: Button::Right,
                ..
            }
            | InputEvent::KeyDown {
                key: Key::Escape, ..
            } => Response::exit(),
            _ => Response::default(),
        }
    }
}

fn toggle(current: Background, wanted: Background) -> Background {
    if current == wanted {
        Background::Snapshot
    } else {
        wanted
    }
}

fn width_step(w: f32) -> f32 {
    if w < 10.0 { 1.0 } else { 2.0 }
}

fn is_drawing_key(c: char) -> bool {
    color_for_key(c).is_some() || matches!(c, 'e' | 'w' | 'k' | 't' | 'd')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> SessionConfig {
        SessionConfig {
            animate: false,
            ..Default::default()
        }
    }
    fn p(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }
    fn key(c: char) -> InputEvent {
        InputEvent::KeyDown {
            key: Key::Char(c),
            mods: Mods::NONE,
        }
    }
    fn drag(s: &mut Session, a: Point, b: Point, mods: Mods) {
        s.handle(InputEvent::MouseDown {
            pos: a,
            button: Button::Left,
            mods,
        });
        s.handle(InputEvent::MouseMove { pos: b, mods });
        s.handle(InputEvent::MouseUp {
            pos: b,
            button: Button::Left,
            mods,
        });
    }

    #[test]
    fn zoom_session_wheel_changes_level() {
        let mut s = Session::new(SessionKind::Zoom, 1000.0, 800.0, p(500.0, 400.0), cfg());
        assert_eq!(s.view.level, 2.0);
        assert!(
            s.handle(InputEvent::Wheel {
                pos: p(500.0, 400.0),
                notches: 1.0,
                mods: Mods::NONE
            })
            .redraw
        );
        assert!((s.view.level - 2.5).abs() < 1e-4);
        s.handle(InputEvent::KeyDown {
            key: Key::Down,
            mods: Mods::NONE,
        });
        assert!((s.view.level - 2.0).abs() < 1e-4);
    }

    #[test]
    fn zoom_animation_needs_ticks_until_done() {
        let mut s = Session::new(
            SessionKind::Zoom,
            100.0,
            100.0,
            p(0.0, 0.0),
            SessionConfig::default(),
        );
        assert!(s.needs_ticks());
        assert_eq!(s.view.level, 1.0);
        s.handle(InputEvent::Tick(Instant::now() + Duration::from_secs(1)));
        assert!(!s.needs_ticks());
        assert_eq!(s.view.level, 2.0);
    }

    #[test]
    fn left_click_in_zoom_enters_drawing_and_locks_view() {
        let mut s = Session::new(SessionKind::Zoom, 1000.0, 800.0, p(100.0, 100.0), cfg());
        let before = s.view.source_rect();
        drag(&mut s, p(10.0, 10.0), p(200.0, 200.0), Mods::NONE);
        assert_eq!(s.mode, Mode::Drawing);
        assert_eq!(
            s.view.source_rect(),
            before,
            "vista não pode mudar ao desenhar"
        );
        assert_eq!(s.canvas.items().len(), 1);
        // Esc volta a navegar e limpa as anotações
        let r = s.handle(InputEvent::KeyDown {
            key: Key::Escape,
            mods: Mods::NONE,
        });
        assert!(!r.exit);
        assert_eq!(s.mode, Mode::Viewing);
        assert!(s.canvas.is_empty());
        assert!(
            s.handle(InputEvent::KeyDown {
                key: Key::Escape,
                mods: Mods::NONE
            })
            .exit
        );
    }

    #[test]
    fn modifiers_select_shapes() {
        let mut s = Session::new(SessionKind::Draw, 1000.0, 800.0, p(0.0, 0.0), cfg());
        let ctrl = Mods {
            ctrl: true,
            ..Mods::NONE
        };
        let shift = Mods {
            shift: true,
            ..Mods::NONE
        };
        let both = Mods {
            ctrl: true,
            shift: true,
            ..Mods::NONE
        };
        drag(&mut s, p(0.0, 0.0), p(50.0, 50.0), shift);
        drag(&mut s, p(0.0, 0.0), p(50.0, 50.0), ctrl);
        drag(&mut s, p(0.0, 0.0), p(50.0, 50.0), both);
        s.handle(InputEvent::KeyDown {
            key: Key::Tab,
            mods: Mods::NONE,
        });
        drag(&mut s, p(0.0, 0.0), p(50.0, 50.0), Mods::NONE);
        s.handle(InputEvent::KeyUp {
            key: Key::Tab,
            mods: Mods::NONE,
        });
        drag(&mut s, p(0.0, 0.0), p(50.0, 50.0), Mods::NONE);
        let kinds: Vec<ShapeKind> = s
            .canvas
            .items()
            .iter()
            .map(|i| match i {
                Item::Stroke(st) => st.kind,
                _ => panic!(),
            })
            .collect();
        assert_eq!(
            kinds,
            vec![
                ShapeKind::Line,
                ShapeKind::Rectangle,
                ShapeKind::Arrow,
                ShapeKind::Ellipse,
                ShapeKind::Freehand
            ]
        );
    }

    #[test]
    fn click_without_drag_discards_shape_but_keeps_dot() {
        let mut s = Session::new(SessionKind::Draw, 100.0, 100.0, p(0.0, 0.0), cfg());
        let ctrl = Mods {
            ctrl: true,
            ..Mods::NONE
        };
        s.handle(InputEvent::MouseDown {
            pos: p(5.0, 5.0),
            button: Button::Left,
            mods: ctrl,
        });
        s.handle(InputEvent::MouseUp {
            pos: p(5.0, 5.0),
            button: Button::Left,
            mods: ctrl,
        });
        assert!(s.canvas.is_empty());
        s.handle(InputEvent::MouseDown {
            pos: p(5.0, 5.0),
            button: Button::Left,
            mods: Mods::NONE,
        });
        s.handle(InputEvent::MouseUp {
            pos: p(5.0, 5.0),
            button: Button::Left,
            mods: Mods::NONE,
        });
        assert_eq!(s.canvas.items().len(), 1);
    }

    #[test]
    fn colors_highlighter_width_undo_clear_boards() {
        let mut s = Session::new(SessionKind::Draw, 100.0, 100.0, p(0.0, 0.0), cfg());
        s.handle(key('g'));
        assert_eq!(s.tool.color, crate::color::PALETTE[1].color);
        assert!(!s.tool.highlighter);
        s.handle(InputEvent::KeyDown {
            key: Key::Char('y'),
            mods: Mods {
                shift: true,
                ..Mods::NONE
            },
        });
        assert!(s.tool.highlighter);
        let w = s.tool.width;
        s.handle(InputEvent::Wheel {
            pos: p(0.0, 0.0),
            notches: 1.0,
            mods: Mods::NONE,
        });
        assert!(s.tool.width > w);
        drag(&mut s, p(0.0, 0.0), p(30.0, 30.0), Mods::NONE);
        assert!(matches!(&s.canvas.items()[0], Item::Stroke(st) if st.highlighter));
        s.handle(InputEvent::KeyDown {
            key: Key::Char('z'),
            mods: Mods {
                ctrl: true,
                ..Mods::NONE
            },
        });
        assert!(s.canvas.is_empty());
        s.handle(key('w'));
        assert_eq!(s.canvas.background, Background::Whiteboard);
        s.handle(key('k'));
        assert_eq!(s.canvas.background, Background::Blackboard);
        s.handle(key('k'));
        assert_eq!(s.canvas.background, Background::Snapshot);
        drag(&mut s, p(0.0, 0.0), p(30.0, 30.0), Mods::NONE);
        s.handle(key('e'));
        assert!(s.canvas.is_empty());
    }

    #[test]
    fn eraser_removes_item_under_click() {
        let mut s = Session::new(SessionKind::Draw, 100.0, 100.0, p(0.0, 0.0), cfg());
        drag(
            &mut s,
            p(0.0, 10.0),
            p(90.0, 10.0),
            Mods {
                shift: true,
                ..Mods::NONE
            },
        );
        s.handle(key('d'));
        assert!(s.tool.eraser);
        s.handle(InputEvent::MouseDown {
            pos: p(45.0, 11.0),
            button: Button::Left,
            mods: Mods::NONE,
        });
        assert!(s.canvas.is_empty());
    }

    #[test]
    fn typing_text() {
        let mut s = Session::new(SessionKind::Draw, 500.0, 500.0, p(20.0, 30.0), cfg());
        s.handle(key('t'));
        assert_eq!(s.cursor_style(), CursorStyle::IBeam);
        // O sistema envia o caractere 't' logo após o KeyDown: deve ser ignorado.
        s.handle(InputEvent::Text('t'));
        for c in "Olá\u{8}".chars() {
            s.handle(InputEvent::Text(c)); // \u{8} (controle) é ignorado
        }
        s.handle(InputEvent::KeyDown {
            key: Key::Backspace,
            mods: Mods::NONE,
        });
        s.handle(InputEvent::KeyDown {
            key: Key::Enter,
            mods: Mods::NONE,
        });
        s.handle(InputEvent::Text('x'));
        s.handle(InputEvent::KeyDown {
            key: Key::Escape,
            mods: Mods::NONE,
        });
        assert_eq!(s.mode, Mode::Drawing);
        match &s.canvas.items()[0] {
            Item::Text(t) => {
                assert_eq!(t.text, "Ol\nx");
                assert_eq!(t.pos, p(20.0, 30.0));
            }
            _ => panic!(),
        }
        // Texto vazio não é salvo
        s.handle(key('t'));
        s.handle(InputEvent::KeyDown {
            key: Key::Escape,
            mods: Mods::NONE,
        });
        assert_eq!(s.canvas.items().len(), 1);
    }

    #[test]
    fn copy_and_save_requests() {
        let mut s = Session::new(SessionKind::Zoom, 100.0, 100.0, p(0.0, 0.0), cfg());
        let ctrl = Mods {
            ctrl: true,
            ..Mods::NONE
        };
        assert_eq!(
            s.handle(InputEvent::KeyDown {
                key: Key::Char('c'),
                mods: ctrl
            })
            .request,
            Some(Request::CopyFrame)
        );
        assert_eq!(
            s.handle(InputEvent::KeyDown {
                key: Key::Char('s'),
                mods: ctrl
            })
            .request,
            Some(Request::SaveFrame)
        );
    }

    #[test]
    fn snip_selection_produces_region() {
        let mut s = Session::new(
            SessionKind::Snip(SnipPurpose::Copy),
            100.0,
            100.0,
            p(0.0, 0.0),
            cfg(),
        );
        s.handle(InputEvent::MouseDown {
            pos: p(50.0, 60.0),
            button: Button::Left,
            mods: Mods::NONE,
        });
        s.handle(InputEvent::MouseMove {
            pos: p(10.0, 20.0),
            mods: Mods::NONE,
        });
        assert_eq!(s.selection(), Some(Rect::new(10.0, 20.0, 40.0, 40.0)));
        let r = s.handle(InputEvent::MouseUp {
            pos: p(10.0, 20.0),
            button: Button::Left,
            mods: Mods::NONE,
        });
        assert!(r.exit);
        assert_eq!(
            r.request,
            Some(Request::Region {
                rect: Rect::new(10.0, 20.0, 40.0, 40.0),
                purpose: SnipPurpose::Copy
            })
        );
    }

    #[test]
    fn tiny_snip_is_ignored_and_escape_cancels() {
        let mut s = Session::new(
            SessionKind::Snip(SnipPurpose::Save),
            100.0,
            100.0,
            p(0.0, 0.0),
            cfg(),
        );
        s.handle(InputEvent::MouseDown {
            pos: p(5.0, 5.0),
            button: Button::Left,
            mods: Mods::NONE,
        });
        let r = s.handle(InputEvent::MouseUp {
            pos: p(6.0, 6.0),
            button: Button::Left,
            mods: Mods::NONE,
        });
        assert!(!r.exit && r.request.is_none());
        assert!(
            s.handle(InputEvent::KeyDown {
                key: Key::Escape,
                mods: Mods::NONE
            })
            .exit
        );
    }

    #[test]
    fn zoom_drawing_constructor() {
        let s =
            Session::new_zoom_drawing(1000.0, 800.0, p(10.0, 10.0), 3.0, SessionConfig::default());
        assert_eq!(s.mode, Mode::Drawing);
        assert_eq!(s.view.level, 3.0);
        assert!(!s.needs_ticks());
    }
}
