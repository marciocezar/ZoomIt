//! Captura de tela no macOS.
//!
//! 1. **ScreenCaptureKit** (`SCScreenshotManager`, macOS 14+): API atual da
//!    Apple, respeita a permissão "Gravação de Tela e Áudio do Sistema" (TCC).
//! 2. Fallback: `CGDisplayCreateImage` (descontinuada, mas útil em macOS 12–13).
//!
//! O resultado é sempre convertido para BGRA pré-multiplicado (o formato do
//! `rustzoom-render`) desenhando a imagem num `CGBitmapContext` com
//! `PremultipliedFirst | ByteOrder32Little` (ver [`BgraBitmap`]).
//!
//! Nenhuma permissão é contornada: se o usuário não concedeu acesso, a função
//! pede a permissão (uma vez, via `CGRequestScreenCaptureAccess`) e retorna erro.

use super::ffi::{
    BGRA_PREMULTIPLIED, CGBitmapContextCreate, CGBitmapContextCreateImage, CGBitmapContextGetData,
    CGColorSpaceCreateDeviceRGB, CGColorSpaceRelease, CGContext, CGContextDrawImage,
    CGContextRelease, CGContextSetInterpolationQuality, CGDisplayCreateImage, CGImage,
    CGImageRelease, CGImageRetain, CGPreflightScreenCaptureAccess, CGRect,
    CGRequestScreenCaptureAccess, kCGInterpolationNone,
};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{MainThreadMarker, msg_send};
use objc2_app_kit::{NSEvent, NSGraphicsContext, NSScreen};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSString};
use rustzoom_render::Image;
use std::sync::mpsc;
use std::time::Duration;

/// Monitor alvo de uma captura.
pub struct ScreenInfo {
    /// Quadro do monitor em pontos (coordenadas globais, origem embaixo à esquerda).
    pub frame: NSRect,
    /// Fator Retina (pixels por ponto).
    pub scale: f64,
    pub display_id: u32,
    pub width_px: usize,
    pub height_px: usize,
}

impl ScreenInfo {
    /// Converte um ponto global (pontos) para pixels do monitor, origem no topo.
    pub fn to_pixels(&self, p: NSPoint) -> (f32, f32) {
        let x = (p.x - self.frame.origin.x) * self.scale;
        let y = (self.frame.origin.y + self.frame.size.height - p.y) * self.scale;
        (x as f32, y as f32)
    }
}

/// Monitor sob o cursor.
pub fn screen_under_mouse(mtm: MainThreadMarker) -> Option<ScreenInfo> {
    let p = NSEvent::mouseLocation();
    let screens = NSScreen::screens(mtm);
    let mut chosen: Option<Retained<NSScreen>> = None;
    for s in screens.iter() {
        let f = s.frame();
        if p.x >= f.origin.x
            && p.x <= f.origin.x + f.size.width
            && p.y >= f.origin.y
            && p.y <= f.origin.y + f.size.height
        {
            chosen = Some(s.clone());
            break;
        }
    }
    let s = chosen.or_else(|| NSScreen::mainScreen(mtm))?;
    let frame = s.frame();
    let scale = s.backingScaleFactor();
    let desc = s.deviceDescription();
    let key = NSString::from_str("NSScreenNumber");
    let num = desc.objectForKey(&key)?;
    let display_id: u32 = unsafe { msg_send![&*num, unsignedIntValue] };
    Some(ScreenInfo {
        frame,
        scale,
        display_id,
        width_px: (frame.size.width * scale).round() as usize,
        height_px: (frame.size.height * scale).round() as usize,
    })
}

pub fn has_permission() -> bool {
    unsafe { CGPreflightScreenCaptureAccess() }
}

/// Mostra o pedido de permissão do sistema (só aparece uma vez por app).
pub fn request_permission() -> bool {
    unsafe { CGRequestScreenCaptureAccess() }
}

pub(crate) struct SendPtr<T>(pub T);
unsafe impl<T> Send for SendPtr<T> {}

