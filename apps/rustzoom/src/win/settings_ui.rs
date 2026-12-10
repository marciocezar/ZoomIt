//! Janela de configurações nativa (Win32 puro, sem WebView).
//!
//! Os controles são criados em código (`CreateWindowExW`) — não há arquivo
//! .rc de diálogo. Para os atalhos usamos o controle nativo
//! `msctls_hotkey32` (Common Controls), que captura a combinação digitada.
//! A navegação por Tab/Enter/Esc funciona porque o laço de mensagens chama
//! `IsDialogMessageW` para esta janela.

use super::hotkeys::{key_of_vk, vk_of};
use super::util::{message_box, wide};
use rustzoom_core::actions::Action;
use rustzoom_core::color::PALETTE;
use rustzoom_core::hotkey::Hotkey;
use rustzoom_core::settings::{Settings, settings_path};
use std::cell::RefCell;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::LOGFONTW;
use windows::Win32::Graphics::Gdi::{CreateFontIndirectW, DeleteObject, HFONT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::Dialogs::{
    CF_INITTOLOGFONTSTRUCT, CF_NOVERTFONTS, CF_SCREENFONTS, CHOOSEFONTW, ChooseFontW,
};
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED};
use windows::Win32::UI::HiDpi::{GetDpiForSystem, SystemParametersInfoForDpi};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const CLASS: PCWSTR = w!("RustZoomSettings");
const ID_OK: i32 = 1;
const ID_CANCEL: i32 = 2;
const ID_FONT: i32 = 200;
const ID_OPEN_FILE: i32 = 201;

const HKM_SETHOTKEY: u32 = WM_USER + 1;
const HKM_GETHOTKEY: u32 = WM_USER + 2;
const HKM_SETRULES: u32 = WM_USER + 3;
const HOTKEYF_SHIFT: u32 = 0x01;
const HOTKEYF_CONTROL: u32 = 0x02;
const HOTKEYF_ALT: u32 = 0x04;
const HOTKEYF_EXT: u32 = 0x08;
const HKCOMB_NONE: usize = 0x01;
const HKCOMB_S: usize = 0x02;

struct Controls {
    hotkeys: Vec<(Action, HWND, usize, String)>, // (ação, controle, valor inicial, texto original)
    zoom_level: HWND,
    zoom_step: HWND,
    animate: HWND,
    live_level: HWND,
    color: HWND,
    width: HWND,
    font_label: HWND,
    font_size: HWND,
    timer_min: HWND,
    timer_sec: HWND,
    sound: HWND,
    cap_dir: HWND,
    rec_dir: HWND,
    fps: HWND,
    cursor: HWND,
    autostart: HWND,
}

struct SettingsWindow {
    hwnd: HWND,
    settings: Settings,
    c: Controls,
    font: HFONT,
    font_family: String,
}

thread_local! {
    static WINDOW: RefCell<Option<SettingsWindow>> = const { RefCell::new(None) };
}

pub fn register_class() {
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
            lpszClassName: CLASS,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH(
                (windows::Win32::Graphics::Gdi::COLOR_BTNFACE.0 + 1) as usize as *mut _,
            ),
            hIcon: super::tray::make_hicon(32, rustzoom_render::icon::IconVariant::Normal)
                .unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassExW(&wc);
    }
}

pub fn is_dialog_message(msg: &MSG) -> bool {
    let h = WINDOW.with(|w| w.try_borrow().ok().and_then(|w| w.as_ref().map(|s| s.hwnd)));
    match h {
        Some(h) => unsafe { IsDialogMessageW(h, msg).as_bool() },
        None => false,
    }
}

struct Builder {
    parent: HWND,
    scale: f32,
    font: HFONT,
}

