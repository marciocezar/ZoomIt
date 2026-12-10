//! Backend macOS (Apple Silicon) do RustZoom: aplicativo de **barra de menus**.
//!
//! - `NSApplicationActivationPolicy::Accessory`: sem ícone permanente no Dock.
//! - `NSStatusItem` com ícone "template" (adapta-se ao tema claro/escuro).
//! - Atalhos globais via Carbon `RegisterEventHotKey` (sem permissão extra).
//! - Captura via ScreenCaptureKit (permissão "Gravação de Tela" pedida só na
//!   primeira vez que uma função de captura é usada).
//! - Zoom, desenho, recorte e temporizador reutilizam `rustzoom-core` e
//!   `rustzoom-render` — exatamente a mesma lógica do Windows.
//!
//! **Estado de validação:** este código é verificado com
//! `cargo check --target aarch64-apple-darwin` no host Windows, mas só pode ser
//! linkado, executado e testado em um Mac. Ver `reports/macOS_Build_Report.md`.

mod capture;
mod clipboard;
mod ffi;
mod hotkeys;
mod live_zoom;
mod overlay;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, ProtocolObject};
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAlert, NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSImage, NSMenu,
    NSMenuItem, NSSound, NSStatusBar, NSStatusItem, NSVariableStatusItemLength,
};
use objc2_foundation::{
    NSData, NSNotification, NSObject, NSObjectProtocol, NSSize, NSString, NSTimer,
};
use overlay::{ActiveKind, Content};
use rustzoom_core::actions::Action;
use rustzoom_core::geometry::Point;
use rustzoom_core::log;
use rustzoom_core::naming::{LocalDateTime, timestamped_name, unique_path};
use rustzoom_core::session::{Session, SessionKind, SnipPurpose};
use rustzoom_core::settings::{Settings, settings_path};
use rustzoom_core::timer::BreakTimer;
use rustzoom_render::FontHandle;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::Instant;

// Comandos de menu (tags). As ações usam o próprio `Action::id()` (1..=10).
const CMD_ABOUT: isize = 900;
const CMD_PREFS: isize = 901;
const CMD_RELOAD: isize = 902;
const CMD_OPEN_CAPTURES: isize = 903;
const CMD_PERMISSIONS: isize = 904;
const CMD_LOGIN: isize = 905;
const CMD_QUIT: isize = 906;
const CMD_SHOW_TIMER: isize = 907;

struct App {
    settings: Settings,
    font: Option<FontHandle>,
    _status: Retained<NSStatusItem>,
    login_item: Option<Retained<NSMenuItem>>,
    deadline: Option<Retained<NSTimer>>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static CONTROLLER: RefCell<Option<Retained<Controller>>> = const { RefCell::new(None) };
    pub(crate) static TIMER: RefCell<Option<BreakTimer>> = const { RefCell::new(None) };
}

define_class!(
    // SAFETY: NSObject não tem requisitos de subclasse; sem Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RZController"]
    pub struct Controller;

    impl Controller {
        #[unsafe(method(menuAction:))]
        fn menu_action(&self, sender: &NSMenuItem) {
            handle_command(sender.tag());
        }

        #[unsafe(method(overlayTick:))]
        fn overlay_tick(&self, _t: &AnyObject) {
            overlay::on_tick();
        }

        #[unsafe(method(liveTick:))]
        fn live_tick(&self, _t: &AnyObject) {
            live_zoom::on_tick();
        }

        #[unsafe(method(timerDeadline:))]
        fn timer_deadline(&self, _t: &AnyObject) {
            on_timer_deadline();
        }
    }

    unsafe impl NSObjectProtocol for Controller {}

    unsafe impl NSApplicationDelegate for Controller {
        #[unsafe(method(applicationWillTerminate:))]
        fn will_terminate(&self, _n: &NSNotification) {
            live_zoom::stop();
            overlay::close();
            hotkeys::unregister_all();
            log::info("encerrado");
        }
    }
);

