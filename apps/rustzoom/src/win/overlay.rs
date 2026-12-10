//! Janela de overlay em tela cheia (zoom, desenho, recorte e temporizador).
//!
//! - Uma janela `WS_POPUP` + `WS_EX_TOPMOST | WS_EX_TOOLWINDOW` cobre o monitor
//!   sob o cursor (fora da barra de tarefas e do Alt+Tab).
//! - A janela mostra a **captura congelada** do monitor processada pelo
//!   `rustzoom-render`; as anotações nunca tocam outros programas.
//! - Eventos Win32 viram `InputEvent`s do núcleo; a `Response` decide o resto.
//! - O estado fica num `thread_local` próprio (`OVERLAY`), separado do estado
//!   do aplicativo, para evitar reentrância durante `CreateWindowEx`/`DestroyWindow`.

use super::util::local_now;
use super::{AppMsg, clipboard, post_app};
use rustzoom_core::geometry::Point;
use rustzoom_core::naming::{timestamped_name, unique_path};
use rustzoom_core::session::{
    Button, CursorStyle, InputEvent, Key, Mode, Request, Session, SessionKind, SnipPurpose,
};
use rustzoom_core::timer::{TimerCommand, format_mmss};
use rustzoom_render::{Compositor, FontHandle, Image, RawPixmap, TimerView, render_timer};
use std::cell::RefCell;
use std::path::PathBuf;
use std::time::Instant;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, DIB_RGB_COLORS, EndPaint, InvalidateRect,
    PAINTSTRUCT, ScreenToClient, SetDIBitsToDevice,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const CLASS: PCWSTR = w!("RustZoomOverlay");
const TIMER_TICK: usize = 1;
const TIMER_CLOCK: usize = 2;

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

pub struct Overlay {
    pub hwnd: HWND,
    /// Canto superior esquerdo do monitor (coordenadas virtuais da tela).
    pub origin: POINT,
    pub width: i32,
    pub height: i32,
    pub content: Content,
    pub capture_dir: PathBuf,
    pub play_sound: bool,
    pub sound_file: String,
    pub ticking: bool,
}

thread_local! {
    static OVERLAY: RefCell<Option<Overlay>> = const { RefCell::new(None) };
}

/// Tipo do overlay ativo (para alternar com o mesmo atalho).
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

/// Coloca a sessão de zoom ativa em modo desenho (Ctrl+2 durante o zoom).
pub fn enter_drawing_if_zoom() -> bool {
    let hwnd = OVERLAY.with(|o| {
        let mut o = o.try_borrow_mut().ok()?;
        let ov = o.as_mut()?;
        if let Content::Session { session, .. } = &mut ov.content {
            if session.kind == SessionKind::Zoom && session.mode == Mode::Viewing {
                session.mode = Mode::Drawing;
                return Some(ov.hwnd);
            }
        }
        None
    });
    if let Some(h) = hwnd {
        unsafe {
            let _ = InvalidateRect(Some(h), None, false);
        }
        true
    } else {
        false
    }
}

pub fn register_class() {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.into(),
            lpszClassName: CLASS,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassExW(&wc);
    }
}

/// Abre o overlay. Se já houver um, ele é fechado antes.
pub fn open(mut ov: Overlay) -> windows::core::Result<()> {
    close();
    // Pré-renderiza antes de mostrar, para não piscar.
    if let Content::Session { session, comp } = &mut ov.content {
        comp.render(session, true);
    }
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            CLASS,
            w!("RustZoom"),
            WS_POPUP,
            ov.origin.x,
            ov.origin.y,
            ov.width,
            ov.height,
            None,
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )?
    };
    ov.hwnd = hwnd;
    let needs_ticks =
        matches!(&ov.content, Content::Session { session, .. } if session.needs_ticks());
    let is_timer = matches!(ov.content, Content::Timer { .. });
    ov.ticking = needs_ticks;
    OVERLAY.with(|o| *o.borrow_mut() = Some(ov));
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
        if needs_ticks {
            SetTimer(Some(hwnd), TIMER_TICK, 15, None);
        }
        if is_timer {
            SetTimer(Some(hwnd), TIMER_CLOCK, 250, None);
        }
    }
    Ok(())
}