impl Builder {
    fn s(&self, v: i32) -> i32 {
        (v as f32 * self.scale).round() as i32
    }
    #[allow(clippy::too_many_arguments)] // espelha os parâmetros de CreateWindowExW
    fn ctl(
        &self,
        class: PCWSTR,
        text: &str,
        style: WINDOW_STYLE,
        ex: WINDOW_EX_STYLE,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        id: i32,
    ) -> HWND {
        let t = wide(text);
        unsafe {
            let hwnd = CreateWindowExW(
                ex,
                class,
                PCWSTR(t.as_ptr()),
                WS_CHILD | WS_VISIBLE | style,
                self.s(x),
                self.s(y),
                self.s(w),
                self.s(h),
                Some(self.parent),
                Some(HMENU(id as isize as *mut _)),
                Some(GetModuleHandleW(None).unwrap_or_default().into()),
                None,
            )
            .unwrap_or_default();
            SendMessageW(
                hwnd,
                WM_SETFONT,
                Some(WPARAM(self.font.0 as usize)),
                Some(LPARAM(1)),
            );
            hwnd
        }
    }
    fn label(&self, text: &str, x: i32, y: i32, w: i32) -> HWND {
        self.ctl(
            w!("STATIC"),
            text,
            WINDOW_STYLE(0),
            WINDOW_EX_STYLE(0),
            x,
            y + 3,
            w,
            20,
            -1,
        )
    }
    fn header(&self, text: &str, x: i32, y: i32) -> HWND {
        self.ctl(
            w!("STATIC"),
            text,
            WINDOW_STYLE(0),
            WINDOW_EX_STYLE(0),
            x,
            y,
            330,
            20,
            -1,
        )
    }
    fn edit(&self, text: &str, x: i32, y: i32, w: i32) -> HWND {
        self.ctl(
            w!("EDIT"),
            text,
            WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            WS_EX_CLIENTEDGE,
            x,
            y,
            w,
            23,
            -1,
        )
    }
    fn check(&self, text: &str, checked: bool, x: i32, y: i32, w: i32) -> HWND {
        let h = self.ctl(
            w!("BUTTON"),
            text,
            WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            WINDOW_EX_STYLE(0),
            x,
            y,
            w,
            22,
            -1,
        );
        unsafe {
            SendMessageW(
                h,
                BM_SETCHECK,
                Some(WPARAM(if checked {
                    BST_CHECKED.0
                } else {
                    BST_UNCHECKED.0
                } as usize)),
                None,
            );
        }
        h
    }
    fn button(&self, text: &str, x: i32, y: i32, w: i32, id: i32, default: bool) -> HWND {
        let style = if default {
            BS_DEFPUSHBUTTON
        } else {
            BS_PUSHBUTTON
        };
        self.ctl(
            w!("BUTTON"),
            text,
            WS_TABSTOP | WINDOW_STYLE(style as u32),
            WINDOW_EX_STYLE(0),
            x,
            y,
            w,
            28,
            id,
        )
    }
}

fn hotkey_value(text: &str) -> usize {
    match Hotkey::parse(text) {
        Ok(h) if !h.meta => {
            let mut f = 0;
            if h.shift {
                f |= HOTKEYF_SHIFT;
            }
            if h.ctrl {
                f |= HOTKEYF_CONTROL;
            }
            if h.alt {
                f |= HOTKEYF_ALT;
            }
            if matches!(
                h.key,
                rustzoom_core::hotkey::HotkeyKey::Up
                    | rustzoom_core::hotkey::HotkeyKey::Down
                    | rustzoom_core::hotkey::HotkeyKey::Left
                    | rustzoom_core::hotkey::HotkeyKey::Right
            ) {
                f |= HOTKEYF_EXT;
            }
            ((f << 8) | vk_of(h.key)) as usize
        }
        _ => 0,
    }
}

fn hotkey_text(value: usize) -> Result<String, String> {
    let vk = (value & 0xFF) as u32;
    let f = ((value >> 8) & 0xFF) as u32;
    if vk == 0 {
        return Ok(String::new());
    }
    let key = key_of_vk(vk).ok_or_else(|| format!("tecla 0x{vk:02X} não suportada"))?;
    let h = Hotkey {
        ctrl: f & HOTKEYF_CONTROL != 0,
        shift: f & HOTKEYF_SHIFT != 0,
        alt: f & HOTKEYF_ALT != 0,
        meta: false,
        key,
    };
    Ok(h.display(false))
}

