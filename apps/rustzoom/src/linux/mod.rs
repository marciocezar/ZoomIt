//! Backend Linux do RustZoom: aplicativo de **bandeja** para X11 e Wayland
//! (via XWayland).
//!
//! | Peça | Implementação |
//! |---|---|
//! | Bandeja | StatusNotifierItem (`ksni`, D-Bus) |
//! | Atalhos globais | `XGrabKey` na raiz (X11); no Wayland, `rustzoom --action` nos atalhos do ambiente |
//! | Captura | `GetImage` na raiz (X11); portal `Screenshot` (Wayland) |
//! | Overlay | janela X11 em tela cheia + `PutImage` do quadro BGRA |
//! | Clipboard | `arboard` (recuo: `wl-copy`/`xclip`) |
//! | Gravação | `ffmpeg -f x11grab` (X11) |
//! | Avisos | `org.freedesktop.Notifications` |
//! | Iniciar com a sessão | `~/.config/autostart/rustzoom.desktop` |
//!
//! Tudo roda num único laço (`poll` no socket X11 + um "despertador" para as
//! mensagens da bandeja/IPC/gravação). Sem eventos, o processo dorme: zero CPU
//! em repouso. Zoom, desenho, recorte e temporizador reutilizam
//! `rustzoom-core` e `rustzoom-render` — a mesma lógica do Windows e do macOS.

mod clipboard;
mod hotkeys;
mod ipc;
pub(crate) mod keysym;
mod overlay;
pub(crate) mod pixels;
mod portal;
mod recorder;
mod tray;
mod x11;

use overlay::{ActiveKind, After, Content, Overlay};
use rustzoom_core::actions::Action;
use rustzoom_core::geometry::Point;
use rustzoom_core::log;
use rustzoom_core::naming::{LocalDateTime, timestamped_name, unique_path};
use rustzoom_core::session::{Session, SessionKind, SnipPurpose};
use rustzoom_core::settings::{Settings, settings_path};
use rustzoom_core::timer::BreakTimer;
use rustzoom_render::{FontHandle, Image};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use tray::Cmd;
use x11::{MonRect, X};
use x11rb::connection::Connection;
use x11rb::protocol::Event;

/// Mensagens de outros threads (bandeja, IPC, gravação) para o laço principal.
#[derive(Clone, Debug)]
pub enum Msg {
    Action(Action),
    Cmd(Cmd),
    RecordingFinished(Result<String, String>),
}

/// Envia uma mensagem e acorda o `poll` do laço principal.
#[derive(Clone)]
pub struct Waker {
    tx: Sender<Msg>,
    pipe: Arc<UnixStream>,
}

impl Waker {
    pub fn send(&self, m: Msg) {
        if self.tx.send(m).is_ok() {
            let _ = (&*self.pipe).write(&[1]);
        }
    }
}

struct App {
    x: X,
    settings: Settings,
    font: Option<FontHandle>,
    hotkeys: hotkeys::Hotkeys,
    tray: Option<ksni::blocking::Handle<tray::RzTray>>,
    waker: Waker,
    overlay: Option<Overlay>,
    timer: Option<BreakTimer>,
    /// O temporizador está rodando oculto (avisa ao terminar).
    timer_hidden: bool,
    recorder: Option<recorder::Recorder>,
    clip: clipboard::Clip,
    quit: bool,
}

fn usage() -> String {
    let mut s = format!(
        "RustZoom {} — zoom, anotação, captura e temporizador para apresentações\n\n\
         Uso:\n  rustzoom                    inicia o aplicativo de bandeja\n  \
         rustzoom --action <ação>    envia uma ação à instância em execução\n  \
         rustzoom --selftest-pixels  verifica o formato de pixel do servidor X\n  \
         rustzoom --version | --help\n\nAções:\n",
        rustzoom_core::VERSION
    );
    for (n, d) in ipc::NAMES {
        s.push_str(&format!("  {n:<15} {d}\n"));
    }
    s.push_str(
        "\nNo Wayland, associe `rustzoom --action zoom` (etc.) aos atalhos do seu ambiente gráfico.\n",
    );
    s
}

pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => {}
        Some("--help" | "-h") => {
            print!("{}", usage());
            return;
        }
        Some("--version" | "-V") => {
            println!("RustZoom {}", rustzoom_core::VERSION);
            return;
        }
        Some("--action" | "-a") => {
            let r = args
                .get(1)
                .ok_or_else(|| "falta o nome da ação (veja --help)".to_string())
                .and_then(|a| ipc::send(a));
            if let Err(e) = r {
                eprintln!("rustzoom: {e}");
                std::process::exit(1);
            }
            return;
        }
        Some("--selftest-pixels") => {
            std::process::exit(match pixel_selftest() {
                Ok(msg) => {
                    println!("{msg}");
                    0
                }
                Err(e) => {
                    eprintln!("rustzoom: {e}");
                    1
                }
            });
        }
        Some(other) => {
            eprintln!("rustzoom: opção desconhecida '{other}'\n\n{}", usage());
            std::process::exit(2);
        }
    }
    if let Err(e) = run_app() {
        if e == ipc::ALREADY_RUNNING {
            // Abrir pelo menu de aplicativos com o app já ativo não é um erro.
            log::info(&e);
            eprintln!("rustzoom: {e} (use `rustzoom --action ...`)");
            portal::notify(
                "RustZoom",
                "O RustZoom já está em execução (ícone na bandeja).",
            );
            std::thread::sleep(Duration::from_millis(300));
            std::process::exit(1);
        }
        log::error(&e);
        eprintln!("rustzoom: {e}");
        portal::notify("RustZoom não pôde iniciar", &e);
        std::thread::sleep(Duration::from_millis(300));
        std::process::exit(1);
    }
}

fn run_app() -> Result<(), String> {
    let cfg_dir = rustzoom_core::settings::config_dir();
    let _ = std::fs::create_dir_all(&cfg_dir);
    log::init(cfg_dir.join("rustzoom.log"));
    log::info(format!(
        "RustZoom {} iniciando (Linux)",
        rustzoom_core::VERSION
    ));

    let x = X::connect()?;
    log::info(format!(
        "X11: display {}, {}x{}, sessão {}, pixels {}",
        x.display_name,
        x.screen_size().0,
        x.screen_size().1,
        if x.wayland {
            "Wayland (XWayland)"
        } else {
            "X11"
        },
        x.layout.describe()
    ));
    if !x.layout.is_supported() {
        return Err(format!(
            "formato de pixel do servidor X não suportado: {}",
            x.layout.describe()
        ));
    }

    let (tx, rx) = channel();
    let (wake_r, wake_w) = UnixStream::pair().map_err(|e| e.to_string())?;
    wake_r.set_nonblocking(true).map_err(|e| e.to_string())?;
    wake_w.set_nonblocking(true).map_err(|e| e.to_string())?;
    let waker = Waker {
        tx,
        pipe: Arc::new(wake_w),
    };

    let w2 = waker.clone();
    ipc::listen(move |c| match c {
        ipc::Command::Action(a) => w2.send(Msg::Action(a)),
        ipc::Command::ShowTimer => w2.send(Msg::Cmd(Cmd::ShowTimer)),
        ipc::Command::Reload => w2.send(Msg::Cmd(Cmd::Reload)),
        ipc::Command::Quit => w2.send(Msg::Cmd(Cmd::Quit)),
    })?;

    let settings = Settings::load(&settings_path()).unwrap_or_else(|e| {
        log::error(format!("settings.toml inválido: {e}; usando padrões"));
        Settings::default()
    });
    if !settings_path().exists() {
        let _ = settings.save(&settings_path());
    }
    let font = load_font(&settings);

    let mut app = App {
        x,
        settings,
        font,
        hotkeys: hotkeys::Hotkeys::default(),
        tray: None,
        waker,
        overlay: None,
        timer: None,
        timer_hidden: false,
        recorder: None,
        clip: clipboard::Clip::default(),
        quit: false,
    };
    app.settings.general.start_with_os = autostart_enabled();
    app.apply_hotkeys();
    app.start_tray();
    if app.x.wayland {
        log::info(
            "Wayland: atalhos do RustZoom só valem com uma janela X11 em foco; \
             configure `rustzoom --action zoom` etc. nos atalhos do ambiente gráfico",
        );
    }
    log::info("pronto: aguardando atalhos");
    let r = app.event_loop(&rx, &wake_r);
    app.shutdown();
    r
}