pub(crate) fn controller() -> Retained<Controller> {
    CONTROLLER
        .with(|c| c.borrow().clone())
        .expect("controlador inicializado")
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

pub fn run() {
    let cfg_dir = rustzoom_core::settings::config_dir();
    let _ = std::fs::create_dir_all(&cfg_dir);
    log::init(cfg_dir.join("rustzoom.log"));
    log::info(format!(
        "RustZoom {} iniciando (macOS)",
        rustzoom_core::VERSION
    ));

    let mtm = MainThreadMarker::new().expect("deve rodar no thread principal");
    let app = NSApplication::sharedApplication(mtm);
    // Somente barra de menus: sem ícone no Dock.
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let ctrl: Retained<Controller> = unsafe { msg_send![Controller::alloc(mtm), init] };
    app.setDelegate(Some(ProtocolObject::from_ref(&*ctrl)));
    CONTROLLER.with(|c| *c.borrow_mut() = Some(ctrl.clone()));

    let settings = Settings::load(&settings_path()).unwrap_or_else(|e| {
        log::error(format!("settings.toml inválido: {e}; usando padrões"));
        Settings::default()
    });
    if !settings_path().exists() {
        let _ = settings.save(&settings_path());
    }
    let font = load_font(&settings);

    let status = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
    if let Some(button) = status.button(mtm) {
        let png = rustzoom_render::icon::icon_png(44, rustzoom_render::icon::IconVariant::Template);
        let data = NSData::with_bytes(&png);
        if let Some(img) = NSImage::initWithData(NSImage::alloc(), &data) {
            img.setSize(NSSize::new(22.0, 22.0));
            img.setTemplate(true);
            button.setImage(Some(&img));
        } else {
            button.setTitle(&NSString::from_str("RZ"));
        }
        button.setToolTip(Some(&NSString::from_str(&format!(
            "RustZoom {}",
            rustzoom_core::VERSION
        ))));
    }
    let (menu, login_item) = build_menu(mtm, &settings, &ctrl);
    status.setMenu(Some(&menu));

    APP.with(|a| {
        *a.borrow_mut() = Some(App {
            settings,
            font,
            _status: status,
            login_item,
            deadline: None,
        });
    });
    apply_hotkeys();
    log::info("pronto: aguardando atalhos");
    app.run();
}

fn load_font(s: &Settings) -> Option<FontHandle> {
    if !s.draw.font_file.trim().is_empty() {
        if let Ok(f) = FontHandle::load(Path::new(s.draw.font_file.trim())) {
            return Some(f);
        }
    }
    // Resolução simples de família para arquivo nas pastas de fontes do sistema.
    let fam = s.draw.font_family.trim();
    for dir in [
        "/System/Library/Fonts",
        "/System/Library/Fonts/Supplemental",
        "/Library/Fonts",
    ] {
        for ext in ["ttf", "ttc", "otf"] {
            let p = Path::new(dir).join(format!("{fam}.{ext}"));
            if let Ok(f) = FontHandle::load(&p) {
                return Some(f);
            }
        }
    }
    rustzoom_render::text::default_system_font()
}

fn build_menu(
    mtm: MainThreadMarker,
    s: &Settings,
    ctrl: &Controller,
) -> (Retained<NSMenu>, Option<Retained<NSMenuItem>>) {
    let menu = NSMenu::new(mtm);
    menu.setAutoenablesItems(false);
    let add = |title: &str, tag: isize, enabled: bool| -> Retained<NSMenuItem> {
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &NSString::from_str(title),
                Some(sel!(menuAction:)),
                &NSString::from_str(""),
            )
        };
        unsafe { item.setTarget(Some(ctrl)) };
        item.setTag(tag);
        item.setEnabled(enabled);
        menu.addItem(&item);
        item
    };
    for a in Action::ALL {
        let key = s.hotkeys.get(a).unwrap_or("");
        let mut title = a.label_pt().to_string();
        if !a.is_available() {
            title.push_str(" (planejado)");
        }
        if !key.is_empty() {
            title = format!("{title}    {key}");
        }
        add(&title, a.id() as isize, a.is_available());
    }
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add("Mostrar temporizador", CMD_SHOW_TIMER, true);
    add("Abrir pasta de capturas", CMD_OPEN_CAPTURES, true);
    add("Preferências… (settings.toml)", CMD_PREFS, true);
    add("Recarregar preferências", CMD_RELOAD, true);
    add("Permissões…", CMD_PERMISSIONS, true);
    let login = add("Iniciar no login", CMD_LOGIN, login_service().is_some());
    login.setState(if login_enabled() { 1 } else { 0 });
    add("Sobre o RustZoom", CMD_ABOUT, true);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add("Encerrar RustZoom", CMD_QUIT, true);
    (menu, Some(login))
}

