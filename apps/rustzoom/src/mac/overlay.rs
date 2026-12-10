//! Overlay de tela cheia no macOS: `NSWindow` sem borda no nível de proteção
//! de tela, com uma `NSView` própria que
//! - apresenta o quadro BGRA do `rustzoom-render` via `NSBitmapImageRep`;
//! - converte `NSEvent`s em `InputEvent`s do núcleo compartilhado.
//!
//! Coordenadas: o AppKit usa pontos com origem embaixo à esquerda; o núcleo
//! usa pixels físicos com origem no topo. A conversão multiplica pelo
//! `backingScaleFactor` (Retina) e inverte o eixo Y.

use super::capture::{ScreenInfo, new_bgra_rep};
use super::{TIMER, clipboard, notify};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSBackingStoreType, NSBitmapImageRep, NSCursor, NSEvent, NSEventModifierFlags,
    NSView, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSObjectProtocol, NSPoint, NSRect, NSTimer};
use rustzoom_core::geometry::Point;
use rustzoom_core::session::{
    Button, CursorStyle, InputEvent, Key, Mods, Request, Session, SessionKind, SnipPurpose,
};
use rustzoom_core::timer::{TimerCommand, format_mmss};
use rustzoom_render::{Compositor, FontHandle, Image, RawPixmap, TimerView, render_timer};
use std::cell::RefCell;
use std::time::Instant;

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

pub struct MacOverlay {
    window: Retained<OverlayWindow>,
    view: Retained<OverlayView>,
    info: ScreenInfo,
    content: Content,
    rep: Retained<NSBitmapImageRep>,
    tick: Option<Retained<NSTimer>>,
    cursor_hidden: bool,
    pub capture_dir: std::path::PathBuf,
    pub play_sound: bool,
}

thread_local! {
    static OVERLAY: RefCell<Option<MacOverlay>> = const { RefCell::new(None) };
}

define_class!(
    // SAFETY: NSWindow pode ser subclassificada; não implementamos Drop.
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "RZOverlayWindow"]
    pub struct OverlayWindow;

    impl OverlayWindow {
        // Janelas sem borda não recebem teclado por padrão.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }
        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> bool {
            true
        }
    }

    unsafe impl NSObjectProtocol for OverlayWindow {}
);

define_class!(
    // SAFETY: NSView pode ser subclassificada; não implementamos Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "RZOverlayView"]
    pub struct OverlayView;

    impl OverlayView {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _e: Option<&NSEvent>) -> bool {
            true
        }
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _r: NSRect) {
            draw();
        }
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, e: &NSEvent) {
            mouse(e, Some((Button::Left, true)));
        }
        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, e: &NSEvent) {
            mouse(e, Some((Button::Left, false)));
        }
        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, e: &NSEvent) {
            mouse(e, None);
        }
        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, e: &NSEvent) {
            mouse(e, None);
        }
        #[unsafe(method(rightMouseDown:))]
        fn right_down(&self, e: &NSEvent) {
            mouse(e, Some((Button::Right, true)));
        }
        #[unsafe(method(scrollWheel:))]
        fn scroll(&self, e: &NSEvent) {
            let dy = e.scrollingDeltaY();
            if dy.abs() < 0.5 {
                return; // trackpads enviam muitos deltas minúsculos
            }
            let pos = event_point(e);
            dispatch(InputEvent::Wheel { pos, notches: dy.signum() as f32, mods: mods_of(e) });
        }
        #[unsafe(method(keyDown:))]
        fn key_down(&self, e: &NSEvent) {
            key(e, true);
        }
        #[unsafe(method(keyUp:))]
        fn key_up(&self, e: &NSEvent) {
            key(e, false);
        }
    }

    unsafe impl NSObjectProtocol for OverlayView {}
);

fn mods_of(e: &NSEvent) -> Mods {
    let f = e.modifierFlags();
    Mods {
        ctrl: f.contains(NSEventModifierFlags::Control),
        shift: f.contains(NSEventModifierFlags::Shift),
        alt: f.contains(NSEventModifierFlags::Option),
        meta: f.contains(NSEventModifierFlags::Command),
    }
}