/// Fecha o overlay atual (se houver).
pub fn close() {
    let hwnd = OVERLAY.with(|o| {
        o.try_borrow_mut()
            .ok()
            .and_then(|mut o| o.take())
            .map(|ov| ov.hwnd)
    });
    if let Some(h) = hwnd {
        unsafe {
            let _ = DestroyWindow(h);
        }
    }
}

/// Ações a executar depois de liberar o empréstimo do estado.
enum After {
    Redraw,
    Close,
    StartTicks,
    StopTicks,
    Copy(Image),
    Save(Image),
    Region {
        img: Image,
        screen: RECT,
        purpose: SnipPurpose,
    },
    HideTimer,
    CancelTimer,
}

fn mods_now() -> rustzoom_core::session::Mods {
    super::util::current_mods()
}

fn map_key(vk: u32) -> Key {
    match vk {
        0x1B => Key::Escape,
        0x0D => Key::Enter,
        0x08 => Key::Backspace,
        0x20 => Key::Space,
        0x09 => Key::Tab,
        0x26 => Key::Up,
        0x28 => Key::Down,
        0x25 => Key::Left,
        0x27 => Key::Right,
        0x30..=0x39 => Key::Char(char::from_u32(vk).unwrap()),
        0x41..=0x5A => Key::Char(char::from_u32(vk + 32).unwrap()),
        0x60..=0x69 => Key::Char(char::from_u32(vk - 0x60 + 0x30).unwrap()), // teclado numérico
        _ => Key::Other,
    }
}

fn lparam_point(l: LPARAM) -> Point {
    let x = (l.0 & 0xFFFF) as i16 as f32;
    let y = ((l.0 >> 16) & 0xFFFF) as i16 as f32;
    Point::new(x, y)
}

