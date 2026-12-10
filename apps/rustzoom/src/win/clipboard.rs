//! Área de transferência nativa: a imagem é publicada em dois formatos
//! - `CF_DIB` (bitmap de 32 bits) — entendido por qualquer programa;
//! - `"PNG"` (formato registrado) — preferido por Office, navegadores etc.
//!
//! Nada de servidores locais: a transferência é feita por memória global
//! (`GlobalAlloc`) entregue ao sistema com `SetClipboardData`.

use super::util::wide;
use rustzoom_render::{Image, encode_png};
use windows::Win32::Foundation::GlobalFree;
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFOHEADER};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_DIB;
use windows::core::PCWSTR;

fn global_from_bytes(bytes: &[u8]) -> windows::core::Result<HANDLE> {
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let p = GlobalLock(h) as *mut u8;
        if p.is_null() {
            let _ = GlobalFree(Some(h));
            return Err(windows::core::Error::from_thread());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        let _ = GlobalUnlock(h);
        Ok(HANDLE(h.0))
    }
}

/// DIB "bottom-up" de 32 bits (formato clássico de CF_DIB).
fn dib_bytes(img: &Image) -> Vec<u8> {
    let hdr = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: img.width as i32,
        biHeight: img.height as i32,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: img.width * img.height * 4,
        ..Default::default()
    };
    let mut out = Vec::with_capacity(std::mem::size_of::<BITMAPINFOHEADER>() + img.bgra.len());
    out.extend_from_slice(unsafe {
        std::slice::from_raw_parts(
            &hdr as *const _ as *const u8,
            std::mem::size_of::<BITMAPINFOHEADER>(),
        )
    });
    let stride = (img.width * 4) as usize;
    for row in (0..img.height as usize).rev() {
        out.extend_from_slice(&img.bgra[row * stride..(row + 1) * stride]);
    }
    out
}

pub fn copy_image(owner: HWND, img: &Image) -> Result<(), String> {
    if img.width == 0 || img.height == 0 {
        return Err("imagem vazia".into());
    }
    let dib = dib_bytes(img);
    let png = encode_png(img).map_err(|e| e.to_string())?;
    unsafe {
        // Outro programa pode estar com a área de transferência aberta: tenta algumas vezes.
        let mut opened = false;
        for _ in 0..10 {
            if OpenClipboard(Some(owner)).is_ok() {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if !opened {
            return Err("área de transferência ocupada por outro programa".into());
        }
        let result = (|| -> windows::core::Result<()> {
            EmptyClipboard()?;
            SetClipboardData(CF_DIB.0 as u32, Some(global_from_bytes(&dib)?))?;
            let name = wide("PNG");
            let fmt = RegisterClipboardFormatW(PCWSTR(name.as_ptr()));
            if fmt != 0 {
                SetClipboardData(fmt, Some(global_from_bytes(&png)?))?;
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        result.map_err(|e| e.message().to_string())
    }
}