/// `SCShareableContent` atual (telas, apps e janelas que podem ser capturados).
pub(crate) fn shareable_content() -> Result<Retained<AnyObject>, String> {
    let content_cls =
        AnyClass::get(c"SCShareableContent").ok_or("ScreenCaptureKit indisponível")?;
    // Assíncrono → canal com timeout.
    let (tx, rx) = mpsc::channel::<SendPtr<Option<Retained<AnyObject>>>>();
    let block = RcBlock::new(move |content: *mut AnyObject, _err: *mut AnyObject| {
        let r = unsafe { Retained::retain(content) };
        let _ = tx.send(SendPtr(r));
    });
    unsafe {
        let _: () = msg_send![content_cls, getShareableContentWithCompletionHandler: &*block];
    }
    rx.recv_timeout(Duration::from_secs(3))
        .map_err(|_| "tempo esgotado em SCShareableContent".to_string())?
        .0
        .ok_or_else(|| "SCShareableContent sem conteúdo (permissão de Gravação de Tela?)".into())
}

/// `SCDisplay` do monitor com o `CGDirectDisplayID` dado.
pub(crate) fn find_display(
    content: &AnyObject,
    display_id: u32,
) -> Result<Retained<AnyObject>, String> {
    let displays: Retained<NSArray<AnyObject>> = unsafe { msg_send![content, displays] };
    displays
        .iter()
        .find(|d| {
            let id: u32 = unsafe { msg_send![&**d, displayID] };
            id == display_id
        })
        .ok_or_else(|| "monitor não encontrado no ScreenCaptureKit".into())
}

fn sck_capture(info: &ScreenInfo) -> Result<*mut CGImage, String> {
    let manager_cls = AnyClass::get(c"SCScreenshotManager")
        .ok_or("SCScreenshotManager requer macOS 14 ou superior")?;
    let filter_cls = AnyClass::get(c"SCContentFilter").ok_or("SCContentFilter indisponível")?;
    let config_cls =
        AnyClass::get(c"SCStreamConfiguration").ok_or("SCStreamConfiguration indisponível")?;

    let content = shareable_content()?;
    let display = find_display(&content, info.display_id)?;

    // 3. Filtro (monitor inteiro) + configuração (tamanho em pixels, sem cursor).
    let empty: Retained<NSArray<AnyObject>> = NSArray::new();
    let filter: Retained<AnyObject> = unsafe {
        let a: objc2::rc::Allocated<AnyObject> = msg_send![filter_cls, alloc];
        msg_send![a, initWithDisplay: &*display, excludingWindows: &*empty]
    };
    let config: Retained<AnyObject> = unsafe { msg_send![config_cls, new] };
    unsafe {
        let _: () = msg_send![&*config, setWidth: info.width_px];
        let _: () = msg_send![&*config, setHeight: info.height_px];
        let _: () = msg_send![&*config, setShowsCursor: false];
    }

    // 4. Captura (assíncrona).
    let (tx2, rx2) = mpsc::channel::<SendPtr<*mut CGImage>>();
    let block2 = RcBlock::new(move |img: *mut CGImage, _err: *mut AnyObject| {
        let r = if img.is_null() {
            img
        } else {
            unsafe { CGImageRetain(img) }
        };
        let _ = tx2.send(SendPtr(r));
    });
    unsafe {
        let _: () = msg_send![manager_cls, captureImageWithFilter: &*filter, configuration: &*config, completionHandler: &*block2];
    }
    let img = rx2
        .recv_timeout(Duration::from_secs(3))
        .map_err(|_| "tempo esgotado em SCScreenshotManager".to_string())?
        .0;
    if img.is_null() {
        return Err("SCScreenshotManager não retornou imagem".into());
    }
    Ok(img)
}

/// Bitmap BGRA pré-multiplicado (CoreGraphics), com o mesmo layout de memória
/// do `rustzoom-render`.
///
/// Atenção: `NSBitmapImageRep` **descarta** a flag `ThirtyTwoBitLittleEndian`
/// e acaba guardando ARGB — o alfa (255) era lido como azul e as cores das
/// anotações saíam trocadas. Por isso usamos `CGBitmapContext` diretamente.
pub struct BgraBitmap {
    ctx: *mut CGContext,
    pub width: usize,
    pub height: usize,
}

