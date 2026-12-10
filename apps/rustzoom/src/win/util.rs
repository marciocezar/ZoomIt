//! Utilitários Win32: strings UTF-16, monitores, cursor, pastas conhecidas,
//! data/hora local, inicialização automática e mensagens.

use rustzoom_core::naming::LocalDateTime;
use rustzoom_core::session::Mods;
use std::path::PathBuf;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Pictures, FOLDERID_Videos, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND, MessageBoxW,
};
use windows::core::{PCWSTR, PWSTR};

/// Converte para UTF-16 terminado em zero.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Copia `s` para um buffer UTF-16 de tamanho fixo (truncando).
pub fn copy_wide(dst: &mut [u16], s: &str) {
    let w: Vec<u16> = s.encode_utf16().take(dst.len() - 1).collect();
    dst[..w.len()].copy_from_slice(&w);
    dst[w.len()] = 0;
}

pub fn cursor_pos() -> POINT {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    p
}

/// Retângulo (pixels físicos) do monitor que contém o ponto.
pub fn monitor_rect_at(p: POINT) -> RECT {
    unsafe {
        let mon = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(mon, &mut mi);
        mi.rcMonitor
    }
}

pub fn rect_w(r: &RECT) -> i32 {
    r.right - r.left
}
pub fn rect_h(r: &RECT) -> i32 {
    r.bottom - r.top
}

fn key_down(vk: u16) -> bool {
    unsafe { (GetKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

/// Modificadores pressionados agora.
pub fn current_mods() -> Mods {
    Mods {
        ctrl: key_down(VK_CONTROL.0),
        shift: key_down(VK_SHIFT.0),
        alt: key_down(VK_MENU.0),
        meta: key_down(VK_LWIN.0) || key_down(VK_RWIN.0),
    }
}

pub fn local_now() -> LocalDateTime {
    let t = unsafe { GetLocalTime() };
    LocalDateTime {
        year: t.wYear,
        month: t.wMonth as u8,
        day: t.wDay as u8,
        hour: t.wHour as u8,
        minute: t.wMinute as u8,
        second: t.wSecond as u8,
    }
}

fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let p: PWSTR = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

/// Pasta das capturas: configurada ou `<Imagens>\RustZoom`.
pub fn capture_dir(configured: &str) -> PathBuf {
    if !configured.trim().is_empty() {
        return PathBuf::from(configured.trim());
    }
    known_folder(&FOLDERID_Pictures)
        .unwrap_or_else(std::env::temp_dir)
        .join("RustZoom")
}

/// Pasta das gravações: configurada ou `<Vídeos>\RustZoom`.
pub fn recording_dir(configured: &str) -> PathBuf {
    if !configured.trim().is_empty() {
        return PathBuf::from(configured.trim());
    }
    known_folder(&FOLDERID_Videos)
        .unwrap_or_else(std::env::temp_dir)
        .join("RustZoom")
}

pub fn message_box(hwnd: Option<HWND>, text: &str, error: bool) {
    let t = wide(text);
    let c = wide("RustZoom");
    let icon = if error {
        MB_ICONERROR
    } else {
        MB_ICONINFORMATION
    };
    unsafe {
        MessageBoxW(
            hwnd,
            PCWSTR(t.as_ptr()),
            PCWSTR(c.as_ptr()),
            MB_OK | icon | MB_SETFOREGROUND,
        );
    }
}

/// Abre um arquivo ou pasta com o programa padrão (Explorer, Bloco de Notas...).
pub fn shell_open(path: &std::path::Path) {
    let p = wide(&path.display().to_string());
    let verb = wide("open");
    unsafe {
        windows::Win32::UI::Shell::ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(p.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        );
    }
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "RustZoom";

fn open_run_key(access: windows::Win32::System::Registry::REG_SAM_FLAGS) -> Option<HKEY> {
    let key = wide(RUN_KEY);
    let mut h = HKEY::default();
    let r = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            Some(0),
            access,
            &mut h,
        )
    };
    r.is_ok().then_some(h)
}

/// Liga/desliga a inicialização com o Windows (somente para o usuário atual,
/// chave `HKCU\...\Run` — não requer administrador).
pub fn set_autostart(enable: bool) -> Result<(), String> {
    let h = open_run_key(KEY_SET_VALUE).ok_or("não foi possível abrir a chave Run")?;
    let name = wide(RUN_VALUE);
    let r = unsafe {
        if enable {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let cmd = wide(&format!("\"{}\"", exe.display()));
            let bytes = std::slice::from_raw_parts(cmd.as_ptr() as *const u8, cmd.len() * 2);
            RegSetValueExW(h, PCWSTR(name.as_ptr()), None, REG_SZ, Some(bytes))
        } else {
            let r = RegDeleteValueW(h, PCWSTR(name.as_ptr()));
            if r == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND {
                windows::Win32::Foundation::ERROR_SUCCESS
            } else {
                r
            }
        }
    };
    unsafe {
        let _ = RegCloseKey(h);
    }
    if r.is_ok() {
        Ok(())
    } else {
        Err(format!("erro de registro {}", r.0))
    }
}

/// Estado real da inicialização automática (lido do registro).
pub fn autostart_enabled() -> bool {
    let Some(h) = open_run_key(KEY_READ) else {
        return false;
    };
    let name = wide(RUN_VALUE);
    let r = unsafe { RegQueryValueExW(h, PCWSTR(name.as_ptr()), None, None, None, None) };
    unsafe {
        let _ = RegCloseKey(h);
    }
    r.is_ok()
}