fn get_text(h: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(h);
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(h, &mut buf);
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

fn checked(h: HWND) -> bool {
    unsafe { SendMessageW(h, BM_GETCHECK, None, None).0 as u32 == BST_CHECKED.0 }
}

fn ui_font(dpi: u32) -> HFONT {
    unsafe {
        let mut ncm = NONCLIENTMETRICSW {
            cbSize: std::mem::size_of::<NONCLIENTMETRICSW>() as u32,
            ..Default::default()
        };
        let _ = SystemParametersInfoForDpi(
            SPI_GETNONCLIENTMETRICS.0,
            ncm.cbSize,
            Some(&mut ncm as *mut _ as *mut _),
            0,
            dpi,
        );
        CreateFontIndirectW(&ncm.lfMessageFont)
    }
}

/// Abre (ou traz para frente) a janela de configurações.
pub fn open(settings: Settings) {
    if let Some(h) = WINDOW.with(|w| w.borrow().as_ref().map(|s| s.hwnd)) {
        unsafe {
            let _ = ShowWindow(h, SW_RESTORE);
            let _ = SetForegroundWindow(h);
        }
        return;
    }
    unsafe {
        let dpi = GetDpiForSystem();
        let scale = dpi as f32 / 96.0;
        let (cw, ch) = ((760.0 * scale) as i32, (560.0 * scale) as i32);
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: cw,
            bottom: ch,
        };
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let _ = AdjustWindowRectEx(&mut rc, style, false, WINDOW_EX_STYLE(0));
        let title = wide(&format!(
            "RustZoom {} — Configurações",
            rustzoom_core::VERSION
        ));
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_CONTROLPARENT,
            CLASS,
            PCWSTR(title.as_ptr()),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            rc.right - rc.left,
            rc.bottom - rc.top,
            None,
            None,
            Some(GetModuleHandleW(None).unwrap_or_default().into()),
            None,
        ) else {
            return;
        };
        let font = ui_font(dpi);
        let b = Builder {
            parent: hwnd,
            scale,
            font,
        };
        let s = &settings;

        // ---- Coluna esquerda: atalhos e zoom
        let (lx, cx, cw1) = (16, 190, 170);
        let mut y = 12;
        b.header("Atalhos globais", lx, y);
        y += 26;
        let mut hk = Vec::new();
        for a in Action::ALL {
            let Some(text) = s.hotkeys.get(a) else {
                continue;
            };
            b.label(a.label_pt(), lx, y, 170);
            let h = b.ctl(
                w!("msctls_hotkey32"),
                "",
                WS_TABSTOP,
                WS_EX_CLIENTEDGE,
                cx,
                y,
                cw1,
                23,
                1000 + a.id() as i32,
            );
            SendMessageW(
                h,
                HKM_SETRULES,
                Some(WPARAM(HKCOMB_NONE | HKCOMB_S)),
                Some(LPARAM(HOTKEYF_CONTROL as isize)),
            );
            let v = hotkey_value(text);
            SendMessageW(h, HKM_SETHOTKEY, Some(WPARAM(v)), None);
            hk.push((a, h, v, text.to_string()));
            y += 28;
        }
        b.label("Backspace limpa (desativa) um atalho.", lx, y, 340);
        y += 30;
        b.header("Zoom", lx, y);
        y += 26;
        b.label("Nível inicial (x)", lx, y, 170);
        let zoom_level = b.edit(&format!("{}", s.zoom.initial_level), cx, y, 70);
        y += 28;
        b.label("Fator por passo da roda", lx, y, 170);
        let zoom_step = b.edit(&format!("{}", s.zoom.step), cx, y, 70);
        y += 28;
        let animate = b.check("Animar o zoom", s.zoom.animate, lx, y, 300);
        y += 26;
        b.label("Live Zoom: nível inicial (x)", lx, y, 170);
        let live_level = b.edit(&format!("{}", s.zoom.live_initial_level), cx, y, 70);

        // ---- Coluna direita: desenho, temporizador, arquivos, geral
        let (rx, rcx) = (390, 560);
        let mut y = 12;
        b.header("Desenho", rx, y);
        y += 26;
        b.label("Cor inicial", rx, y, 160);
        let color = b.ctl(
            w!("COMBOBOX"),
            "",
            WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
            WINDOW_EX_STYLE(0),
            rcx,
            y,
            180,
            300,
            -1,
        );
        let mut sel = 0usize;
        for (i, c) in PALETTE.iter().enumerate() {
            let t = wide(c.label_pt);
            SendMessageW(color, CB_ADDSTRING, None, Some(LPARAM(t.as_ptr() as isize)));
            if c.name.eq_ignore_ascii_case(&s.draw.color) {
                sel = i;
            }
        }
        if s.draw.color.starts_with('#') {
            let t = wide(&format!("Personalizada ({})", s.draw.color));
            SendMessageW(color, CB_ADDSTRING, None, Some(LPARAM(t.as_ptr() as isize)));
            sel = PALETTE.len();
        }
        SendMessageW(color, CB_SETCURSEL, Some(WPARAM(sel)), None);
        y += 28;
        b.label("Espessura (px)", rx, y, 160);
        let width = b.edit(&format!("{}", s.draw.width), rcx, y, 70);
        y += 28;
        b.label("Fonte do texto", rx, y, 160);
        let font_label = b.label(&s.draw.font_family, rcx, y, 110);
        b.button("Escolher...", rcx + 112, y - 2, 70, ID_FONT, false);
        y += 30;
        b.label("Tamanho do texto (px)", rx, y, 160);
        let font_size = b.edit(&format!("{}", s.draw.font_size), rcx, y, 70);
        y += 34;
        b.header("Temporizador", rx, y);
        y += 26;
        b.label("Duração (min : s)", rx, y, 160);
        let timer_min = b.edit(&s.timer.minutes.to_string(), rcx, y, 50);
        let timer_sec = b.edit(&s.timer.seconds.to_string(), rcx + 60, y, 50);
        y += 28;
        let sound = b.check("Tocar som ao terminar", s.timer.play_sound, rx, y, 300);
        y += 32;
        b.header("Capturas e gravações (vazio = padrão)", rx, y);
        y += 26;
        b.label("Pasta das capturas", rx, y, 160);
        let cap_dir = b.edit(&s.capture.directory, rcx, y, 180);
        y += 28;
        b.label("Pasta das gravações", rx, y, 160);
        let rec_dir = b.edit(&s.recording.directory, rcx, y, 180);
        y += 28;
        b.label("Quadros por segundo", rx, y, 160);
        let fps = b.edit(&s.recording.fps.to_string(), rcx, y, 50);
        y += 28;
        let cursor = b.check(
            "Mostrar o cursor no vídeo",
            s.recording.capture_cursor,
            rx,
            y,
            300,
        );
        y += 32;
        b.header("Geral", rx, y);
        y += 26;
        let autostart = b.check("Iniciar com o Windows", s.general.start_with_os, rx, y, 300);
        y += 24;
        b.label(
            "Idioma: Português (Brasil) — único nesta versão",
            rx,
            y,
            360,
        );

        // ---- Botões
        let by = 520;
        b.button("Abrir settings.toml", 16, by, 150, ID_OPEN_FILE, false);
        b.button("OK", 560, by, 90, ID_OK, true);
        b.button("Cancelar", 656, by, 90, ID_CANCEL, false);

        let c = Controls {
            hotkeys: hk,
            zoom_level,
            zoom_step,
            animate,
            live_level,
            color,
            width,
            font_label,
            font_size,
            timer_min,
            timer_sec,
            sound,
            cap_dir,
            rec_dir,
            fps,
            cursor,
            autostart,
        };
        let family = settings.draw.font_family.clone();
        WINDOW.with(|w| {
            *w.borrow_mut() = Some(SettingsWindow {
                hwnd,
                settings,
                c,
                font,
                font_family: family,
            })
        });
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
}