fn load_font(s: &Settings) -> Option<FontHandle> {
    if !s.draw.font_file.trim().is_empty() {
        if let Ok(f) = FontHandle::load(Path::new(s.draw.font_file.trim())) {
            return Some(f);
        }
    }
    // fontconfig resolve a família para um arquivo (fc-match vem com o fontconfig).
    let fam = s.draw.font_family.trim();
    if !fam.is_empty() {
        if let Ok(out) = std::process::Command::new("fc-match")
            .args(["-f", "%{file}", fam])
            .output()
        {
            if let Ok(p) = String::from_utf8(out.stdout) {
                if let Ok(f) = FontHandle::load(Path::new(p.trim())) {
                    return Some(f);
                }
            }
        }
    }
    rustzoom_render::text::default_system_font()
}

pub fn local_now() -> LocalDateTime {
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let t: libc::time_t = unsafe { libc::time(std::ptr::null_mut()) };
    // SAFETY: ponteiros válidos para variáveis locais; localtime_r é reentrante.
    let ok = !unsafe { libc::localtime_r(&t, &mut tm) }.is_null();
    if !ok {
        return LocalDateTime {
            year: 1970,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
        };
    }
    LocalDateTime {
        year: (tm.tm_year + 1900) as u16,
        month: (tm.tm_mon + 1) as u8,
        day: tm.tm_mday as u8,
        hour: tm.tm_hour as u8,
        minute: tm.tm_min as u8,
        second: tm.tm_sec as u8,
    }
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

/// Pasta de usuário do XDG (`xdg-user-dir PICTURES`), com recuo para `~/<padrão>`.
fn xdg_user_dir(kind: &str, fallback: &str) -> PathBuf {
    std::process::Command::new("xdg-user-dir")
        .arg(kind)
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| PathBuf::from(s.trim()))
        .filter(|p| p.is_absolute() && *p != home())
        .unwrap_or_else(|| home().join(fallback))
}

fn capture_dir(s: &Settings) -> PathBuf {
    if s.capture.directory.trim().is_empty() {
        xdg_user_dir("PICTURES", "Pictures").join("RustZoom")
    } else {
        PathBuf::from(s.capture.directory.trim())
    }
}

fn recording_dir(s: &Settings) -> PathBuf {
    if s.recording.directory.trim().is_empty() {
        xdg_user_dir("VIDEOS", "Videos").join("RustZoom")
    } else {
        PathBuf::from(s.recording.directory.trim())
    }
}

pub fn save_png(dir: &Path, img: &Image) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = unique_path(dir, &timestamped_name("RustZoom", local_now(), "png"));
    let data = rustzoom_render::encode_png(img).map_err(|e| e.to_string())?;
    std::fs::write(&path, data).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

fn open_path(p: &Path) {
    if let Err(e) = std::process::Command::new("xdg-open").arg(p).spawn() {
        notify("Não foi possível abrir", &format!("{}: {e}", p.display()));
    }
}

/// Aviso ao usuário (notificação de área de trabalho + log).
pub fn notify(title: &str, text: &str) {
    log::warn(format!("{title}: {text}"));
    portal::notify(title, text);
}

// ------------------------------------------------------------ início com a sessão

fn autostart_file() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".config"))
        .join("autostart")
        .join("rustzoom.desktop")
}

fn autostart_enabled() -> bool {
    std::fs::read_to_string(autostart_file())
        .map(|s| !s.lines().any(|l| l.trim() == "Hidden=true"))
        .unwrap_or(false)
}

fn set_autostart(enable: bool) -> Result<(), String> {
    let f = autostart_file();
    if !enable {
        return match std::fs::remove_file(&f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("{}: {e}", f.display()))
            }
            _ => Ok(()),
        };
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let body = format!(
        "[Desktop Entry]\nType=Application\nName=RustZoom\n\
         Comment=Zoom, anotação e captura para apresentações\n\
         Exec=\"{}\"\nIcon=rustzoom\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
        exe.display()
    );
    std::fs::write(&f, body).map_err(|e| format!("{}: {e}", f.display()))
}

// ------------------------------------------------------------ verificação de pixels