/// Posição do evento em pixels do monitor (origem no topo).
fn event_point(e: &NSEvent) -> Point {
    let p = e.locationInWindow();
    OVERLAY.with(|o| {
        o.try_borrow()
            .ok()
            .and_then(|o| {
                o.as_ref().map(|ov| {
                    let h = ov.info.frame.size.height;
                    Point::new(
                        (p.x * ov.info.scale) as f32,
                        ((h - p.y) * ov.info.scale) as f32,
                    )
                })
            })
            .unwrap_or_default()
    })
}

fn map_key(e: &NSEvent) -> Key {
    match e.keyCode() {
        53 => return Key::Escape,
        36 | 76 => return Key::Enter,
        51 => return Key::Backspace,
        49 => return Key::Space,
        48 => return Key::Tab,
        126 => return Key::Up,
        125 => return Key::Down,
        123 => return Key::Left,
        124 => return Key::Right,
        _ => {}
    }
    e.charactersIgnoringModifiers()
        .and_then(|s| s.to_string().chars().next())
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| Key::Char(c.to_ascii_lowercase()))
        .unwrap_or(Key::Other)
}

fn mouse(e: &NSEvent, button: Option<(Button, bool)>) {
    let pos = event_point(e);
    let mods = mods_of(e);
    let ev = match button {
        Some((b, true)) => InputEvent::MouseDown {
            pos,
            button: b,
            mods,
        },
        Some((b, false)) => InputEvent::MouseUp {
            pos,
            button: b,
            mods,
        },
        None => InputEvent::MouseMove { pos, mods },
    };
    dispatch(ev);
}

fn key(e: &NSEvent, down: bool) {
    let k = map_key(e);
    let mods = mods_of(e);
    if !down {
        dispatch(InputEvent::KeyUp { key: k, mods });
        return;
    }
    dispatch(InputEvent::KeyDown { key: k, mods });
    // O macOS não tem WM_CHAR: o texto vem em `characters` do mesmo evento.
    if !mods.ctrl && !mods.meta {
        if let Some(s) = e.characters() {
            for c in s
                .to_string()
                .chars()
                .filter(|c| !c.is_control() && (*c as u32) < 0xF700)
            {
                dispatch(InputEvent::Text(c));
            }
        }
    }
}

enum After {
    Redraw,
    Close,
    Copy(Image),
    Save(Image),
    StartTicks,
    StopTicks,
    TimerHidden,
    TimerCancelled,
}

fn dispatch(ev: InputEvent) {
    let after = OVERLAY.with(|o| {
        let Ok(mut o) = o.try_borrow_mut() else {
            return vec![];
        };
        let Some(ov) = o.as_mut() else { return vec![] };
        match &mut ov.content {
            Content::Timer { .. } => {
                let now = Instant::now();
                let cmd = TIMER.with(|t| {
                    let mut t = t.borrow_mut();
                    let Some(timer) = t.as_mut() else {
                        return TimerCommand::Close;
                    };
                    match &ev {
                        InputEvent::KeyDown { key, .. } => timer.handle_key(*key, now),
                        InputEvent::MouseDown {
                            button: Button::Right,
                            ..
                        } => TimerCommand::Close,
                        InputEvent::Wheel { notches, .. } => {
                            timer.adjust(if *notches > 0.0 { 60 } else { -60 }, now);
                            TimerCommand::Redraw
                        }
                        _ => TimerCommand::None,
                    }
                });
                match cmd {
                    TimerCommand::None => vec![],
                    TimerCommand::Redraw => vec![After::Redraw],
                    TimerCommand::Close => vec![After::TimerCancelled, After::Close],
                    TimerCommand::Hide => vec![After::TimerHidden, After::Close],
                }
            }
            Content::Session { session, comp } => {
                let mut after = Vec::new();
                let was_ticking = session.needs_ticks();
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
                        let img = comp
                            .snapshot_image()
                            .crop(rect.clamp_to_pixels(comp.width(), comp.height()));
                        match purpose {
                            SnipPurpose::Copy => after.push(After::Copy(img)),
                            SnipPurpose::Save => {
                                after.push(After::Copy(img.clone()));
                                after.push(After::Save(img));
                            }
                            SnipPurpose::Record => notify(
                                "Gravação",
                                "A gravação ainda não está disponível no macOS (planejada).",
                            ),
                        }
                    }
                    None => {}
                }
                if resp.exit {
                    after.push(After::Close);
                } else {
                    if resp.redraw {
                        after.push(After::Redraw);
                    }
                    let ticking = session.needs_ticks();
                    if ticking && !was_ticking {
                        after.push(After::StartTicks);
                    } else if !ticking && was_ticking {
                        after.push(After::StopTicks);
                    }
                }
                after
            }
        }
    });
    run_after(after);
}