fn parse_f32(h: HWND, name: &str) -> Result<f32, String> {
    get_text(h)
        .trim()
        .replace(',', ".")
        .parse::<f32>()
        .map_err(|_| format!("{name}: número inválido"))
}

fn parse_u32(h: HWND, name: &str) -> Result<u32, String> {
    get_text(h)
        .trim()
        .parse::<u32>()
        .map_err(|_| format!("{name}: número inteiro inválido"))
}

/// Lê os controles e monta as novas preferências.
fn collect(w: &SettingsWindow) -> Result<Settings, String> {
    let mut s = w.settings.clone();
    for (a, h, initial, original) in &w.c.hotkeys {
        let v = unsafe { SendMessageW(*h, HKM_GETHOTKEY, None, None).0 as usize };
        // Mantém o texto original quando o usuário não mexeu (preserva Win+... por exemplo).
        let text = if v == *initial {
            original.clone()
        } else {
            hotkey_text(v).map_err(|e| format!("{}: {e}", a.label_pt()))?
        };
        s.hotkeys.set(*a, text);
    }
    s.zoom.initial_level = parse_f32(w.c.zoom_level, "Nível inicial")?;
    s.zoom.step = parse_f32(w.c.zoom_step, "Fator por passo")?;
    s.zoom.animate = checked(w.c.animate);
    s.zoom.live_initial_level = parse_f32(w.c.live_level, "Live Zoom")?;
    let sel = unsafe { SendMessageW(w.c.color, CB_GETCURSEL, None, None).0 };
    if sel >= 0 && (sel as usize) < PALETTE.len() {
        s.draw.color = PALETTE[sel as usize].name.to_string();
    }
    s.draw.width = parse_f32(w.c.width, "Espessura")?;
    s.draw.font_family = w.font_family.clone();
    s.draw.font_size = parse_f32(w.c.font_size, "Tamanho do texto")?;
    s.timer.minutes = parse_u32(w.c.timer_min, "Minutos")?;
    s.timer.seconds = parse_u32(w.c.timer_sec, "Segundos")?;
    if s.timer.minutes == 0 && s.timer.seconds == 0 {
        return Err("Temporizador: a duração precisa ser maior que zero".into());
    }
    s.timer.play_sound = checked(w.c.sound);
    s.capture.directory = get_text(w.c.cap_dir).trim().to_string();
    s.recording.directory = get_text(w.c.rec_dir).trim().to_string();
    s.recording.fps = parse_u32(w.c.fps, "Quadros por segundo")?;
    s.recording.capture_cursor = checked(w.c.cursor);
    s.general.start_with_os = checked(w.c.autostart);
    s.sanitize();
    let (_, problems) = s.hotkeys.resolve();
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    Ok(s)
}

