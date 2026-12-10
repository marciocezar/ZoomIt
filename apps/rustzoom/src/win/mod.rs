//! Backend Windows do RustZoom.
//!
//! ## Modelo de execução
//!
//! Um único thread de interface (UI thread) executa o laço de mensagens Win32.
//! Não há polling: o processo fica bloqueado em `GetMessageW` até chegar
//! um `WM_HOTKEY`, um clique na bandeja ou um timer — por isso o consumo em
//! idle é ~0% de CPU. A gravação de vídeo é o único trabalho em outro thread.
//!
//! ## Estado
//!
//! - `APP`: preferências, bandeja, atalhos, Live Zoom e gravação.
//! - `overlay::OVERLAY`: a janela de tela cheia ativa (zoom/desenho/recorte/timer).
//! - `TIMER`: o temporizador (sobrevive com a janela oculta).
//!
//! Os três são `thread_local` + `RefCell` e são acessados com `try_borrow`
//! para que mensagens reentrantes (enviadas durante `CreateWindowEx`,
//! `TrackPopupMenu`, `MessageBox`...) nunca causem pânico.

mod capture;
mod clipboard;
mod fonts;
mod hotkeys;
mod live_zoom;
mod overlay;
mod recorder;
mod settings_ui;
mod tray;
mod util;

