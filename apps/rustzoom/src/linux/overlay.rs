//! Overlay de tela cheia no Linux: uma janela X11 do tamanho do monitor que
//! - apresenta o quadro BGRA do `rustzoom-render` com `PutImage`;
//! - converte eventos X11 (teclado, mouse, roda) em `InputEvent`s do núcleo.
//!
//! Em sessões X11 a janela é *override-redirect* (o gerenciador de janelas
//! não a decora nem anima) e o RustZoom captura teclado e ponteiro
//! (`GrabKeyboard`/`GrabPointer`). No Wayland (XWayland) janelas
//! override-redirect não recebem foco de forma confiável, então a janela é
//! normal com `_NET_WM_STATE_FULLSCREEN` + `ABOVE` e o compositor a foca.
//!
//! Coordenadas: o núcleo usa pixels com origem no canto superior esquerdo do
//! monitor — as mesmas de `event_x/event_y` do X11, sem conversão.

use super::keysym;
use super::x11::{MonRect, X, XResult, err};
use rustzoom_core::session::{
    Button, CursorStyle, InputEvent, Key, Mods, Request, Session, SessionKind, SnipPurpose,
};
use rustzoom_core::timer::{BreakTimer, TimerCommand, format_mmss};
use rustzoom_render::{Compositor, FontHandle, Image, RawPixmap, TimerView, render_timer};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, CreateGCAux, CreateWindowAux,
    EventMask, Gcontext, GrabMode, GrabStatus, InputFocus, KeyButMask, PropMode, Window,
    WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

const SESSION_TICK: Duration = Duration::from_millis(16);
const TIMER_TICK: Duration = Duration::from_millis(250);

