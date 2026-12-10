//! Ícone na área de notificação (system tray) com `Shell_NotifyIconW`.
//!
//! - Mensagens do ícone chegam à janela oculta como `WM_APP_TRAY`
//!   (protocolo `NOTIFYICON_VERSION_4`: o evento vem em LOWORD(lParam)).
//! - Se o Explorer reiniciar, ele transmite a mensagem registrada
//!   `TaskbarCreated`; nesse caso o ícone é adicionado de novo.
//! - Notificações ("balões") usam `NIF_INFO`.

use super::util::copy_wide;
use rustzoom_render::icon::{IconVariant, icon_bgra_straight};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject, GetDC, ReleaseDC,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_INFO, NIIF_WARNING, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, GetSystemMetrics, HICON, ICONINFO, SM_CXSMICON,
};

pub const WM_APP_TRAY: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 1;
const TRAY_ID: u32 = 1;

/// Cria um HICON a partir do desenho vetorial do ícone.
pub fn make_hicon(size: i32, variant: IconVariant) -> Option<HICON> {
    let bgra = icon_bgra_straight(size as u32, variant);
    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = GetDC(None);
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let color = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok();
        ReleaseDC(None, dc);
        let color = color?;
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
        let mask = CreateBitmap(size, size, 1, 1, None);
        let ii = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&ii).ok();
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        icon
    }
}

pub struct Tray {
    hwnd: HWND,
    icon_normal: Option<HICON>,
    icon_rec: Option<HICON>,
    recording: bool,
    tip: String,
}

impl Tray {
    pub fn new(hwnd: HWND) -> Self {
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
        Self {
            hwnd,
            icon_normal: make_hicon(size, IconVariant::Normal),
            icon_rec: make_hicon(size, IconVariant::Recording),
            recording: false,
            tip: format!("RustZoom {}", rustzoom_core::VERSION),
        }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: WM_APP_TRAY,
            hIcon: (if self.recording {
                self.icon_rec
            } else {
                self.icon_normal
            })
            .unwrap_or_default(),
            ..Default::default()
        };
        copy_wide(&mut nid.szTip, &self.tip);
        nid
    }

    /// Adiciona o ícone (também usado após `TaskbarCreated`).
    pub fn add(&self) -> bool {
        unsafe {
            let mut nid = self.data();
            let ok = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
            nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &nid);
            ok
        }
    }

    pub fn set_recording(&mut self, recording: bool, tip: &str) {
        self.recording = recording;
        self.tip = tip.to_string();
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &self.data());
        }
    }

    /// Mostra uma notificação do sistema a partir do ícone.
    pub fn balloon(&self, title: &str, text: &str, warning: bool) {
        let mut nid = self.data();
        nid.uFlags = NIF_INFO;
        copy_wide(&mut nid.szInfoTitle, title);
        copy_wide(&mut nid.szInfo, text);
        nid.dwInfoFlags = if warning { NIIF_WARNING } else { NIIF_INFO };
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn remove(&self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data());
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.remove();
        unsafe {
            for i in [self.icon_normal, self.icon_rec].into_iter().flatten() {
                let _ = DestroyIcon(i);
            }
        }
    }
}