use overlay::{ActiveKind, Content, Overlay};
use rustzoom_core::actions::Action;
use rustzoom_core::geometry::Point;
use rustzoom_core::hotkey::Hotkey;
use rustzoom_core::log;
use rustzoom_core::naming::{timestamped_name, unique_path};
use rustzoom_core::session::{Session, SessionKind, SnipPurpose};
use rustzoom_core::settings::{Settings, settings_path};
use rustzoom_core::timer::{BreakTimer, format_mmss};
use rustzoom_render::FontHandle;
use std::cell::RefCell;
use std::time::Instant;
use tray::{Tray, WM_APP_TRAY};
use util::{cursor_pos, monitor_rect_at, rect_h, rect_w, wide};
use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DT_CENTER,
    DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint, FW_SEMIBOLD, FillRect,
    InvalidateRect, PAINTSTRUCT, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::{
    ICC_HOTKEY_CLASS, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const MAIN_CLASS: PCWSTR = w!("RustZoomMain");
const INDICATOR_CLASS: PCWSTR = w!("RustZoomRecIndicator");
const WM_APP_MSG: u32 = WM_APP + 2;

const TIMER_LIVE: usize = 10;
const TIMER_REC_UI: usize = 11;
const TIMER_BREAK_DEADLINE: usize = 12;

// Comandos do menu da bandeja
const CMD_ABOUT: u32 = 900;
const CMD_SETTINGS: u32 = 901;
const CMD_OPEN_CAPTURES: u32 = 902;
const CMD_AUTOSTART: u32 = 903;
const CMD_EXIT: u32 = 904;
const CMD_SHOW_TIMER: u32 = 905;
const CMD_STOP_REC: u32 = 906;
const CMD_OPEN_VIDEOS: u32 = 907;

/// Mensagens internas (enviadas por overlays e pelo thread de gravação).
pub enum AppMsg {
    Notify(String, String, bool),
    RecordRegion(RECT),
    TimerHidden,
    TimerCancelled,
    RecordingFinished(Result<recorder::RecordingStats, String>),
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    pub(crate) static TIMER: RefCell<Option<BreakTimer>> = const { RefCell::new(None) };
}

static MAIN_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

pub fn app_hwnd() -> HWND {
    HWND(MAIN_HWND.load(std::sync::atomic::Ordering::SeqCst) as *mut _)
}

/// Posta uma mensagem para a janela principal (seguro a partir de qualquer thread).
pub fn post_app(m: AppMsg) {
    let ptr = Box::into_raw(Box::new(m));
    unsafe {
        if PostMessageW(
            Some(app_hwnd()),
            WM_APP_MSG,
            WPARAM(0),
            LPARAM(ptr as isize),
        )
        .is_err()
        {
            drop(Box::from_raw(ptr));
        }
    }
}

struct App {
    hwnd: HWND,
    settings: Settings,
    tray: Tray,
    font: Option<FontHandle>,
    live: Option<live_zoom::LiveZoom>,
    recorder: Option<recorder::Recorder>,
    indicator: Option<HWND>,
    taskbar_created: u32,
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

/// Ponto de entrada do backend Windows.
pub fn run() {
    let cfg_dir = rustzoom_core::settings::config_dir();
    let _ = std::fs::create_dir_all(&cfg_dir);
    log::init(cfg_dir.join("rustzoom.log"));
    log::info(format!("RustZoom {} iniciando", rustzoom_core::VERSION));

    unsafe {
        // Instância única por sessão de usuário.
        let _mutex = CreateMutexW(
            None,
            true,
            w!("Local\\dev.rustzoom.RustZoom.SingleInstance"),
        );
        if GetLastError() == ERROR_ALREADY_EXISTS {
            util::message_box(
                None,
                "O RustZoom já está em execução (veja o ícone na bandeja do sistema).",
                false,
            );
            return;
        }
        // O manifest já declara PerMonitorV2; a chamada é redundante mas inofensiva.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_HOTKEY_CLASS | ICC_STANDARD_CLASSES,
        };
        let _ = InitCommonControlsEx(&icc);

        let (settings, load_error) = match Settings::load(&settings_path()) {
            Ok(s) => (s, None),
            Err(e) => (Settings::default(), Some(e.to_string())),
        };
        if !settings_path().exists() {
            let _ = settings.save(&settings_path());
        }

        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(main_wndproc),
            hInstance: hinst.into(),
            lpszClassName: MAIN_CLASS,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let wc2 = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(indicator_wndproc),
            hInstance: hinst.into(),
            lpszClassName: INDICATOR_CLASS,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassExW(&wc2);
        overlay::register_class();
        settings_ui::register_class();

        // Janela oculta: recebe hotkeys, eventos da bandeja e timers. Nunca é exibida.
        let hwnd = match CreateWindowExW(
            WINDOW_EX_STYLE(0),
            MAIN_CLASS,
            w!("RustZoom"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinst.into()),
            None,
        ) {
            Ok(h) => h,
            Err(e) => {
                util::message_box(
                    None,
                    &format!("Falha ao criar a janela principal: {e}"),
                    true,
                );
                return;
            }
        };
        MAIN_HWND.store(hwnd.0 as isize, std::sync::atomic::Ordering::SeqCst);

        let tray = Tray::new(hwnd);
        if !tray.add() {
            log::warn("Shell_NotifyIcon(NIM_ADD) falhou; o Explorer pode não estar pronto");
        }
        let font = fonts::load_font(&settings.draw.font_file, &settings.draw.font_family);
        if font.is_none() {
            log::warn("nenhuma fonte carregada: ferramenta de texto indisponível");
        }
        let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
        APP.with(|a| {
            *a.borrow_mut() = Some(App {
                hwnd,
                settings,
                tray,
                font,
                live: None,
                recorder: None,
                indicator: None,
                taskbar_created,
            })
        });

        apply_hotkeys(true);
        if let Some(err) = load_error {
            with_app(|a| {
                a.tray.balloon(
                    "Configuração inválida",
                    &format!("Usando padrões. {err}"),
                    true,
                )
            });
            log::error(format!("settings.toml inválido: {err}"));
        }
        // Mantém a chave Run coerente com a preferência.
        with_app(|a| {
            if a.settings.general.start_with_os != util::autostart_enabled() {
                let _ = util::set_autostart(a.settings.general.start_with_os);
            }
        });
        log::info("pronto: aguardando atalhos");

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if settings_ui::is_dialog_message(&msg) {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        // Encerramento: libera tudo explicitamente.
        overlay::close();
        let app = APP.with(|a| a.borrow_mut().take());
        if let Some(mut app) = app {
            hotkeys::unregister_all(app.hwnd);
            if let Some(mut l) = app.live.take() {
                l.stop();
            }
            if let Some(r) = app.recorder.take() {
                r.stop_and_wait();
            }
            drop(app); // remove o ícone da bandeja (Drop de Tray)
        }
        live_zoom::shutdown();
        log::info("encerrado");
    }
}

/// (Re)registra os atalhos globais conforme as preferências.
fn apply_hotkeys(startup: bool) {
    let problems = with_app(|a| {
        hotkeys::unregister_all(a.hwnd);
        let (list, mut problems) = a.settings.hotkeys.resolve();
        problems.extend(hotkeys::register_all(a.hwnd, &list));
        for p in &problems {
            log::warn(format!("atalho: {p}"));
        }
        if !problems.is_empty() {
            a.tray
                .balloon("Conflito de atalhos", &problems.join("\n"), true);
        } else if startup {
            a.tray.balloon(
                "RustZoom em execução",
                "Ctrl+1 zoom · Ctrl+2 desenhar · Ctrl+3 timer · Ctrl+4 live zoom · Ctrl+5 gravar · Ctrl+6 recortar",
                false,
            );
        }
        problems
    });
    let _ = problems;
}

fn session_overlay(kind: SessionKind) {
    let (cfg, font, dir, settings) = match with_app(|a| {
        (
            a.settings.session_config(),
            a.font.clone(),
            util::capture_dir(&a.settings.capture.directory),
            a.settings.clone(),
        )
    }) {
        Some(v) => v,
        None => return,
    };
    let cur = cursor_pos();
    let mon = monitor_rect_at(cur);
    let img = match capture::capture_rect(&mon, false) {
        Ok(i) => i,
        Err(e) => {
            notify("Falha na captura", &e.message().to_string(), true);
            return;
        }
    };
    let (w, h) = (rect_w(&mon), rect_h(&mon));
    let rel = Point::new((cur.x - mon.left) as f32, (cur.y - mon.top) as f32);
    let session = Session::new(kind, w as f32, h as f32, rel, cfg);
    let comp = rustzoom_render::Compositor::new(img, font);
    open_overlay(mon, Content::Session { session, comp }, dir, &settings);
}

fn open_overlay(mon: RECT, content: Content, dir: std::path::PathBuf, s: &Settings) {
    let ov = Overlay {
        hwnd: HWND::default(),
        origin: POINT {
            x: mon.left,
            y: mon.top,
        },
        width: rect_w(&mon),
        height: rect_h(&mon),
        content,
        capture_dir: dir,
        play_sound: s.timer.play_sound,
        sound_file: s.timer.sound_file.clone(),
        ticking: false,
    };
    if let Err(e) = overlay::open(ov) {
        notify("Falha ao abrir o overlay", &e.message().to_string(), true);
    }
}

fn notify(title: &str, text: &str, warning: bool) {
    if warning {
        log::warn(format!("{title}: {text}"));
    }
    with_app(|a| a.tray.balloon(title, text, warning));
}

/// Toca o som de alerta (arquivo .wav configurado ou som do sistema).
pub fn play_alert(file: &str) {
    use windows::Win32::Media::Audio::{
        PlaySoundW, SND_ALIAS, SND_ASYNC, SND_FILENAME, SND_NODEFAULT,
    };
    unsafe {
        if !file.trim().is_empty() {
            let f = wide(file.trim());
            if PlaySoundW(
                PCWSTR(f.as_ptr()),
                None,
                SND_FILENAME | SND_ASYNC | SND_NODEFAULT,
            )
            .as_bool()
            {
                return;
            }
        }
        let _ = PlaySoundW(w!("SystemExclamation"), None, SND_ALIAS | SND_ASYNC);
    }
}

fn on_action(a: Action) {
    if !a.is_available() {
        return;
    }
    let active = overlay::active_kind();
    let live_on = with_app(|app| app.live.is_some()).unwrap_or(false);
    match a {
        Action::Zoom => {
            if active == Some(ActiveKind::Zoom) {
                overlay::close();
            } else {
                stop_live_zoom();
                session_overlay(SessionKind::Zoom);
            }
        }
        Action::Draw => {
            if active == Some(ActiveKind::Draw) {
                overlay::close();
            } else if active == Some(ActiveKind::Zoom) {
                overlay::enter_drawing_if_zoom();
            } else if live_on {
                draw_on_live_zoom();
            } else {
                session_overlay(SessionKind::Draw);
            }
        }
        Action::Snip | Action::SnipSave => {
            if active == Some(ActiveKind::Snip) {
                overlay::close();
            } else {
                stop_live_zoom();
                session_overlay(SessionKind::Snip(if a == Action::Snip {
                    SnipPurpose::Copy
                } else {
                    SnipPurpose::Save
                }));
            }
        }
        Action::Timer => {
            if active == Some(ActiveKind::Timer) {
                overlay::close();
                cancel_timer();
            } else {
                show_timer(true);
            }
        }
        Action::LiveZoom => {
            if live_on {
                stop_live_zoom();
            } else {
                overlay::close();
                start_live_zoom();
            }
        }
        Action::Record => {
            if with_app(|app| app.recorder.is_some()).unwrap_or(false) {
                stop_recording();
            } else {
                let mon = monitor_rect_at(cursor_pos());
                start_recording(mon);
            }
        }
        Action::RecordRegion => {
            if with_app(|app| app.recorder.is_some()).unwrap_or(false) {
                stop_recording();
            } else {
                session_overlay(SessionKind::Snip(SnipPurpose::Record));
            }
        }
        Action::DemoType | Action::Panorama => {}
    }
}

// ---------------------------------------------------------------- Temporizador

fn show_timer(start_if_none: bool) {
    let now = Instant::now();
    let Some((dur, font, settings)) = with_app(|a| {
        (
            a.settings.timer_duration(),
            a.font.clone(),
            a.settings.clone(),
        )
    }) else {
        return;
    };
    TIMER.with(|t| {
        let mut t = t.borrow_mut();
        if t.is_none() && start_if_none {
            *t = Some(BreakTimer::start(dur, now));
        }
    });
    if TIMER.with(|t| t.borrow().is_none()) {
        return;
    }
    unsafe {
        let _ = KillTimer(Some(app_hwnd()), TIMER_BREAK_DEADLINE);
    }
    let mon = monitor_rect_at(cursor_pos());
    let bg = match capture::capture_rect(&mon, false) {
        Ok(img) => rustzoom_render::pixmap_from_image(img),
        Err(_) => rustzoom_render::new_pixmap(rect_w(&mon) as u32, rect_h(&mon) as u32),
    };
    let target = rustzoom_render::new_pixmap(rect_w(&mon) as u32, rect_h(&mon) as u32);
    open_overlay(
        mon,
        Content::Timer {
            background: bg,
            target,
            font,
            alerted: false,
        },
        std::path::PathBuf::new(),
        &settings,
    );
}

fn cancel_timer() {
    TIMER.with(|t| *t.borrow_mut() = None);
    unsafe {
        let _ = KillTimer(Some(app_hwnd()), TIMER_BREAK_DEADLINE);
    }
}

/// Com a janela oculta, agenda um único timer para o momento do término.
fn schedule_timer_deadline() {
    let ms = TIMER.with(|t| {
        t.borrow()
            .as_ref()
            .and_then(|t| t.deadline())
            .map(|d| d.saturating_duration_since(Instant::now()).as_millis() as u32)
    });
    if let Some(ms) = ms {
        unsafe {
            SetTimer(Some(app_hwnd()), TIMER_BREAK_DEADLINE, ms.max(10), None);
        }
    }
}

// ---------------------------------------------------------------- Live Zoom

fn start_live_zoom() {
    let cur = cursor_pos();
    let mon = monitor_rect_at(cur);
    let r = with_app(|a| {
        let level = a.settings.zoom.live_initial_level;
        let refresh = a.settings.zoom.live_refresh_ms;
        match live_zoom::LiveZoom::start(level, mon) {
            Ok(l) => {
                a.live = Some(l);
                unsafe {
                    SetTimer(Some(a.hwnd), TIMER_LIVE, refresh, None);
                }
                // Controles temporários enquanto o Live Zoom está ativo.
                let up = Hotkey::parse("Ctrl+Up").unwrap();
                let down = Hotkey::parse("Ctrl+Down").unwrap();
                hotkeys::register_raw(a.hwnd, hotkeys::ID_LIVE_IN, &up);
                hotkeys::register_raw(a.hwnd, hotkeys::ID_LIVE_OUT, &down);
                unsafe {
                    let _ = windows::Win32::UI::Input::KeyboardAndMouse::RegisterHotKey(
                        Some(a.hwnd),
                        hotkeys::ID_LIVE_ESC,
                        windows::Win32::UI::Input::KeyboardAndMouse::MOD_NOREPEAT,
                        0x1B,
                    );
                }
                Ok(())
            }
            Err(e) => Err(e),
        }
    });
    if let Some(Err(e)) = r {
        notify("Live Zoom indisponível", &e, true);
    }
}

fn stop_live_zoom() {
    with_app(|a| {
        if let Some(mut l) = a.live.take() {
            l.stop();
            unsafe {
                let _ = KillTimer(Some(a.hwnd), TIMER_LIVE);
            }
            for id in [
                hotkeys::ID_LIVE_IN,
                hotkeys::ID_LIVE_OUT,
                hotkeys::ID_LIVE_ESC,
            ] {
                hotkeys::unregister(a.hwnd, id);
            }
        }
    });
}

/// Ctrl+2 durante o Live Zoom: congela a mesma vista e abre o modo desenho.
fn draw_on_live_zoom() {
    let cur = cursor_pos();
    let Some(Some((level, mon))) = with_app(|a| a.live.as_ref().map(|l| (l.level, l.monitor)))
    else {
        return;
    };
    stop_live_zoom();
    // Dá tempo ao DWM de remover a ampliação antes da captura.
    std::thread::sleep(std::time::Duration::from_millis(60));
    let Some((cfg, font, dir, settings)) = with_app(|a| {
        (
            a.settings.session_config(),
            a.font.clone(),
            util::capture_dir(&a.settings.capture.directory),
            a.settings.clone(),
        )
    }) else {
        return;
    };
    let img = match capture::capture_rect(&mon, false) {
        Ok(i) => i,
        Err(e) => {
            notify("Falha na captura", &e.message().to_string(), true);
            return;
        }
    };
    let rel = Point::new((cur.x - mon.left) as f32, (cur.y - mon.top) as f32);
    let session =
        Session::new_zoom_drawing(rect_w(&mon) as f32, rect_h(&mon) as f32, rel, level, cfg);
    let comp = rustzoom_render::Compositor::new(img, font);
    open_overlay(mon, Content::Session { session, comp }, dir, &settings);
}

// ---------------------------------------------------------------- Gravação

fn start_recording(rect: RECT) {
    overlay::close();
    // O Live Zoom continua ativo: a ampliação do DWM aparece na captura,
    // permitindo gravar demonstrações já ampliadas.
    let res = with_app(|a| {
        let dir = util::recording_dir(&a.settings.recording.directory);
        let path = unique_path(
            &dir,
            &timestamped_name("RustZoom_Rec", util::local_now(), "mp4"),
        );
        let params = recorder::RecordingParams {
            rect,
            fps: a.settings.recording.fps,
            bitrate_kbps: a.settings.recording.bitrate_kbps,
            cursor: a.settings.recording.capture_cursor,
            path: path.clone(),
        };
        log::info(format!(
            "gravação iniciada: {} ({}x{})",
            path.display(),
            rect_w(&rect),
            rect_h(&rect)
        ));
        a.recorder = Some(recorder::Recorder::start(params, |r| {
            post_app(AppMsg::RecordingFinished(r))
        }));
        a.tray
            .set_recording(true, "RustZoom — gravando (Ctrl+5 para parar)");
        unsafe {
            SetTimer(Some(a.hwnd), TIMER_REC_UI, 500, None);
        }
        a.indicator = create_indicator(&rect);
    });
    if res.is_none() {
        log::error("não foi possível iniciar a gravação (estado ocupado)");
    }
}

fn stop_recording() {
    with_app(|a| {
        if let Some(r) = &a.recorder {
            r.request_stop();
        }
        // O Recorder é descartado quando o thread avisar (RecordingFinished).
        if let Some(h) = a.indicator.take() {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
        unsafe {
            let _ = KillTimer(Some(a.hwnd), TIMER_REC_UI);
        }
        a.tray
            .set_recording(false, &format!("RustZoom {}", rustzoom_core::VERSION));
    });
}

/// Pequena janela "● REC" no topo do monitor. Marcada com
/// `WDA_EXCLUDEFROMCAPTURE` para não aparecer no próprio vídeo.
fn create_indicator(rect: &RECT) -> Option<HWND> {
    let mon = monitor_rect_at(POINT {
        x: rect.left + 1,
        y: rect.top + 1,
    });
    let dpi_scale = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() } as f32 / 96.0;
    let (w, h) = ((300.0 * dpi_scale) as i32, (30.0 * dpi_scale) as i32);
    let x = mon.left + (rect_w(&mon) - w) / 2;
    let y = mon.top + (4.0 * dpi_scale) as i32;
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
            INDICATOR_CLASS,
            w!("RustZoom REC"),
            WS_POPUP,
            x,
            y,
            w,
            h,
            None,
            None,
            Some(GetModuleHandleW(None).ok()?.into()),
            None,
        )
        .ok()?;
        let _ = windows::Win32::UI::WindowsAndMessaging::SetLayeredWindowAttributes(
            hwnd,
            windows::Win32::Foundation::COLORREF(0),
            215,
            LWA_ALPHA,
        );
        if SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE).is_err() {
            log::warn("WDA_EXCLUDEFROMCAPTURE indisponível (Windows anterior ao 10 2004?)");
        }
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        Some(hwnd)
    }
}