fn run_after(list: Vec<After>) {
    for a in list {
        match a {
            After::Redraw => redraw(),
            After::Close => {
                close();
                return;
            }
            After::Copy(img) => match clipboard::copy_png(&img) {
                Ok(()) => {}
                Err(e) => notify("Falha ao copiar", &e),
            },
            After::Save(img) => {
                let dir = OVERLAY
                    .with(|o| o.borrow().as_ref().map(|ov| ov.capture_dir.clone()))
                    .unwrap_or_default();
                match super::save_png(&dir, &img) {
                    Ok(p) => rustzoom_core::log::info(format!("captura salva: {}", p.display())),
                    Err(e) => notify("Falha ao salvar", &e),
                }
            }
            After::StartTicks => start_ticks(1.0 / 60.0),
            After::StopTicks => stop_ticks(),
            After::TimerHidden => super::schedule_timer_deadline(),
            After::TimerCancelled => TIMER.with(|t| *t.borrow_mut() = None),
        }
    }
}

fn redraw() {
    let (view, style) = match OVERLAY.with(|o| {
        o.try_borrow().ok().and_then(|o| {
            o.as_ref().map(|ov| {
                let style = match &ov.content {
                    Content::Session { session, .. } => session.cursor_style(),
                    Content::Timer { .. } => CursorStyle::Arrow,
                };
                (ov.view.clone(), style)
            })
        })
    }) {
        Some(v) => v,
        None => return,
    };
    view.setNeedsDisplay(true);
    apply_cursor(style);
}

fn apply_cursor(style: CursorStyle) {
    OVERLAY.with(|o| {
        let Ok(mut o) = o.try_borrow_mut() else {
            return;
        };
        let Some(ov) = o.as_mut() else { return };
        let hide = style == CursorStyle::Hidden;
        if hide && !ov.cursor_hidden {
            NSCursor::hide();
            ov.cursor_hidden = true;
        } else if !hide && ov.cursor_hidden {
            NSCursor::unhide();
            ov.cursor_hidden = false;
        }
        match style {
            CursorStyle::Crosshair => NSCursor::crosshairCursor().set(),
            CursorStyle::IBeam => NSCursor::IBeamCursor().set(),
            CursorStyle::Arrow => NSCursor::arrowCursor().set(),
            CursorStyle::Hidden => {}
        }
    });
}

/// Pinta o quadro atual na view (chamado por `drawRect:`).
fn draw() {
    let mut sound = false;
    OVERLAY.with(|o| {
        let Ok(mut o) = o.try_borrow_mut() else { return };
        let Some(ov) = o.as_mut() else { return };
        let play = ov.play_sound;
        let bytes: &[u8] = match &mut ov.content {
            Content::Session { session, comp } => comp.render(session, true),
            Content::Timer { background, target, font, alerted } => {
                let now = Instant::now();
                let (remaining, fraction, paused, expired) = TIMER.with(|t| {
                    t.borrow().as_ref().map_or((String::from("00:00"), 0.0, false, true), |t| {
                        (format_mmss(t.remaining(now)), t.fraction_remaining(now), t.is_paused(), t.is_expired(now))
                    })
                });
                if expired && !*alerted {
                    *alerted = true;
                    sound = play;
                }
                let hint = "Espaço: pausar  ·  ↑/↓: ±1 min  ·  ←/→: ±10 s  ·  R: reiniciar  ·  H: ocultar  ·  Esc: cancelar";
                render_timer(target, Some(background), font.as_ref(), &TimerView { remaining: &remaining, fraction, paused, expired, hint });
                target.data()
            }
        };
        let dst = ov.rep.bitmapData();
        if !dst.is_null() {
            let n = bytes.len().min(ov.info.width_px * ov.info.height_px * 4);
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, n) };
        }
        let bounds = ov.view.bounds();
        ov.rep.drawInRect(bounds);
    });
    if sound {
        super::play_alert();
    }
}

fn start_ticks(interval: f64) {
    let ctrl = super::controller();
    OVERLAY.with(|o| {
        let Ok(mut o) = o.try_borrow_mut() else {
            return;
        };
        let Some(ov) = o.as_mut() else { return };
        if ov.tick.is_none() {
            let t = unsafe {
                NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                    interval,
                    &ctrl,
                    sel!(overlayTick:),
                    None,
                    true,
                )
            };
            ov.tick = Some(t);
        }
    });
}