fn apply_hotkeys() {
    let Some(list) = with_app(|a| a.settings.hotkeys.resolve()) else {
        return;
    };
    let (ok, mut problems) = list;
    problems.extend(hotkeys::register_all(&ok));
    for p in &problems {
        log::warn(format!("atalho: {p}"));
    }
    if !problems.is_empty() {
        notify("Conflito de atalhos", &problems.join("\n"));
    }
}

/// Alerta modal simples (erros e avisos).
pub fn notify(title: &str, text: &str) {
    log::warn(format!("{title}: {text}"));
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(title));
    alert.setInformativeText(&NSString::from_str(text));
    alert.runModal();
}

pub fn play_alert() {
    if let Some(s) = NSSound::soundNamed(&NSString::from_str("Glass")) {
        s.play();
    }
}

fn local_now() -> LocalDateTime {
    // `date` respeita o fuso horário do sistema sem dependências extras.
    let out = std::process::Command::new("date")
        .arg("+%Y %m %d %H %M %S")
        .output()
        .ok();
    let v: Vec<u16> = out
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| {
            s.split_whitespace()
                .filter_map(|x| x.parse().ok())
                .collect()
        })
        .unwrap_or_default();
    if v.len() == 6 {
        LocalDateTime {
            year: v[0],
            month: v[1] as u8,
            day: v[2] as u8,
            hour: v[3] as u8,
            minute: v[4] as u8,
            second: v[5] as u8,
        }
    } else {
        LocalDateTime {
            year: 1970,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
        }
    }
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

fn capture_dir(s: &Settings) -> PathBuf {
    if s.capture.directory.trim().is_empty() {
        home().join("Pictures").join("RustZoom")
    } else {
        PathBuf::from(s.capture.directory.trim())
    }
}

pub fn save_png(dir: &Path, img: &rustzoom_render::Image) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = unique_path(dir, &timestamped_name("RustZoom", local_now(), "png"));
    let data = rustzoom_render::encode_png(img).map_err(|e| e.to_string())?;
    std::fs::write(&path, data).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

fn session_overlay(kind: SessionKind) {
    session_overlay_at(kind, None);
}

/// `live`: (nível, cursor em pixels) do Live Zoom, para congelar a mesma vista
/// já no modo desenho (Ctrl+2 durante o Live Zoom).
fn session_overlay_at(kind: SessionKind, live: Option<(f32, (f32, f32))>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some((cfg, font, dir, play)) = with_app(|a| {
        (
            a.settings.session_config(),
            a.font.clone(),
            capture_dir(&a.settings),
            a.settings.timer.play_sound,
        )
    }) else {
        return;
    };
    let Some(info) = capture::screen_under_mouse(mtm) else {
        return;
    };
    let img = match capture::capture(&info) {
        Ok(i) => i,
        Err(e) => {
            notify("Captura indisponível", &e);
            return;
        }
    };
    let (cx, cy) = info.to_pixels(objc2_app_kit::NSEvent::mouseLocation());
    let session = match live {
        Some((level, (lx, ly))) => Session::new_zoom_drawing(
            info.width_px as f32,
            info.height_px as f32,
            Point::new(lx, ly),
            level,
            cfg,
        ),
        None => Session::new(
            kind,
            info.width_px as f32,
            info.height_px as f32,
            Point::new(cx, cy),
            cfg,
        ),
    };
    let comp = rustzoom_render::Compositor::new(img, font);
    if let Err(e) = overlay::open(mtm, info, Content::Session { session, comp }, dir, play) {
        notify("Falha ao abrir o overlay", &e);
    }
}

