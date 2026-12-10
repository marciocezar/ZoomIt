//! Captura de tela via GDI (`BitBlt` do DC da tela para uma DIB section).
//!
//! Por que GDI e não Windows Graphics Capture (WGC)?
//! - Para uma **foto** do monitor (zoom estático, desenho, recorte) o BitBlt é
//!   síncrono, simples e rápido (poucos ms em 1080p), sem a borda amarela de
//!   captura que o WGC pode exibir e sem exigir D3D11.
//! - Para a **gravação** reutilizamos o mesmo `ScreenGrabber` (DIB persistente)
//!   num thread dedicado. O WGC fica registrado como evolução no roadmap.
//!
//! Janelas do próprio RustZoom marcadas com `WDA_EXCLUDEFROMCAPTURE` (ex.: o
//! indicador de gravação) não aparecem nas capturas — evita captura recursiva.

use rustzoom_render::Image;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HBITMAP, HDC, HGDIOBJ, ReleaseDC, SRCCOPY,
    SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CURSOR_SHOWING, CURSORINFO, DI_NORMAL, DrawIconEx, GetCursorInfo, GetIconInfo, ICONINFO,
};

/// DIB de 32 bits (top-down) reutilizável para capturas repetidas.
pub struct ScreenGrabber {
    pub width: i32,
    pub height: i32,
    memdc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
}

impl ScreenGrabber {
    pub fn new(width: i32, height: i32) -> windows::core::Result<Self> {
        unsafe {
            let screen = GetDC(None);
            let memdc = CreateCompatibleDC(Some(screen));
            ReleaseDC(None, screen);
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height, // negativo = top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(Some(memdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let old = SelectObject(memdc, bitmap.into());
            Ok(Self {
                width,
                height,
                memdc,
                bitmap,
                old,
                bits: bits as *mut u8,
            })
        }
    }

    /// Copia a região da tela que começa em (x, y) (coordenadas virtuais) para a DIB.
    pub fn grab(&mut self, x: i32, y: i32, with_cursor: bool) -> windows::core::Result<&[u8]> {
        unsafe {
            let screen = GetDC(None);
            let r = BitBlt(
                self.memdc,
                0,
                0,
                self.width,
                self.height,
                Some(screen),
                x,
                y,
                SRCCOPY | CAPTUREBLT,
            );
            ReleaseDC(None, screen);
            r?;
            if with_cursor {
                self.draw_cursor(x, y);
            }
            Ok(std::slice::from_raw_parts(
                self.bits,
                (self.width * self.height * 4) as usize,
            ))
        }
    }

    unsafe fn draw_cursor(&self, x: i32, y: i32) {
        unsafe {
            let mut ci = CURSORINFO {
                cbSize: std::mem::size_of::<CURSORINFO>() as u32,
                ..Default::default()
            };
            if GetCursorInfo(&mut ci).is_err() || ci.flags != CURSOR_SHOWING {
                return;
            }
            let mut ii = ICONINFO::default();
            if GetIconInfo(ci.hCursor.into(), &mut ii).is_err() {
                return;
            }
            let _ = DrawIconEx(
                self.memdc,
                ci.ptScreenPos.x - x - ii.xHotspot as i32,
                ci.ptScreenPos.y - y - ii.yHotspot as i32,
                ci.hCursor.into(),
                0,
                0,
                0,
                None,
                DI_NORMAL,
            );
            if !ii.hbmColor.is_invalid() {
                let _ = DeleteObject(ii.hbmColor.into());
            }
            if !ii.hbmMask.is_invalid() {
                let _ = DeleteObject(ii.hbmMask.into());
            }
        }
    }
}

impl Drop for ScreenGrabber {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.memdc, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.memdc);
        }
    }
}

/// Foto de uma região da tela como imagem BGRA opaca.
pub fn capture_rect(r: &RECT, with_cursor: bool) -> windows::core::Result<Image> {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let mut g = ScreenGrabber::new(w, h)?;
    let data = g.grab(r.left, r.top, with_cursor)?.to_vec();
    let mut img = Image {
        width: w as u32,
        height: h as u32,
        bgra: data,
    };
    img.force_opaque();
    Ok(img)
}