unsafe extern "system" fn indicator_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let bg = CreateSolidBrush(windows::Win32::Foundation::COLORREF(0x00201818));
                FillRect(hdc, &rc, bg);
                let _ = DeleteObject(bg.into());
                let elapsed = with_app(|a| a.recorder.as_ref().map(|r| r.elapsed()))
                    .flatten()
                    .unwrap_or_default();
                let text = format!(
                    "●  REC {}   ·   Ctrl+5 para parar",
                    format_mmss_floor(elapsed)
                );
                let font = CreateFontW(
                    -(rect_h(&rc) * 55 / 100),
                    0,
                    0,
                    0,
                    FW_SEMIBOLD.0 as i32,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    Default::default(),
                    Default::default(),
                    CLEARTYPE_QUALITY,
                    0,
                    w!("Segoe UI"),
                );
                let old = SelectObject(hdc, font.into());
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, windows::Win32::Foundation::COLORREF(0x004040FF));
                let mut t = wide(&text);
                let len = t.len() - 1;
                DrawTextW(
                    hdc,
                    &mut t[..len],
                    &mut rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                SelectObject(hdc, old);
                let _ = DeleteObject(font.into());
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn format_mmss_floor(d: std::time::Duration) -> String {
    let s = d.as_secs();
    format!("{:02}:{:02}", s / 60, s % 60)
}

// ---------------------------------------------------------------- Menu da bandeja

fn show_tray_menu() {
    let Some((hwnd, settings, recording, live)) = with_app(|a| {
        (
            a.hwnd,
            a.settings.clone(),
            a.recorder.is_some(),
            a.live.is_some(),
        )
    }) else {
        return;
    };
    let timer_hidden = TIMER.with(|t| {
        t.borrow()
            .as_ref()
            .map(|t| format_mmss(t.remaining(Instant::now())))
    });
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let add = |id: u32, text: &str, flags: MENU_ITEM_FLAGS| {
            let t = wide(text);
            let _ = AppendMenuW(menu, flags, id as usize, PCWSTR(t.as_ptr()));
        };
        for a in Action::ALL {
            let key = settings
                .hotkeys
                .get(a)
                .map(|s| s.to_string())
                .unwrap_or_default();
            let mut label = a.label_pt().to_string();
            if a == Action::Record && recording {
                label = "Parar gravação".into();
            }
            if a == Action::LiveZoom && live {
                label = "Desligar Live Zoom".into();
            }
            if !a.is_available() {
                label.push_str(" (planejado)");
            }
            let text = if key.is_empty() {
                label
            } else {
                format!("{label}\t{key}")
            };
            add(
                a.id(),
                &text,
                if a.is_available() {
                    MF_STRING
                } else {
                    MF_STRING | MF_GRAYED
                },
            );
        }
        add(0, "", MF_SEPARATOR);
        if let Some(rem) = &timer_hidden {
            if overlay::active_kind() != Some(ActiveKind::Timer) {
                add(
                    CMD_SHOW_TIMER,
                    &format!("Mostrar temporizador ({rem})"),
                    MF_STRING,
                );
            }
        }
        if recording {
            add(CMD_STOP_REC, "Parar gravação", MF_STRING);
        }
        add(CMD_OPEN_CAPTURES, "Abrir pasta de capturas", MF_STRING);
        add(CMD_OPEN_VIDEOS, "Abrir pasta de gravações", MF_STRING);
        add(CMD_SETTINGS, "Configurações...", MF_STRING);
        add(
            CMD_AUTOSTART,
            "Iniciar com o Windows",
            if util::autostart_enabled() {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING
            },
        );
        add(CMD_ABOUT, "Sobre o RustZoom", MF_STRING);
        add(0, "", MF_SEPARATOR);
        add(CMD_EXIT, "Sair", MF_STRING);

        let pt = cursor_pos();
        // Necessário para o menu fechar ao clicar fora (documentação do TrackPopupMenu).
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            None,
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        handle_command(cmd.0 as u32);
    }
}