fn show_timer(start_if_none: bool) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some((dur, font, play)) = with_app(|a| {
        (
            a.settings.timer_duration(),
            a.font.clone(),
            a.settings.timer.play_sound,
        )
    }) else {
        return;
    };
    TIMER.with(|t| {
        let mut t = t.borrow_mut();
        if t.is_none() && start_if_none {
            *t = Some(BreakTimer::start(dur, Instant::now()));
        }
    });
    if TIMER.with(|t| t.borrow().is_none()) {
        return;
    }
    with_app(|a| {
        if let Some(d) = a.deadline.take() {
            d.invalidate();
        }
    });
    let Some(info) = capture::screen_under_mouse(mtm) else {
        return;
    };
    // O fundo do temporizador usa a captura se houver permissão; senão, fundo liso.
    let bg = if capture::has_permission() {
        capture::capture(&info)
            .map(rustzoom_render::pixmap_from_image)
            .ok()
    } else {
        None
    }
    .unwrap_or_else(|| rustzoom_render::new_pixmap(info.width_px as u32, info.height_px as u32));
    let target = rustzoom_render::new_pixmap(info.width_px as u32, info.height_px as u32);
    if let Err(e) = overlay::open(
        mtm,
        info,
        Content::Timer {
            background: bg,
            target,
            font,
            alerted: false,
        },
        PathBuf::new(),
        play,
    ) {
        notify("Falha ao abrir o temporizador", &e);
    }
}

/// Com o temporizador oculto, agenda um NSTimer único para o término.
pub fn schedule_timer_deadline() {
    let secs = TIMER.with(|t| {
        t.borrow()
            .as_ref()
            .and_then(|t| t.deadline())
            .map(|d| d.saturating_duration_since(Instant::now()).as_secs_f64())
    });
    if let Some(secs) = secs {
        let ctrl = controller();
        let t = unsafe {
            NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                secs.max(0.01),
                &ctrl,
                sel!(timerDeadline:),
                None,
                false,
            )
        };
        with_app(|a| a.deadline = Some(t));
    }
}

fn on_timer_deadline() {
    with_app(|a| a.deadline = None);
    let expired = TIMER.with(|t| {
        t.borrow()
            .as_ref()
            .map(|t| t.is_expired(Instant::now()))
            .unwrap_or(false)
    });
    if expired {
        if with_app(|a| a.settings.timer.play_sound).unwrap_or(false) {
            play_alert();
        }
        notify("Temporizador", "Tempo esgotado!");
    } else {
        schedule_timer_deadline();
    }
}

fn start_live_zoom() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some((level, refresh)) = with_app(|a| {
        (
            a.settings.zoom.live_initial_level,
            a.settings.zoom.live_refresh_ms,
        )
    }) else {
        return;
    };
    let Some(info) = capture::screen_under_mouse(mtm) else {
        return;
    };
    let ctrl = controller();
    if let Err(e) = live_zoom::start(mtm, info, level, refresh, &ctrl) {
        live_zoom::stop();
        notify("Live Zoom indisponível", &e);
    }
}

/// Ctrl+2 durante o Live Zoom: congela a mesma vista e abre o modo desenho.
fn draw_on_live_zoom() {
    let (Some(level), Some(cursor)) = (live_zoom::level(), live_zoom::cursor_px()) else {
        return;
    };
    live_zoom::stop();
    session_overlay_at(SessionKind::Zoom, Some((level, cursor)));
}

/// Atalhos temporários (ver `hotkeys::register_temporary`).
pub fn on_temporary_hotkey(id: u32) {
    let step = with_app(|a| a.settings.zoom.step).unwrap_or(1.25);
    match id {
        hotkeys::ID_LIVE_IN => live_zoom::zoom_by(step),
        hotkeys::ID_LIVE_OUT => live_zoom::zoom_by(1.0 / step),
        hotkeys::ID_LIVE_ESC => live_zoom::stop(),
        _ => {}
    }
}

pub fn on_action(a: Action) {
    if !a.is_available() {
        return;
    }
    let active = overlay::active_kind();
    let live_on = live_zoom::is_active();
    match a {
        Action::Zoom => {
            if active == Some(ActiveKind::Zoom) {
                overlay::close();
            } else {
                live_zoom::stop();
                session_overlay(SessionKind::Zoom);
            }
        }
        Action::Draw => {
            if active == Some(ActiveKind::Draw) {
                overlay::close();
            } else if live_on && active.is_none() {
                draw_on_live_zoom();
            } else if !overlay::enter_drawing_if_zoom() {
                session_overlay(SessionKind::Draw);
            }
        }
        Action::Snip | Action::SnipSave => {
            if active == Some(ActiveKind::Snip) {
                overlay::close();
            } else {
                live_zoom::stop();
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
                TIMER.with(|t| *t.borrow_mut() = None);
            } else {
                show_timer(true);
            }
        }
        Action::LiveZoom => {
            if live_on {
                live_zoom::stop();
            } else {
                overlay::close();
                start_live_zoom();
            }
        }
        // Planejados no macOS (ver matriz de funcionalidades).
        Action::Record | Action::RecordRegion | Action::DemoType | Action::Panorama => {}
    }
}