fn choose_font(hwnd: HWND) {
    let current = WINDOW
        .with(|w| w.borrow().as_ref().map(|s| s.font_family.clone()))
        .unwrap_or_default();
    let mut lf = LOGFONTW::default();
    super::util::copy_wide(&mut lf.lfFaceName, &current);
    let mut cf = CHOOSEFONTW {
        lStructSize: std::mem::size_of::<CHOOSEFONTW>() as u32,
        hwndOwner: hwnd,
        lpLogFont: &mut lf,
        Flags: CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT | CF_NOVERTFONTS,
        ..Default::default()
    };
    if unsafe { ChooseFontW(&mut cf) }.as_bool() {
        let n = lf
            .lfFaceName
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(lf.lfFaceName.len());
        let family = String::from_utf16_lossy(&lf.lfFaceName[..n]);
        if super::fonts::resolve_family(&family).is_none() {
            message_box(
                Some(hwnd),
                &format!(
                    "Não encontrei o arquivo da fonte \"{family}\". Será usada a fonte padrão."
                ),
                false,
            );
        }
        WINDOW.with(|w| {
            if let Some(s) = w.borrow_mut().as_mut() {
                s.font_family = family.clone();
                let t = wide(&family);
                unsafe {
                    let _ = SetWindowTextW(s.c.font_label, PCWSTR(t.as_ptr()));
                }
            }
        });
    }
}

fn close_window() {
    let st = WINDOW.with(|w| w.borrow_mut().take());
    if let Some(s) = st {
        unsafe {
            let _ = DestroyWindow(s.hwnd);
            let _ = DeleteObject(s.font.into());
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_COMMAND => {
                let id = (wparam.0 & 0xFFFF) as i32;
                match id {
                    ID_OK => {
                        let r = WINDOW.with(|w| w.borrow().as_ref().map(collect));
                        match r {
                            Some(Ok(new)) => match super::apply_settings(new) {
                                Ok(()) => {
                                    let problems = super::current_settings_problems();
                                    close_window();
                                    if !problems.is_empty() {
                                        message_box(None, &problems.join("\n"), true);
                                    }
                                }
                                Err(e) => message_box(
                                    Some(hwnd),
                                    &format!("Não foi possível salvar: {e}"),
                                    true,
                                ),
                            },
                            Some(Err(e)) => message_box(Some(hwnd), &e, true),
                            None => {}
                        }
                    }
                    ID_CANCEL => close_window(),
                    ID_FONT => choose_font(hwnd),
                    ID_OPEN_FILE => {
                        let p = wide(&settings_path().display().to_string());
                        windows::Win32::UI::Shell::ShellExecuteW(
                            Some(hwnd),
                            w!("open"),
                            w!("notepad.exe"),
                            PCWSTR(p.as_ptr()),
                            PCWSTR::null(),
                            SW_SHOWNORMAL,
                        );
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                close_window();
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