fn handle_command(cmd: u32) {
    if cmd == 0 {
        return;
    }
    if let Some(a) = Action::from_id(cmd) {
        // Pequena espera para o menu sumir antes de capturar a tela.
        std::thread::sleep(std::time::Duration::from_millis(150));
        on_action(a);
        return;
    }
    match cmd {
        CMD_EXIT => unsafe { PostQuitMessage(0) },
        CMD_ABOUT => util::message_box(
            None,
            &format!(
                "RustZoom {}\n\n\
                 Ferramenta pessoal de zoom, anotação, captura, gravação e temporizador para apresentações.\n\n\
                 Implementação independente em Rust, inspirada nas funcionalidades documentadas do Sysinternals ZoomIt. \
                 Não é um produto Microsoft nem uma versão oficial do ZoomIt.\n\n\
                 Configurações: {}\n\
                 Sem telemetria. Nada é enviado para a internet.",
                rustzoom_core::VERSION,
                settings_path().display()
            ),
            false,
        ),
        CMD_SETTINGS => {
            if let Some(s) = with_app(|a| a.settings.clone()) {
                settings_ui::open(s);
            }
        }
        CMD_OPEN_CAPTURES | CMD_OPEN_VIDEOS => {
            if let Some(dir) = with_app(|a| {
                if cmd == CMD_OPEN_CAPTURES {
                    util::capture_dir(&a.settings.capture.directory)
                } else {
                    util::recording_dir(&a.settings.recording.directory)
                }
            }) {
                let _ = std::fs::create_dir_all(&dir);
                util::shell_open(&dir);
            }
        }
        CMD_AUTOSTART => {
            let enable = !util::autostart_enabled();
            match util::set_autostart(enable) {
                Ok(()) => {
                    with_app(|a| {
                        a.settings.general.start_with_os = enable;
                        let _ = a.settings.save(&settings_path());
                    });
                }
                Err(e) => notify("Inicialização automática", &e, true),
            }
        }
        CMD_SHOW_TIMER => show_timer(false),
        CMD_STOP_REC => stop_recording(),
        _ => {}
    }
}