fn login_service() -> Option<Retained<AnyObject>> {
    let cls = AnyClass::get(c"SMAppService")?;
    unsafe { msg_send![cls, mainAppService] }
}

fn login_enabled() -> bool {
    login_service()
        .map(|s| unsafe { msg_send![&*s, status] })
        .map(|st: isize| st == 1)
        .unwrap_or(false)
}

fn handle_command(tag: isize) {
    if let Some(a) = Action::from_id(tag as u32) {
        on_action(a);
        return;
    }
    match tag {
        CMD_QUIT => {
            if let Some(mtm) = MainThreadMarker::new() {
                NSApplication::sharedApplication(mtm).terminate(None);
            }
        }
        CMD_ABOUT => notify(
            &format!("RustZoom {}", rustzoom_core::VERSION),
            "Ferramenta pessoal de zoom, anotação, captura e temporizador para apresentações.\n\n\
             Implementação independente em Rust, inspirada nas funcionalidades documentadas do Sysinternals ZoomIt. \
             Não é um produto Microsoft nem uma versão oficial do ZoomIt.\n\nSem telemetria. Nada é enviado para a internet.",
        ),
        CMD_PREFS => {
            let _ = std::process::Command::new("open")
                .arg("-e")
                .arg(settings_path())
                .spawn();
        }
        CMD_RELOAD => match Settings::load(&settings_path()) {
            Ok(s) => {
                let f = load_font(&s);
                with_app(|a| {
                    a.settings = s;
                    a.font = f;
                });
                apply_hotkeys();
            }
            Err(e) => notify("settings.toml inválido", &e.to_string()),
        },
        CMD_OPEN_CAPTURES => {
            if let Some(dir) = with_app(|a| capture_dir(&a.settings)) {
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::process::Command::new("open").arg(dir).spawn();
            }
        }
        CMD_PERMISSIONS => {
            let granted = capture::has_permission();
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            let alert = NSAlert::new(mtm);
            alert.setMessageText(&NSString::from_str("Permissões do RustZoom"));
            alert.setInformativeText(&NSString::from_str(&format!(
                "Gravação de Tela e Áudio do Sistema: {}\nNecessária para zoom, desenho, recorte e fundo do temporizador.\n\n\
                 Acessibilidade / Monitoramento de Entrada: não necessárias (atalhos usam a API Carbon).\n\
                 Microfone / Câmera: não utilizados nesta versão.",
                if granted { "CONCEDIDA" } else { "NÃO CONCEDIDA" }
            )));
            alert.addButtonWithTitle(&NSString::from_str("Abrir Ajustes do Sistema"));
            alert.addButtonWithTitle(&NSString::from_str("Fechar"));
            if alert.runModal() == 1000 {
                let _ = std::process::Command::new("open")
                    .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
                    .spawn();
            }
        }
        CMD_LOGIN => {
            let Some(svc) = login_service() else { return };
            let enable = !login_enabled();
            let mut err: *mut AnyObject = std::ptr::null_mut();
            let ok: bool = unsafe {
                if enable {
                    msg_send![&*svc, registerAndReturnError: &mut err]
                } else {
                    msg_send![&*svc, unregisterAndReturnError: &mut err]
                }
            };
            if !ok {
                notify(
                    "Iniciar no login",
                    "O macOS recusou a alteração (o app precisa estar instalado como RustZoom.app).",
                );
            }
            with_app(|a| {
                a.settings.general.start_with_os = login_enabled();
                let _ = a.settings.save(&settings_path());
                if let Some(item) = &a.login_item {
                    item.setState(if a.settings.general.start_with_os {
                        1
                    } else {
                        0
                    });
                }
            });
        }
        CMD_SHOW_TIMER => show_timer(false),
        _ => {}
    }
}