// A variante Session é a comum; caixa extra não traz benefício aqui.
#[allow(clippy::large_enum_variant)]
pub enum Content {
    Session {
        session: Session,
        comp: Compositor,
    },
    Timer {
        background: RawPixmap,
        target: RawPixmap,
        font: Option<FontHandle>,
        alerted: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveKind {
    Zoom,
    Draw,
    Snip,
    Timer,
}

/// Efeitos que o aplicativo executa depois de um evento do overlay.
pub enum After {
    Close,
    Copy(Image),
    Save(Image),
    /// Gravar esta região (coordenadas da tela X).
    Record(MonRect),
    TimerHidden,
    TimerCancelled,
    Sound,
}

pub struct Overlay {
    pub win: Window,
    gc: Gcontext,
    pub rect: MonRect,
    pub content: Content,
    dirty: bool,
    cursor: Option<CursorStyle>,
    next_tick: Option<Instant>,
    dead_key: Option<u32>,
    grabbed: bool,
    pub capture_dir: PathBuf,
    pub play_sound: bool,
}

impl Overlay {
    pub fn open(
        x: &mut X,
        rect: MonRect,
        content: Content,
        capture_dir: PathBuf,
        play_sound: bool,
    ) -> XResult<Overlay> {
        let c = &x.conn;
        let win = c.generate_id().map_err(err)?;
        let mask = EventMask::KEY_PRESS
            | EventMask::KEY_RELEASE
            | EventMask::BUTTON_PRESS
            | EventMask::BUTTON_RELEASE
            | EventMask::POINTER_MOTION
            | EventMask::EXPOSURE
            | EventMask::STRUCTURE_NOTIFY
            | EventMask::FOCUS_CHANGE;
        // Sem fundo: o servidor não pinta a janela de preto antes do primeiro
        // quadro (a captura é idêntica ao que já está na tela).
        let aux = CreateWindowAux::new()
            .event_mask(mask)
            .background_pixmap(x11rb::NONE)
            .border_pixel(0)
            .override_redirect(u32::from(!x.wayland));
        c.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            win,
            x.root,
            rect.x as i16,
            rect.y as i16,
            rect.w as u16,
            rect.h as u16,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &aux,
        )
        .map_err(err)?
        .check()
        .map_err(err)?;
        let a = &x.atoms;
        let _ = c.change_property8(
            PropMode::REPLACE,
            win,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            b"RustZoom",
        );
        let _ = c.change_property8(
            PropMode::REPLACE,
            win,
            a._NET_WM_NAME,
            a.UTF8_STRING,
            b"RustZoom",
        );
        let _ = c.change_property8(
            PropMode::REPLACE,
            win,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            b"rustzoom\0RustZoom\0",
        );
        let _ = c.change_property32(
            PropMode::REPLACE,
            win,
            a.WM_PROTOCOLS,
            AtomEnum::ATOM,
            &[a.WM_DELETE_WINDOW],
        );
        if x.wayland {
            let _ = c.change_property32(
                PropMode::REPLACE,
                win,
                a._NET_WM_STATE,
                AtomEnum::ATOM,
                &[
                    a._NET_WM_STATE_FULLSCREEN,
                    a._NET_WM_STATE_ABOVE,
                    a._NET_WM_STATE_SKIP_TASKBAR,
                ],
            );
            // Sem decorações (flags = MWM_HINTS_DECORATIONS, decorations = 0).
            let _ = c.change_property32(
                PropMode::REPLACE,
                win,
                a._MOTIF_WM_HINTS,
                a._MOTIF_WM_HINTS,
                &[2, 0, 0, 0, 0],
            );
            let _ = c.change_property32(
                PropMode::REPLACE,
                win,
                a._NET_WM_BYPASS_COMPOSITOR,
                AtomEnum::CARDINAL,
                &[1],
            );
        }
        let gc = c.generate_id().map_err(err)?;
        c.create_gc(gc, win, &CreateGCAux::new().graphics_exposures(0))
            .map_err(err)?;
        c.map_window(win).map_err(err)?;
        c.flush().map_err(err)?;
        let needs_ticks =
            matches!(&content, Content::Session { session, .. } if session.needs_ticks());
        let is_timer = matches!(content, Content::Timer { .. });
        let now = Instant::now();
        let mut ov = Overlay {
            win,
            gc,
            rect,
            content,
            dirty: true,
            cursor: None,
            next_tick: if needs_ticks {
                Some(now + SESSION_TICK)
            } else if is_timer {
                Some(now + TIMER_TICK)
            } else {
                None
            },
            dead_key: None,
            grabbed: false,
            capture_dir,
            play_sound,
        };
        ov.apply_cursor(x);
        Ok(ov)
    }

    pub fn close(self, x: &X) {
        let c = &x.conn;
        if self.grabbed {
            let _ = c.ungrab_keyboard(x11rb::CURRENT_TIME);
            let _ = c.ungrab_pointer(x11rb::CURRENT_TIME);
        }
        let _ = c.free_gc(self.gc);
        let _ = c.destroy_window(self.win);
        let _ = c.flush();
    }

    pub fn kind(&self) -> ActiveKind {
        match &self.content {
            Content::Session { session, .. } => match session.kind {
                SessionKind::Zoom => ActiveKind::Zoom,
                SessionKind::Draw => ActiveKind::Draw,
                SessionKind::Snip(_) => ActiveKind::Snip,
            },
            Content::Timer { .. } => ActiveKind::Timer,
        }
    }

    /// Ctrl+2 durante o zoom: passa a desenhar sobre a imagem ampliada.
    pub fn enter_drawing_if_zoom(&mut self) -> bool {
        if let Content::Session { session, .. } = &mut self.content {
            if session.kind == SessionKind::Zoom
                && session.mode == rustzoom_core::session::Mode::Viewing
            {
                session.mode = rustzoom_core::session::Mode::Drawing;
                self.dirty = true;
                return true;
            }
        }
        false
    }

    /// Foco + captura de teclado/ponteiro (depois que a janela está visível).
    fn grab(&mut self, x: &X) {
        let c = &x.conn;
        let _ = c.set_input_focus(InputFocus::PARENT, self.win, x11rb::CURRENT_TIME);
        // Um menu da bandeja (outro processo) pode ainda segurar o teclado
        // por alguns milissegundos: tenta por até ~0,5 s.
        let mut kb = false;
        for _ in 0..50 {
            kb = c
                .grab_keyboard(
                    true,
                    self.win,
                    x11rb::CURRENT_TIME,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                )
                .ok()
                .and_then(|r| r.reply().ok())
                .is_some_and(|r| r.status == GrabStatus::SUCCESS);
            if kb {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let ptr_mask =
            EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION;
        let ptr = c
            .grab_pointer(
                false,
                self.win,
                ptr_mask,
                GrabMode::ASYNC,
                GrabMode::ASYNC,
                x11rb::NONE,
                x11rb::NONE,
                x11rb::CURRENT_TIME,
            )
            .ok()
            .and_then(|r| r.reply().ok())
            .is_some_and(|r| r.status == GrabStatus::SUCCESS);
        self.grabbed = kb || ptr;
        if !kb {
            rustzoom_core::log::warn("overlay: não foi possível capturar o teclado (GrabKeyboard)");
        }
    }

    fn mods(x: &X, state: u16) -> Mods {
        Mods {
            ctrl: state & u16::from(KeyButMask::CONTROL) != 0,
            shift: state & u16::from(KeyButMask::SHIFT) != 0,
            alt: state & x.mods.alt != 0,
            meta: state & x.mods.super_ != 0,
        }
    }

    /// Trata um evento X11 dirigido ao overlay.
    pub fn handle_event(
        &mut self,
        x: &X,
        ev: &Event,
        timer: &mut Option<BreakTimer>,
    ) -> Vec<After> {
        match ev {
            Event::Expose(e) if e.window == self.win => {
                self.dirty = true;
                vec![]
            }
            Event::MapNotify(e) if e.window == self.win => {
                self.grab(x);
                self.dirty = true;
                vec![]
            }
            Event::ClientMessage(e) if e.window == self.win => {
                // WM_DELETE_WINDOW (Alt+F4 no Wayland): equivale a Esc.
                self.dispatch(
                    InputEvent::KeyDown {
                        key: Key::Escape,
                        mods: Mods::NONE,
                    },
                    timer,
                )
            }
            Event::KeyPress(e) => {
                let state = u16::from(e.state);
                let mods = Self::mods(x, state);
                let key = keysym::to_key(x.keysym(e.detail, 0));
                let mut after = self.dispatch(InputEvent::KeyDown { key, mods }, timer);
                if !mods.ctrl && !mods.meta && !after.iter().any(|a| matches!(a, After::Close)) {
                    for c in self.text_for(x, e.detail, state) {
                        after.extend(self.dispatch(InputEvent::Text(c), timer));
                    }
                }
                after
            }
            Event::KeyRelease(e) => {
                let mods = Self::mods(x, u16::from(e.state));
                let key = keysym::to_key(x.keysym(e.detail, 0));
                self.dispatch(InputEvent::KeyUp { key, mods }, timer)
            }
            Event::ButtonPress(e) => {
                let pos = rustzoom_core::geometry::Point::new(e.event_x as f32, e.event_y as f32);
                let mods = Self::mods(x, u16::from(e.state));
                let ev = match e.detail {
                    1 => InputEvent::MouseDown {
                        pos,
                        button: Button::Left,
                        mods,
                    },
                    2 => InputEvent::MouseDown {
                        pos,
                        button: Button::Middle,
                        mods,
                    },
                    3 => InputEvent::MouseDown {
                        pos,
                        button: Button::Right,
                        mods,
                    },
                    4 => InputEvent::Wheel {
                        pos,
                        notches: 1.0,
                        mods,
                    },
                    5 => InputEvent::Wheel {
                        pos,
                        notches: -1.0,
                        mods,
                    },
                    _ => return vec![],
                };
                self.dispatch(ev, timer)
            }
            Event::ButtonRelease(e) => {
                let pos = rustzoom_core::geometry::Point::new(e.event_x as f32, e.event_y as f32);
                let mods = Self::mods(x, u16::from(e.state));
                let button = match e.detail {
                    1 => Button::Left,
                    2 => Button::Middle,
                    3 => Button::Right,
                    _ => return vec![],
                };
                self.dispatch(InputEvent::MouseUp { pos, button, mods }, timer)
            }
            Event::MotionNotify(e) => {
                let pos = rustzoom_core::geometry::Point::new(e.event_x as f32, e.event_y as f32);
                let mods = Self::mods(x, u16::from(e.state));
                self.dispatch(InputEvent::MouseMove { pos, mods }, timer)
            }
            _ => vec![],
        }
    }

    /// Texto digitado (com Shift/Caps/AltGr e teclas mortas: ´ + a = á).
    fn text_for(&mut self, x: &X, code: u8, state: u16) -> Vec<char> {
        let sym = x.text_keysym(code, state);
        if keysym::is_dead(sym) {
            if let Some(prev) = self.dead_key.replace(sym) {
                // Duas mortas seguidas: emite a primeira "solta".
                return keysym::dead_spacing(prev).into_iter().collect();
            }
            return vec![];
        }
        let Some(c) = keysym::keysym_to_char(sym) else {
            return vec![];
        };
        match self.dead_key.take() {
            None => vec![c],
            Some(d) => {
                if c == ' ' {
                    keysym::dead_spacing(d).into_iter().collect()
                } else if let Some(k) = keysym::compose(d, c) {
                    vec![k]
                } else {
                    keysym::dead_spacing(d).into_iter().chain([c]).collect()
                }
            }
        }
    }

    fn dispatch(&mut self, ev: InputEvent, timer: &mut Option<BreakTimer>) -> Vec<After> {
        let now = Instant::now();
        match &mut self.content {
            Content::Timer { .. } => {
                let cmd = match timer.as_mut() {
                    None => TimerCommand::Close,
                    Some(t) => match &ev {
                        InputEvent::KeyDown { key, .. } => t.handle_key(*key, now),
                        InputEvent::MouseDown {
                            button: Button::Right,
                            ..
                        } => TimerCommand::Close,
                        InputEvent::Wheel { notches, .. } => {
                            t.adjust(if *notches > 0.0 { 60 } else { -60 }, now);
                            TimerCommand::Redraw
                        }
                        _ => TimerCommand::None,
                    },
                };
                match cmd {
                    TimerCommand::None => vec![],
                    TimerCommand::Redraw => {
                        self.dirty = true;
                        vec![]
                    }
                    TimerCommand::Close => vec![After::TimerCancelled, After::Close],
                    TimerCommand::Hide => vec![After::TimerHidden, After::Close],
                }
            }
            Content::Session { session, comp } => {
                let mut after = Vec::new();
                let resp = session.handle(ev);
                match resp.request {
                    Some(Request::CopyFrame) => {
                        comp.render(session, false);
                        after.push(After::Copy(comp.frame_image()));
                    }
                    Some(Request::SaveFrame) => {
                        comp.render(session, false);
                        after.push(After::Save(comp.frame_image()));
                    }
                    Some(Request::Region { rect, purpose }) => {
                        let px = rect.clamp_to_pixels(comp.width(), comp.height());
                        match purpose {
                            SnipPurpose::Copy => {
                                after.push(After::Copy(comp.snapshot_image().crop(px)))
                            }
                            SnipPurpose::Save => {
                                let img = comp.snapshot_image().crop(px);
                                after.push(After::Copy(img.clone()));
                                after.push(After::Save(img));
                            }
                            SnipPurpose::Record => after.push(After::Record(MonRect {
                                x: self.rect.x + px.x as i32,
                                y: self.rect.y + px.y as i32,
                                w: px.w,
                                h: px.h,
                            })),
                        }
                    }
                    None => {}
                }
                if resp.exit {
                    after.push(After::Close);
                } else {
                    if resp.redraw {
                        self.dirty = true;
                    }
                    if session.needs_ticks() {
                        self.next_tick.get_or_insert(now + SESSION_TICK);
                    } else {
                        self.next_tick = None;
                    }
                }
                after
            }
        }
    }

    /// Próximo instante em que [`Overlay::on_time`] precisa rodar.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.next_tick
    }

    pub fn on_time(&mut self, now: Instant, timer: &mut Option<BreakTimer>) -> Vec<After> {
        match self.next_tick {
            Some(t) if now >= t => {}
            _ => return vec![],
        }
        match &self.content {
            Content::Timer { .. } => {
                self.next_tick = Some(now + TIMER_TICK);
                self.dirty = true;
                vec![]
            }
            Content::Session { .. } => {
                self.next_tick = Some(now + SESSION_TICK);
                self.dispatch(InputEvent::Tick(now), timer)
            }
        }
    }

    fn apply_cursor(&mut self, x: &mut X) {
        let style = match &self.content {
            Content::Session { session, .. } => session.cursor_style(),
            Content::Timer { .. } => CursorStyle::Arrow,
        };
        if self.cursor == Some(style) {
            return;
        }
        self.cursor = Some(style);
        let cur = match style {
            CursorStyle::Hidden => x.blank_cursor(),
            CursorStyle::Crosshair => x.cursor("crosshair"),
            CursorStyle::IBeam => x.cursor("xterm"),
            CursorStyle::Arrow => x.cursor("left_ptr"),
        };
        let _ = x
            .conn
            .change_window_attributes(self.win, &ChangeWindowAttributesAux::new().cursor(cur));
    }

    /// Renderiza e apresenta o quadro se algo mudou. Devolve efeitos (som do
    /// temporizador esgotado).
    pub fn present(&mut self, x: &mut X, timer: &Option<BreakTimer>) -> Vec<After> {
        if !self.dirty {
            return vec![];
        }
        self.dirty = false;
        let mut after = Vec::new();
        let (w, h) = (self.rect.w, self.rect.h);
        let play = self.play_sound;
        let bytes: &[u8] = match &mut self.content {
            Content::Session { session, comp } => comp.render(session, true),
            Content::Timer {
                background,
                target,
                font,
                alerted,
            } => {
                let now = Instant::now();
                let (remaining, fraction, paused, expired) =
                    timer
                        .as_ref()
                        .map_or((String::from("00:00"), 0.0, false, true), |t| {
                            (
                                format_mmss(t.remaining(now)),
                                t.fraction_remaining(now),
                                t.is_paused(),
                                t.is_expired(now),
                            )
                        });
                if expired && !*alerted {
                    *alerted = true;
                    if play {
                        after.push(After::Sound);
                    }
                }
                let hint = "Espaço: pausar  ·  ↑/↓: ±1 min  ·  ←/→: ±10 s  ·  R: reiniciar  ·  H: ocultar  ·  Esc: cancelar";
                render_timer(
                    target,
                    Some(background),
                    font.as_ref(),
                    &TimerView {
                        remaining: &remaining,
                        fraction,
                        paused,
                        expired,
                        hint,
                    },
                );
                target.data()
            }
        };
        if let Err(e) = x.put_bgra(self.win, self.gc, w, h, bytes) {
            rustzoom_core::log::error(format!("overlay: {e}"));
        }
        self.apply_cursor(x);
        let _ = x.conn.flush();
        after
    }
}