fn stop_ticks() {
    OVERLAY.with(|o| {
        if let Ok(mut o) = o.try_borrow_mut() {
            if let Some(ov) = o.as_mut() {
                if let Some(t) = ov.tick.take() {
                    t.invalidate();
                }
            }
        }
    });
}

/// Chamado pelo NSTimer (via controlador).
pub fn on_tick() {
    let is_timer = OVERLAY.with(|o| {
        o.borrow()
            .as_ref()
            .map(|ov| matches!(ov.content, Content::Timer { .. }))
    });
    match is_timer {
        Some(true) => redraw(),
        Some(false) => dispatch(InputEvent::Tick(Instant::now())),
        None => {}
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveKind {
    Zoom,
    Draw,
    Snip,
    Timer,
}

pub fn active_kind() -> Option<ActiveKind> {
    OVERLAY.with(|o| {
        o.try_borrow().ok().and_then(|o| {
            o.as_ref().map(|ov| match &ov.content {
                Content::Session { session, .. } => match session.kind {
                    SessionKind::Zoom => ActiveKind::Zoom,
                    SessionKind::Draw => ActiveKind::Draw,
                    SessionKind::Snip(_) => ActiveKind::Snip,
                },
                Content::Timer { .. } => ActiveKind::Timer,
            })
        })
    })
}

pub fn enter_drawing_if_zoom() -> bool {
    let changed = OVERLAY.with(|o| {
        let Ok(mut o) = o.try_borrow_mut() else {
            return false;
        };
        let Some(ov) = o.as_mut() else { return false };
        if let Content::Session { session, .. } = &mut ov.content {
            if session.kind == SessionKind::Zoom
                && session.mode == rustzoom_core::session::Mode::Viewing
            {
                session.mode = rustzoom_core::session::Mode::Drawing;
                return true;
            }
        }
        false
    });
    if changed {
        redraw();
    }
    changed
}

/// Abre o overlay sobre o monitor `info`.
pub fn open(
    mtm: MainThreadMarker,
    info: ScreenInfo,
    content: Content,
    capture_dir: std::path::PathBuf,
    play_sound: bool,
) -> Result<(), String> {
    close();
    let rep = new_bgra_rep(info.width_px, info.height_px).ok_or("falha ao alocar bitmap")?;
    let frame = info.frame;
    let window: Retained<OverlayWindow> = unsafe {
        msg_send![
            OverlayWindow::alloc(mtm),
            initWithContentRect: frame,
            styleMask: NSWindowStyleMask::Borderless,
            backing: NSBackingStoreType::Buffered,
            defer: false
        ]
    };
    let view: Retained<OverlayView> = unsafe {
        msg_send![OverlayView::alloc(mtm), initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), frame.size)]
    };
    unsafe {
        window.setReleasedWhenClosed(false);
    }
    // Nível de proteção de tela: acima da Dock e da barra de menus.
    window.setLevel(1000);
    window.setOpaque(true);
    window.setHasShadow(false);
    window.setAcceptsMouseMovedEvents(true);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    window.setContentView(Some(&view));
    let is_timer = matches!(content, Content::Timer { .. });
    let needs_ticks = matches!(&content, Content::Session { session, .. } if session.needs_ticks());
    OVERLAY.with(|o| {
        *o.borrow_mut() = Some(MacOverlay {
            window: window.clone(),
            view: view.clone(),
            info,
            content,
            rep,
            tick: None,
            cursor_hidden: false,
            capture_dir,
            play_sound,
        })
    });
    let app = NSApplication::sharedApplication(mtm);
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);
    window.makeKeyAndOrderFront(None);
    window.makeFirstResponder(Some(&view));
    if needs_ticks {
        start_ticks(1.0 / 60.0);
    }
    if is_timer {
        start_ticks(0.25);
    }
    redraw();
    Ok(())
}

pub fn close() {
    stop_ticks();
    let ov = OVERLAY.with(|o| o.try_borrow_mut().ok().and_then(|mut o| o.take()));
    if let Some(ov) = ov {
        if ov.cursor_hidden {
            NSCursor::unhide();
        }
        ov.window.orderOut(None);
        ov.window.close();
    }
}