/// Verificação empírica do layout de pixels: desenha um quadro com pixels
/// vermelho, verde e azul numa janela via `PutImage`, lê de volta com
/// `GetImage` e confere os canais. Útil para provar que a tela não ficará
/// "azulada" (o bug de ARGB × BGRA que ocorreu no macOS).
fn pixel_selftest() -> Result<String, String> {
    use x11rb::protocol::xproto::{
        ConnectionExt as _, CreateGCAux, CreateWindowAux, EventMask, ImageFormat, WindowClass,
    };
    use x11rb::wrapper::ConnectionExt as _;
    let x = X::connect()?;
    let c = &x.conn;
    let (w, h) = (64u32, 64u32);
    let win = c.generate_id().map_err(x11::err)?;
    c.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        win,
        x.root,
        0,
        0,
        w as u16,
        h as u16,
        0,
        WindowClass::INPUT_OUTPUT,
        x11rb::COPY_FROM_PARENT,
        &CreateWindowAux::new()
            .override_redirect(1)
            .event_mask(EventMask::EXPOSURE),
    )
    .map_err(x11::err)?;
    let gc = c.generate_id().map_err(x11::err)?;
    c.create_gc(gc, win, &CreateGCAux::new())
        .map_err(x11::err)?;
    c.map_window(win).map_err(x11::err)?;
    c.sync().map_err(x11::err)?;
    std::thread::sleep(Duration::from_millis(200));
    // Faixas horizontais: vermelho, verde, azul, branco (BGRA).
    let colors: [[u8; 4]; 4] = [
        [0, 0, 255, 255],
        [0, 255, 0, 255],
        [255, 0, 0, 255],
        [255, 255, 255, 255],
    ];
    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let col = colors[(y / 16) as usize];
        for _ in 0..w {
            bgra.extend_from_slice(&col);
        }
    }
    x.put_bgra(win, gc, w, h, &bgra)?;
    c.sync().map_err(x11::err)?;
    let reply = c
        .get_image(ImageFormat::Z_PIXMAP, win, 0, 0, w as u16, h as u16, !0)
        .map_err(x11::err)?
        .reply()
        .map_err(x11::err)?;
    let back = x.layout.server_to_bgra(&reply.data, w, h)?;
    let _ = c.destroy_window(win);
    let _ = c.flush();
    let names = ["vermelho", "verde", "azul", "branco"];
    let mut report = format!("layout: {}\n", x.layout.describe());
    let mut ok = true;
    for (i, col) in colors.iter().enumerate() {
        let off = ((i as u32 * 16 + 8) * w * 4 + 32 * 4) as usize;
        let got = &back[off..off + 3];
        let pass = got == &col[..3];
        ok &= pass;
        report.push_str(&format!(
            "  {:<9} esperado BGR {:?} lido {:?} {}\n",
            names[i],
            &col[..3],
            got,
            if pass { "OK" } else { "FALHOU" }
        ));
    }
    let raw = &reply.data[(8 * w * 4 + 32 * 4) as usize..][..4];
    report.push_str(&format!(
        "  bytes crus do servidor (vermelho): {raw:02x?}\n"
    ));
    if ok {
        Ok(report + "resultado: OK")
    } else {
        Err(report + "resultado: FALHOU")
    }
}

// ------------------------------------------------------------ aplicativo