fn event_for(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<InputEvent> {
    let mods = mods_now();
    Some(match msg {
        WM_MOUSEMOVE => InputEvent::MouseMove {
            pos: lparam_point(lparam),
            mods,
        },
        WM_LBUTTONDOWN => InputEvent::MouseDown {
            pos: lparam_point(lparam),
            button: Button::Left,
            mods,
        },
        WM_LBUTTONUP => InputEvent::MouseUp {
            pos: lparam_point(lparam),
            button: Button::Left,
            mods,
        },
        WM_RBUTTONDOWN => InputEvent::MouseDown {
            pos: lparam_point(lparam),
            button: Button::Right,
            mods,
        },
        WM_RBUTTONUP => InputEvent::MouseUp {
            pos: lparam_point(lparam),
            button: Button::Right,
            mods,
        },
        WM_MBUTTONDOWN => InputEvent::MouseDown {
            pos: lparam_point(lparam),
            button: Button::Middle,
            mods,
        },
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as f32 / 120.0;
            let mut p = POINT {
                x: (lparam.0 & 0xFFFF) as i16 as i32,
                y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
            };
            unsafe {
                let _ = ScreenToClient(hwnd, &mut p);
            }
            InputEvent::Wheel {
                pos: Point::new(p.x as f32, p.y as f32),
                notches: delta,
                mods,
            }
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => InputEvent::KeyDown {
            key: map_key(wparam.0 as u32),
            mods,
        },
        WM_KEYUP | WM_SYSKEYUP => InputEvent::KeyUp {
            key: map_key(wparam.0 as u32),
            mods,
        },
        WM_CHAR => InputEvent::Text(char::from_u32(wparam.0 as u32)?),
        _ => return None,
    })
}

fn save_png(dir: &std::path::Path, img: &Image) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = unique_path(dir, &timestamped_name("RustZoom", local_now(), "png"));
    let data = rustzoom_render::encode_png(img).map_err(|e| e.to_string())?;
    std::fs::write(&path, data).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

fn handle_session_event(ov: &mut Overlay, ev: InputEvent) -> Vec<After> {
    let mut after = Vec::new();
    let Content::Session { session, comp } = &mut ov.content else {
        return after;
    };
    let resp = session.handle(ev);
    match resp.request {
        Some(Request::CopyFrame) | Some(Request::SaveFrame) => {
            comp.render(session, false);
            let img = comp.frame_image();
            if resp.request == Some(Request::CopyFrame) {
                after.push(After::Copy(img));
            } else {
                after.push(After::Save(img));
            }
            after.push(After::Redraw);
        }
        Some(Request::Region { rect, purpose }) => {
            let pr = rect.clamp_to_pixels(comp.width(), comp.height());
            let img = comp.snapshot_image().crop(pr);
            let screen = RECT {
                left: ov.origin.x + pr.x as i32,
                top: ov.origin.y + pr.y as i32,
                right: ov.origin.x + (pr.x + pr.w) as i32,
                bottom: ov.origin.y + (pr.y + pr.h) as i32,
            };
            after.push(After::Region {
                img,
                screen,
                purpose,
            });
        }
        None => {}
    }
    if resp.exit {
        after.push(After::Close);
        return after;
    }
    if resp.redraw {
        after.push(After::Redraw);
    }
    let needs = session.needs_ticks();
    if needs && !ov.ticking {
        ov.ticking = true;
        after.push(After::StartTicks);
    } else if !needs && ov.ticking {
        ov.ticking = false;
        after.push(After::StopTicks);
    }
    after
}

fn handle_timer_event(ov: &mut Overlay, ev: &InputEvent) -> Vec<After> {
    let now = Instant::now();
    let cmd = super::TIMER.with(|t| {
        let mut t = t.borrow_mut();
        let Some(timer) = t.as_mut() else {
            return TimerCommand::Close;
        };
        match ev {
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
    let _ = ov;
    match cmd {
        TimerCommand::None => vec![],
        TimerCommand::Redraw => vec![After::Redraw],
        TimerCommand::Close => vec![After::CancelTimer, After::Close],
        TimerCommand::Hide => vec![After::HideTimer, After::Close],
    }
}

fn paint(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut sound: Option<String> = None;
        OVERLAY.with(|o| {
            let Ok(mut o) = o.try_borrow_mut() else { return };
            let Some(ov) = o.as_mut() else { return };
            let (w, h) = (ov.width, ov.height);
            let play = ov.play_sound;
            let sound_file = ov.sound_file.clone();
            let bytes: &[u8] = match &mut ov.content {
                Content::Session { session, comp } => comp.render(session, true),
                Content::Timer { background, target, font, alerted } => {
                    let now = Instant::now();
                    let (remaining, fraction, paused, expired) = super::TIMER.with(|t| {
                        t.borrow().as_ref().map_or((String::from("00:00"), 0.0, false, true), |t| {
                            (format_mmss(t.remaining(now)), t.fraction_remaining(now), t.is_paused(), t.is_expired(now))
                        })
                    });
                    if expired && !*alerted {
                        *alerted = true;
                        if play {
                            sound = Some(sound_file);
                        }
                    }
                    if !expired {
                        *alerted = false;
                    }
                    let hint = "Espaço: pausar  ·  ↑/↓: ±1 min  ·  ←/→: ±10 s  ·  R: reiniciar  ·  H: ocultar  ·  Esc: cancelar";
                    render_timer(target, Some(background), font.as_ref(), &TimerView { remaining: &remaining, fraction, paused, expired, hint });
                    target.data()
                }
            };
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            SetDIBitsToDevice(hdc, 0, 0, w as u32, h as u32, 0, 0, 0, h as u32, bytes.as_ptr() as *const _, &bmi, DIB_RGB_COLORS);
        });
        let _ = EndPaint(hwnd, &ps);
        if let Some(s) = sound {
            super::play_alert(&s);
        }
    }
}

fn run_after(hwnd: HWND, list: Vec<After>) {
    for a in list {
        match a {
            After::Redraw => unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            },
            After::StartTicks => unsafe {
                SetTimer(Some(hwnd), TIMER_TICK, 15, None);
            },
            After::StopTicks => unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_TICK);
            },
            After::Copy(img) => match clipboard::copy_image(hwnd, &img) {
                Ok(()) => post_app(AppMsg::Notify(
                    "Copiado".into(),
                    "Imagem copiada para a área de transferência.".into(),
                    false,
                )),
                Err(e) => post_app(AppMsg::Notify("Falha ao copiar".into(), e, true)),
            },
            After::Save(img) => {
                let dir = OVERLAY
                    .with(|o| o.borrow().as_ref().map(|ov| ov.capture_dir.clone()))
                    .unwrap_or_default();
                match save_png(&dir, &img) {
                    Ok(p) => post_app(AppMsg::Notify(
                        "Captura salva".into(),
                        p.display().to_string(),
                        false,
                    )),
                    Err(e) => post_app(AppMsg::Notify("Falha ao salvar".into(), e, true)),
                }
            }
            After::Region {
                img,
                screen,
                purpose,
            } => {
                let dir = OVERLAY
                    .with(|o| o.borrow().as_ref().map(|ov| ov.capture_dir.clone()))
                    .unwrap_or_default();
                // Fecha antes de gravar, para o overlay não entrar no vídeo.
                close();
                match purpose {
                    SnipPurpose::Copy => match clipboard::copy_image(super::app_hwnd(), &img) {
                        Ok(()) => post_app(AppMsg::Notify(
                            "Recorte copiado".into(),
                            format!(
                                "{} × {} px na área de transferência.",
                                img.width, img.height
                            ),
                            false,
                        )),
                        Err(e) => post_app(AppMsg::Notify("Falha ao copiar".into(), e, true)),
                    },
                    SnipPurpose::Save => {
                        let copied = clipboard::copy_image(super::app_hwnd(), &img).is_ok();
                        match save_png(&dir, &img) {
                            Ok(p) => post_app(AppMsg::Notify(
                                "Recorte salvo".into(),
                                format!(
                                    "{}{}",
                                    p.display(),
                                    if copied { " (também copiado)" } else { "" }
                                ),
                                false,
                            )),
                            Err(e) => post_app(AppMsg::Notify("Falha ao salvar".into(), e, true)),
                        }
                    }
                    SnipPurpose::Record => post_app(AppMsg::RecordRegion(screen)),
                }
                return;
            }
            After::HideTimer => post_app(AppMsg::TimerHidden),
            After::CancelTimer => post_app(AppMsg::TimerCancelled),
            After::Close => {
                close();
                return;
            }
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_SETCURSOR => {
            let style = OVERLAY.with(|o| {
                o.try_borrow().ok().and_then(|o| {
                    o.as_ref().map(|ov| match &ov.content {
                        Content::Session { session, .. } => session.cursor_style(),
                        Content::Timer { .. } => CursorStyle::Arrow,
                    })
                })
            });
            if let Some(style) = style {
                if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                    unsafe {
                        match style {
                            CursorStyle::Hidden => {
                                SetCursor(None);
                            }
                            CursorStyle::Arrow => {
                                SetCursor(LoadCursorW(None, IDC_ARROW).ok());
                            }
                            CursorStyle::Crosshair => {
                                SetCursor(LoadCursorW(None, IDC_CROSS).ok());
                            }
                            CursorStyle::IBeam => {
                                SetCursor(LoadCursorW(None, IDC_IBEAM).ok());
                            }
                        }
                    }
                    return LRESULT(1);
                }
            }
        }
        WM_TIMER => {
            let after = OVERLAY.with(|o| {
                let Ok(mut o) = o.try_borrow_mut() else { return vec![] };
                let Some(ov) = o.as_mut() else { return vec![] };
                match wparam.0 {
                    TIMER_TICK => handle_session_event(ov, InputEvent::Tick(Instant::now())),
                    TIMER_CLOCK => vec![After::Redraw],
                    _ => vec![],
                }
            });
            run_after(hwnd, after);
            return LRESULT(0);
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => unsafe {
            SetCapture(hwnd);
        },
        WM_LBUTTONUP | WM_RBUTTONUP => unsafe {
            let _ = ReleaseCapture();
        },
        WM_SYSKEYDOWN if wparam.0 == 0x73 /* Alt+F4 */ => {}
        _ => {}
    }

    if let Some(ev) = event_for(hwnd, msg, wparam, lparam) {
        let after = OVERLAY.with(|o| {
            let Ok(mut o) = o.try_borrow_mut() else {
                return vec![];
            };
            let Some(ov) = o.as_mut() else { return vec![] };
            if matches!(ov.content, Content::Timer { .. }) {
                handle_timer_event(ov, &ev)
            } else {
                handle_session_event(ov, ev)
            }
        });
        run_after(hwnd, after);
        if matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN | WM_CHAR | WM_SYSCHAR) {
            return LRESULT(0); // não deixa Alt/F10 ativarem menus do sistema
        }
        if msg == WM_MOUSEWHEEL {
            return LRESULT(0);
        }
    }
    if msg == WM_CLOSE {
        close();
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