/// Aplica preferências salvas pela janela de configurações.
pub fn apply_settings(new: Settings) -> Result<(), String> {
    new.save(&settings_path()).map_err(|e| e.to_string())?;
    let font_changed = with_app(|a| {
        let changed = a.settings.draw.font_family != new.draw.font_family
            || a.settings.draw.font_file != new.draw.font_file;
        a.settings = new.clone();
        changed
    })
    .unwrap_or(false);
    if font_changed {
        let f = fonts::load_font(&new.draw.font_file, &new.draw.font_family);
        with_app(|a| a.font = f);
    }
    if new.general.start_with_os != util::autostart_enabled() {
        util::set_autostart(new.general.start_with_os)?;
    }
    apply_hotkeys(false);
    log::info("preferências aplicadas");
    Ok(())
}

pub fn current_settings_problems() -> Vec<String> {
    with_app(|a| a.settings.hotkeys.resolve().1).unwrap_or_default()
}

unsafe extern "system" fn main_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_HOTKEY => {
                let id = wparam.0 as i32;
                match id {
                    hotkeys::ID_LIVE_IN | hotkeys::ID_LIVE_OUT => {
                        with_app(|a| {
                            let step = a.settings.zoom.step;
                            if let Some(l) = a.live.as_mut() {
                                l.zoom_by(if id == hotkeys::ID_LIVE_IN {
                                    step
                                } else {
                                    1.0 / step
                                });
                            }
                        });
                    }
                    hotkeys::ID_LIVE_ESC => stop_live_zoom(),
                    _ => {
                        if let Some(a) = Action::from_id(id as u32) {
                            on_action(a);
                        }
                    }
                }
                LRESULT(0)
            }
            WM_TIMER => {
                match wparam.0 {
                    TIMER_LIVE => {
                        let c = cursor_pos();
                        let failed = with_app(|a| {
                            a.live
                                .as_mut()
                                .map(|l| !l.tick((c.x, c.y)))
                                .unwrap_or(false)
                        })
                        .unwrap_or(false);
                        if failed {
                            stop_live_zoom();
                            notify("Live Zoom", "MagSetFullscreenTransform falhou", true);
                        }
                    }
                    TIMER_REC_UI => {
                        with_app(|a| {
                            if let Some(h) = a.indicator {
                                let _ = InvalidateRect(Some(h), None, false);
                            }
                        });
                    }
                    TIMER_BREAK_DEADLINE => {
                        let _ = KillTimer(Some(hwnd), TIMER_BREAK_DEADLINE);
                        let expired = TIMER.with(|t| {
                            t.borrow()
                                .as_ref()
                                .map(|t| t.is_expired(Instant::now()))
                                .unwrap_or(false)
                        });
                        if expired {
                            notify("Temporizador", "Tempo esgotado!", false);
                            if let Some((play, file)) = with_app(|a| {
                                (
                                    a.settings.timer.play_sound,
                                    a.settings.timer.sound_file.clone(),
                                )
                            }) {
                                if play {
                                    play_alert(&file);
                                }
                            }
                        } else {
                            schedule_timer_deadline();
                        }
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_APP_TRAY => {
                let event = (lparam.0 & 0xFFFF) as u32;
                match event {
                    WM_CONTEXTMENU | WM_RBUTTONUP => show_tray_menu(),
                    WM_LBUTTONDBLCLK => handle_command(CMD_SETTINGS),
                    // NIN_SELECT (clique simples) também abre o menu, para ser descobrível.
                    0x400 /* NIN_SELECT */ | 0x401 /* NIN_KEYSELECT */ => show_tray_menu(),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_APP_MSG => {
                let m = Box::from_raw(lparam.0 as *mut AppMsg);
                match *m {
                    AppMsg::Notify(t, b, warn) => notify(&t, &b, warn),
                    AppMsg::RecordRegion(r) => {
                        // Aguarda o overlay de seleção sumir da tela.
                        std::thread::sleep(std::time::Duration::from_millis(80));
                        start_recording(r);
                    }
                    AppMsg::TimerHidden => schedule_timer_deadline(),
                    AppMsg::TimerCancelled => cancel_timer(),
                    AppMsg::RecordingFinished(r) => {
                        stop_recording();
                        with_app(|a| a.recorder = None);
                        match r {
                            Ok(s) => {
                                log::info(format!(
                                    "gravação concluída: {} — {} quadros, {:.1}s, {}x{}",
                                    s.path.display(),
                                    s.frames,
                                    s.duration.as_secs_f32(),
                                    s.width,
                                    s.height
                                ));
                                notify("Gravação salva", &s.path.display().to_string(), false);
                            }
                            Err(e) => {
                                log::error(format!("gravação falhou: {e}"));
                                notify("Falha na gravação", &e, true);
                            }
                        }
                    }
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => {
                let tc = with_app(|a| a.taskbar_created).unwrap_or(0);
                if tc != 0 && msg == tc {
                    with_app(|a| a.tray.add());
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
    }
}