impl BgraBitmap {
    pub fn new(width: usize, height: usize) -> Option<Self> {
        unsafe {
            let cs = CGColorSpaceCreateDeviceRGB();
            let ctx = CGBitmapContextCreate(
                std::ptr::null_mut(),
                width,
                height,
                8,
                width * 4,
                cs,
                BGRA_PREMULTIPLIED,
            );
            CGColorSpaceRelease(cs);
            (!ctx.is_null()).then_some(Self { ctx, width, height })
        }
    }

    pub fn data_mut(&mut self) -> &mut [u8] {
        unsafe {
            let p = CGBitmapContextGetData(self.ctx) as *mut u8;
            std::slice::from_raw_parts_mut(p, self.width * self.height * 4)
        }
    }

    fn rect(&self) -> CGRect {
        CGRect {
            x: 0.0,
            y: 0.0,
            w: self.width as f64,
            h: self.height as f64,
        }
    }

    /// Desenha `img` ocupando o bitmap inteiro (linha 0 = topo).
    pub fn draw_image(&mut self, img: *mut CGImage) {
        unsafe { CGContextDrawImage(self.ctx, self.rect(), img) };
    }

    /// Instantâneo imutável do conteúdo atual (liberar com `CGImageRelease`).
    pub fn to_cgimage(&self) -> *mut CGImage {
        unsafe { CGBitmapContextCreateImage(self.ctx) }
    }

    /// Desenha o bitmap no contexto gráfico atual (dentro de `drawRect:`).
    pub fn present(&self, dst: NSRect) {
        let Some(gc) = NSGraphicsContext::currentContext() else {
            return;
        };
        let cg: *mut CGContext = unsafe { msg_send![&*gc, CGContext] };
        let img = self.to_cgimage();
        if cg.is_null() || img.is_null() {
            return;
        }
        unsafe {
            CGContextSetInterpolationQuality(cg, kCGInterpolationNone);
            CGContextDrawImage(
                cg,
                CGRect {
                    x: dst.origin.x,
                    y: dst.origin.y,
                    w: dst.size.width,
                    h: dst.size.height,
                },
                img,
            );
            CGImageRelease(img);
        }
    }
}

impl Drop for BgraBitmap {
    fn drop(&mut self) {
        unsafe { CGContextRelease(self.ctx) };
    }
}

/// Desenha um CGImage num bitmap BGRA do tamanho pedido.
fn cgimage_to_image(img: *mut CGImage, w: usize, h: usize) -> Result<Image, String> {
    let mut bmp = BgraBitmap::new(w, h).ok_or("falha ao criar bitmap BGRA")?;
    bmp.draw_image(img);
    let mut out = Image {
        width: w as u32,
        height: h as u32,
        bgra: bmp.data_mut().to_vec(),
    };
    out.force_opaque();
    Ok(out)
}

/// Foto do monitor como BGRA opaco.
#[allow(deprecated)]
pub fn capture(info: &ScreenInfo) -> Result<Image, String> {
    if !has_permission() {
        request_permission();
        return Err(
            "O RustZoom precisa da permissão \"Gravação de Tela e Áudio do Sistema\". \
                    Conceda em Ajustes do Sistema › Privacidade e Segurança e reabra o app."
                .into(),
        );
    }
    let img = match sck_capture(info) {
        Ok(i) => i,
        Err(e) => {
            rustzoom_core::log::warn(format!(
                "ScreenCaptureKit: {e}; usando CGDisplayCreateImage"
            ));
            let i = unsafe { CGDisplayCreateImage(info.display_id) };
            if i.is_null() {
                return Err(format!("captura falhou: {e}"));
            }
            i
        }
    };
    let r = cgimage_to_image(img, info.width_px, info.height_px);
    unsafe { CGImageRelease(img) };
    r
}