impl App {
    fn event_loop(&mut self, rx: &Receiver<Msg>, wake: &UnixStream) -> Result<(), String> {
        let xfd = self.x.fd();
        let wfd = wake.as_raw_fd();
        loop {
            // 1. Eventos X11 pendentes (os de movimento são aglutinados: o
            //    quadro só é apresentado depois de esvaziar a fila).
            while let Some(ev) = self.x.conn.poll_for_event().map_err(x11::err)? {
                self.on_x_event(ev);
            }
            // 2. Mensagens de outros threads.
            let mut buf = [0u8; 64];
            while (&*wake).read(&mut buf).is_ok_and(|n| n > 0) {}
            while let Ok(m) = rx.try_recv() {
                self.on_msg(m);
            }
            // 3. Relógios (animação, temporizador, gravação).
            self.on_time(Instant::now());
            if self.quit {
                return Ok(());
            }
            self.present();
            self.x.conn.flush().map_err(x11::err)?;
            // Um evento pode ter chegado enquanto processávamos.
            if let Some(ev) = self.x.conn.poll_for_event().map_err(x11::err)? {
                self.on_x_event(ev);
                continue;
            }
            let timeout = self
                .next_deadline()
                .map(|d| {
                    d.saturating_duration_since(Instant::now())
                        .as_millis()
                        .min(60_000) as i32
                })
                .unwrap_or(-1);
            let mut fds = [
                libc::pollfd {
                    fd: xfd,
                    events: libc::POLLIN,
                    revents: 0,
                },
                libc::pollfd {
                    fd: wfd,
                    events: libc::POLLIN,
                    revents: 0,
                },
            ];
            // SAFETY: `fds` é um array válido de 2 pollfd durante a chamada.
            let r = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, timeout) };
            if r < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                return Err(format!("poll: {}", std::io::Error::last_os_error()));
            }
            if fds[0].revents & (libc::POLLHUP | libc::POLLERR) != 0 {
                return Err("a conexão com o servidor X foi encerrada".into());
            }
        }
    }

    fn next_deadline(&self) -> Option<Instant> {
        let mut d = self.overlay.as_ref().and_then(|o| o.next_deadline());
        if self.timer_hidden {
            if let Some(t) = self.timer.as_ref().and_then(|t| t.deadline()) {
                d = Some(d.map_or(t, |x| x.min(t)));
            }
        }
        if self.recorder.is_some() {
            // Verifica a cada 2 s se o ffmpeg morreu.
            let t = Instant::now() + Duration::from_secs(2);
            d = Some(d.map_or(t, |x| x.min(t)));
        }
        d
    }

    fn on_time(&mut self, now: Instant) {
        if let Some(ov) = self.overlay.as_mut() {
            let after = ov.on_time(now, &mut self.timer);
            self.run_after(after);
        }
        if self.timer_hidden && self.timer.as_ref().is_some_and(|t| t.is_expired(now)) {
            self.timer_hidden = false;
            if self.settings.timer.play_sound {
                self.play_alert();
            }
            notify("Temporizador", "Tempo esgotado!");
        }
        if let Some(r) = self.recorder.as_mut() {
            if let Some(e) = r.failed() {
                self.recorder = None;
                self.set_tray_recording(false);
                notify("Gravação interrompida", &e);
            }
        }
    }

    fn present(&mut self) {
        if let Some(ov) = self.overlay.as_mut() {
            let after = ov.present(&mut self.x, &self.timer);
            self.run_after(after);
        }
    }

    fn on_x_event(&mut self, ev: Event) {
        match &ev {
            Event::MappingNotify(_) => {
                if let Err(e) = self.x.refresh_keymap() {
                    log::warn(e);
                }
                self.apply_hotkeys();
                return;
            }
            Event::KeyPress(k) => {
                if let Some(a) = self
                    .hotkeys
                    .match_key(&self.x, k.detail, u16::from(k.state))
                {
                    self.on_action(a);
                    return;
                }
            }
            Event::Error(e) => {
                log::warn(format!("X11: erro assíncrono {e:?}"));
                return;
            }
            _ => {}
        }
        if let Some(ov) = self.overlay.as_mut() {
            let after = ov.handle_event(&self.x, &ev, &mut self.timer);
            self.run_after(after);
        }
    }

    fn run_after(&mut self, list: Vec<After>) {
        for a in list {
            match a {
                After::Close => {
                    self.close_overlay();
                    return;
                }
                After::Copy(img) => {
                    if let Err(e) = self.clip.copy_png(&img) {
                        notify("Falha ao copiar", &e);
                    }
                }
                After::Save(img) => {
                    let dir = self
                        .overlay
                        .as_ref()
                        .map(|o| o.capture_dir.clone())
                        .unwrap_or_else(|| capture_dir(&self.settings));
                    match save_png(&dir, &img) {
                        Ok(p) => log::info(format!("captura salva: {}", p.display())),
                        Err(e) => notify("Falha ao salvar", &e),
                    }
                }
                After::Record(rect) => {
                    self.close_overlay();
                    self.start_recording(rect);
                    return;
                }
                After::TimerHidden => self.timer_hidden = true,
                After::TimerCancelled => {
                    self.timer = None;
                    self.timer_hidden = false;
                }
                After::Sound => self.play_alert(),
            }
        }
    }

    fn close_overlay(&mut self) {
        if let Some(ov) = self.overlay.take() {
            ov.close(&self.x);
        }
    }

    fn on_msg(&mut self, m: Msg) {
        match m {
            Msg::Action(a) => self.on_action(a),
            Msg::Cmd(c) => self.on_cmd(c),
            Msg::RecordingFinished(r) => match r {
                Ok(p) => {
                    log::info(format!("gravação salva: {p}"));
                    notify("Gravação salva", &p);
                }
                Err(e) => notify("Falha na gravação", &e),
            },
        }
    }

    // ---------------------------------------------------------------- atalhos

    fn apply_hotkeys(&mut self) {
        self.hotkeys.unregister_all(&self.x);
        let (ok, mut problems) = self.settings.hotkeys.resolve();
        let (hk, p) = hotkeys::Hotkeys::register_all(&self.x, &ok);
        self.hotkeys = hk;
        problems.extend(p);
        log::info(format!(
            "{} atalhos globais registrados",
            self.hotkeys.count()
        ));
        for p in &problems {
            log::warn(format!("atalho: {p}"));
        }
        if !problems.is_empty() {
            notify("Conflito de atalhos", &problems.join("\n"));
        }
        self.refresh_tray();
    }

    // ---------------------------------------------------------------- bandeja

    fn tray_actions(&self) -> Vec<(Action, String)> {
        Action::ALL
            .iter()
            .map(|a| (*a, self.settings.hotkeys.get(*a).unwrap_or("").to_string()))
            .collect()
    }

    fn start_tray(&mut self) {
        use ksni::blocking::TrayMethods;
        let t = tray::RzTray {
            waker: self.waker.clone(),
            actions: self.tray_actions(),
            recording: false,
            autostart: self.settings.general.start_with_os,
        };
        // Sandbox (Flatpak) não pode registrar nome próprio no D-Bus.
        let sandboxed = Path::new("/.flatpak-info").exists();
        match t.disable_dbus_name(sandboxed).spawn() {
            Ok(h) => self.tray = Some(h),
            Err(e) => {
                log::warn(format!("bandeja indisponível: {e}"));
                notify(
                    "Bandeja indisponível",
                    "Nenhum host StatusNotifierItem encontrado (no GNOME, instale a extensão \
                     AppIndicator). O RustZoom continua ativo pelos atalhos e por \
                     `rustzoom --action`.",
                );
            }
        }
    }

    fn refresh_tray(&self) {
        if let Some(h) = &self.tray {
            let actions = self.tray_actions();
            let autostart = self.settings.general.start_with_os;
            h.update(move |t| {
                t.actions = actions;
                t.autostart = autostart;
            });
        }
    }

    fn set_tray_recording(&self, on: bool) {
        if let Some(h) = &self.tray {
            h.update(move |t| t.recording = on);
        }
    }

    // ---------------------------------------------------------------- captura

    /// Captura o monitor sob o ponteiro: `GetImage` no X11; portal no Wayland.
    fn capture_monitor(&self) -> Result<(MonRect, (i32, i32), Image), String> {
        let (rect, ptr) = self.x.monitor_under_pointer();
        let img = if self.x.wayland {
            let full = portal::screenshot()?;
            crop_scaled(&full, self.x.screen_size(), rect)?
        } else {
            self.x.capture_root(rect)?
        };
        Ok((rect, ptr, img))
    }

    fn open_overlay(&mut self, rect: MonRect, content: Content) {
        self.close_overlay();
        let dir = capture_dir(&self.settings);
        let play = self.settings.timer.play_sound;
        match Overlay::open(&mut self.x, rect, content, dir, play) {
            Ok(o) => self.overlay = Some(o),
            Err(e) => notify("Falha ao abrir o overlay", &e),
        }
    }

    fn session_overlay(&mut self, kind: SessionKind) {
        self.close_overlay();
        let (rect, ptr, img) = match self.capture_monitor() {
            Ok(v) => v,
            Err(e) => {
                notify("Captura indisponível", &e);
                return;
            }
        };
        let session = Session::new(
            kind,
            rect.w as f32,
            rect.h as f32,
            Point::new((ptr.0 - rect.x) as f32, (ptr.1 - rect.y) as f32),
            self.settings.session_config(),
        );
        let comp = rustzoom_render::Compositor::new(img, self.font.clone());
        self.open_overlay(rect, Content::Session { session, comp });
    }

    fn show_timer(&mut self, start_if_none: bool) {
        if self.timer.is_none() && start_if_none {
            self.timer = Some(BreakTimer::start(
                self.settings.timer_duration(),
                Instant::now(),
            ));
        }
        if self.timer.is_none() {
            return;
        }
        self.timer_hidden = false;
        self.close_overlay();
        // Fundo: a captura do monitor; se falhar, fundo liso.
        let (rect, bg) = match self.capture_monitor() {
            Ok((r, _, img)) => (r, rustzoom_render::pixmap_from_image(img)),
            Err(e) => {
                log::warn(format!("temporizador sem fundo capturado: {e}"));
                let (r, _) = self.x.monitor_under_pointer();
                (r, rustzoom_render::new_pixmap(r.w, r.h))
            }
        };
        let target = rustzoom_render::new_pixmap(rect.w, rect.h);
        let font = self.font.clone();
        self.open_overlay(
            rect,
            Content::Timer {
                background: bg,
                target,
                font,
                alerted: false,
            },
        );
    }

    // ---------------------------------------------------------------- gravação

    fn start_recording(&mut self, rect: MonRect) {
        if self.x.wayland {
            notify(
                "Gravação indisponível no Wayland",
                "A gravação usa ffmpeg x11grab e exige uma sessão X11. \
                 A gravação pelo portal ScreenCast (PipeWire) está planejada.",
            );
            return;
        }
        let path = unique_path(
            &recording_dir(&self.settings),
            &timestamped_name("RustZoom_Rec", local_now(), "mp4"),
        );
        let p = recorder::RecordingParams {
            display: self.x.display_name.clone(),
            rect,
            fps: self.settings.recording.fps,
            bitrate_kbps: self.settings.recording.bitrate_kbps,
            cursor: self.settings.recording.capture_cursor,
            path,
        };
        match recorder::Recorder::start(p) {
            Ok(r) => {
                log::info(format!(
                    "gravação iniciada: {} ({}x{} em {},{})",
                    r.path.display(),
                    rect.w,
                    rect.h,
                    rect.x,
                    rect.y
                ));
                self.recorder = Some(r);
                self.set_tray_recording(true);
            }
            Err(e) => notify("Não foi possível gravar", &e),
        }
    }

    fn stop_recording(&mut self) {
        if let Some(r) = self.recorder.take() {
            let w = self.waker.clone();
            r.stop(move |res| w.send(Msg::RecordingFinished(res)));
            self.set_tray_recording(false);
        }
    }

    // ---------------------------------------------------------------- ações

    fn on_action(&mut self, a: Action) {
        if !a.is_available() {
            return;
        }
        let active = self.overlay.as_ref().map(|o| o.kind());
        match a {
            Action::Zoom => {
                if active == Some(ActiveKind::Zoom) {
                    self.close_overlay();
                } else {
                    self.session_overlay(SessionKind::Zoom);
                }
            }
            Action::Draw => {
                if active == Some(ActiveKind::Draw) {
                    self.close_overlay();
                } else if !self
                    .overlay
                    .as_mut()
                    .is_some_and(|o| o.enter_drawing_if_zoom())
                {
                    self.session_overlay(SessionKind::Draw);
                }
            }
            Action::Snip | Action::SnipSave => {
                if active == Some(ActiveKind::Snip) {
                    self.close_overlay();
                } else {
                    self.session_overlay(SessionKind::Snip(if a == Action::Snip {
                        SnipPurpose::Copy
                    } else {
                        SnipPurpose::Save
                    }));
                }
            }
            Action::Timer => {
                if active == Some(ActiveKind::Timer) {
                    self.close_overlay();
                    self.timer = None;
                    self.timer_hidden = false;
                } else {
                    self.show_timer(true);
                }
            }
            Action::Record => {
                if self.recorder.is_some() {
                    self.stop_recording();
                } else {
                    self.close_overlay();
                    let (rect, _) = self.x.monitor_under_pointer();
                    self.start_recording(rect);
                }
            }
            Action::RecordRegion => {
                if self.recorder.is_some() {
                    self.stop_recording();
                } else {
                    self.session_overlay(SessionKind::Snip(SnipPurpose::Record));
                }
            }
            // Planejados no Linux (ver matriz de funcionalidades).
            Action::LiveZoom | Action::DemoType | Action::Panorama => {}
        }
    }

    fn on_cmd(&mut self, c: Cmd) {
        match c {
            Cmd::Quit => self.quit = true,
            Cmd::ShowTimer => self.show_timer(false),
            Cmd::OpenCaptures => {
                let dir = capture_dir(&self.settings);
                let _ = std::fs::create_dir_all(&dir);
                open_path(&dir);
            }
            Cmd::Prefs => open_path(&settings_path()),
            Cmd::Reload => match Settings::load(&settings_path()) {
                Ok(mut s) => {
                    s.general.start_with_os = autostart_enabled();
                    self.font = load_font(&s);
                    self.settings = s;
                    self.apply_hotkeys();
                    log::info("preferências recarregadas");
                }
                Err(e) => notify("settings.toml inválido", &e.to_string()),
            },
            Cmd::ToggleAutostart => {
                let enable = !autostart_enabled();
                if let Err(e) = set_autostart(enable) {
                    notify("Iniciar com a sessão", &e);
                }
                self.settings.general.start_with_os = autostart_enabled();
                let _ = self.settings.save(&settings_path());
                self.refresh_tray();
            }
            Cmd::About => notify(
                &format!("RustZoom {}", rustzoom_core::VERSION),
                "Ferramenta pessoal de zoom, anotação, captura e temporizador para apresentações. \
                 Implementação independente em Rust, inspirada nas funcionalidades documentadas do \
                 Sysinternals ZoomIt; não é um produto Microsoft. Sem telemetria.",
            ),
            Cmd::Diagnostics => {
                let (w, h) = self.x.screen_size();
                let ffmpeg = std::process::Command::new("ffmpeg")
                    .arg("-version")
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success());
                let text = format!(
                    "Sessão: {}\nDisplay: {} ({w}x{h}, {} monitor(es))\nPixels: {}\n\
                     Atalhos registrados: {}\nBandeja: {}\nffmpeg (gravação): {}\n\
                     Configuração: {}\nControle: {}",
                    if self.x.wayland {
                        "Wayland (XWayland)"
                    } else {
                        "X11"
                    },
                    self.x.display_name,
                    self.x.monitors().len(),
                    self.x.layout.describe(),
                    self.hotkeys.count(),
                    if self.tray.is_some() {
                        "ativa"
                    } else {
                        "indisponível"
                    },
                    if ffmpeg {
                        "encontrado"
                    } else {
                        "não encontrado"
                    },
                    settings_path().display(),
                    ipc::socket_path().display(),
                );
                log::info(format!("diagnóstico:\n{text}"));
                notify("Diagnóstico do RustZoom", &text);
            }
        }
    }

    fn play_alert(&self) {
        // Som do tema freedesktop; sem libcanberra, o sino do X11.
        let ok = std::process::Command::new("canberra-gtk-play")
            .args(["-i", "complete", "-d", "RustZoom"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .is_ok();
        if !ok {
            self.x.bell();
        }
    }

    fn shutdown(&mut self) {
        self.close_overlay();
        self.stop_recording();
        self.hotkeys.unregister_all(&self.x);
        if let Some(t) = self.tray.take() {
            t.shutdown().wait();
        }
        ipc::cleanup();
        log::info("encerrado");
        // Dá tempo ao ffmpeg de finalizar o MP4 (o thread de parada segue rodando).
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Recorta o monitor `rect` (coordenadas do XWayland) de uma captura do
/// portal que cobre toda a área de trabalho, compensando escalas diferentes
/// (ex.: monitor HiDPI com escala 2: portal em pixels físicos, XWayland em
/// pixels lógicos).
fn crop_scaled(full: &Image, screen: (u32, u32), rect: MonRect) -> Result<Image, String> {
    let sx = full.width as f64 / screen.0.max(1) as f64;
    let sy = full.height as f64 / screen.1.max(1) as f64;
    let px = rustzoom_core::geometry::PixelRect {
        x: (rect.x.max(0) as f64 * sx).round() as u32,
        y: (rect.y.max(0) as f64 * sy).round() as u32,
        w: (rect.w as f64 * sx).round() as u32,
        h: (rect.h as f64 * sy).round() as u32,
    };
    let cropped = full.crop(px);
    if cropped.width == 0 || cropped.height == 0 {
        return Err("captura do portal não cobre o monitor".into());
    }
    if cropped.width == rect.w && cropped.height == rect.h {
        return Ok(cropped);
    }
    Ok(Image {
        width: rect.w,
        height: rect.h,
        bgra: pixels::resize_bgra(&cropped.bgra, cropped.width, cropped.height, rect.w, rect.h),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portal_capture_is_cropped_and_scaled_to_the_monitor() {
        // Área de trabalho 2 monitores 100x50 lado a lado, portal em escala 2.
        let mut bgra = Vec::new();
        for _y in 0..100 {
            for x in 0..400 {
                bgra.extend_from_slice(if x < 200 {
                    &[255, 0, 0, 255]
                } else {
                    &[0, 0, 255, 255]
                });
            }
        }
        let full = Image {
            width: 400,
            height: 100,
            bgra,
        };
        let right = MonRect {
            x: 100,
            y: 0,
            w: 100,
            h: 50,
        };
        let img = crop_scaled(&full, (200, 50), right).unwrap();
        assert_eq!((img.width, img.height), (100, 50));
        assert!(img.bgra.chunks_exact(4).all(|p| p == [0, 0, 255, 255]));
    }

    #[test]
    fn local_time_is_plausible() {
        let t = local_now();
        assert!(t.year >= 2024 && (1..=12).contains(&t.month));
    }
}
