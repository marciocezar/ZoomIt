//! Live Zoom no macOS: lupa ao vivo da tela inteira.
//!
//! O macOS não tem uma API pública equivalente à Magnification API do Windows
//! (`MagSetFullscreenTransform`). Usamos então:
//! - um `SCStream` (ScreenCaptureKit) do monitor, em BGRA, **excluindo o
//!   próprio RustZoom** do filtro — sem isso a janela capturaria a si mesma
//!   (efeito espelho);
//! - uma janela sem borda por cima de tudo que **ignora o mouse**: cliques,
//!   rolagem e teclado continuam indo para os apps de baixo;
//! - a cada tique (`live_refresh_ms`) a janela desenha o recorte do último
//!   quadro ampliado. O recorte usa a mesma fórmula do zoom estático
//!   (`ZoomView`): o ponto sob o cursor real é exatamente o que aparece
//!   ampliado sob ele, então clicar "no que se vê" funciona.
//!
//! Controles (atalhos temporários, só enquanto ativo): Ctrl+↑/Ctrl+↓ mudam o
//! nível, Esc ou Ctrl+4 desligam, Ctrl+2 congela a vista para desenhar.

use super::capture::{self, ScreenInfo};
use super::ffi::*;
use super::hotkeys;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, AnyProtocol};
use objc2::{AnyThread, ClassType, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSEvent, NSGraphicsContext, NSView, NSWindow,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSPoint, NSRect, NSTimer};
use rustzoom_core::geometry::Point;
use rustzoom_core::hotkey::{Hotkey, HotkeyKey};
use rustzoom_core::zoom::ZoomView;
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::Mutex;

/// Último quadro recebido (CVPixelBuffer retido).
struct Frame(*mut c_void);
// SAFETY: CVPixelBuffer é um objeto CoreFoundation com contagem de
// referências atômica; o acesso aos pixels é feito com lock/unlock.
unsafe impl Send for Frame {}
impl Drop for Frame {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) };
    }
}

static LATEST: Mutex<Option<Frame>> = Mutex::new(None);

define_class!(
    // SAFETY: NSObject sem requisitos de subclasse; sem Drop. O método é
    // chamado pelo ScreenCaptureKit numa fila própria (não no thread principal).
    #[unsafe(super(NSObject))]
    #[name = "RZLiveOutput"]
    struct LiveOutput;

    impl LiveOutput {
        /// `SCStreamOutput.stream:didOutputSampleBuffer:ofType:`
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn did_output(&self, _stream: &AnyObject, sample: *mut c_void, kind: isize) {
            // 0 = SCStreamOutputTypeScreen. Quadros "idle" não têm imagem.
            if kind != 0 || sample.is_null() {
                return;
            }
            let pb = unsafe { CMSampleBufferGetImageBuffer(sample) };
            if pb.is_null() {
                return;
            }
            unsafe { CFRetain(pb) };
            if let Ok(mut l) = LATEST.lock() {
                *l = Some(Frame(pb));
            }
        }
    }

    unsafe impl NSObjectProtocol for LiveOutput {}
);

define_class!(
    // SAFETY: NSView pode ser subclassificada; não implementamos Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "RZLiveView"]
    struct LiveView;

    impl LiveView {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _r: NSRect) {
            draw(self.bounds());
        }
    }

    unsafe impl NSObjectProtocol for LiveView {}
);

struct LiveZoom {
    window: Retained<NSWindow>,
    view: Retained<LiveView>,
    stream: Retained<AnyObject>,
    _output: Retained<LiveOutput>,
    info: ScreenInfo,
    level: f32,
    target: f32,
    timer: Retained<NSTimer>,
}

thread_local! {
    static LIVE: RefCell<Option<LiveZoom>> = const { RefCell::new(None) };
}

pub fn is_active() -> bool {
    LIVE.with(|l| l.borrow().is_some())
}

/// Nível atual (para congelar a mesma vista no modo desenho).
pub fn level() -> Option<f32> {
    LIVE.with(|l| l.borrow().as_ref().map(|z| z.level))
}

pub fn start(
    mtm: MainThreadMarker,
    info: ScreenInfo,
    level: f32,
    refresh_ms: u32,
    ctrl: &AnyObject,
) -> Result<(), String> {
    stop();
    if !capture::has_permission() {
        capture::request_permission();
        return Err(
            "O Live Zoom precisa da permissão \"Gravação de Tela e Áudio do Sistema\". \
             Conceda em Ajustes do Sistema › Privacidade e Segurança e reabra o app."
                .into(),
        );
    }
    let stream_cls = AnyClass::get(c"SCStream").ok_or("ScreenCaptureKit indisponível")?;
    let filter_cls = AnyClass::get(c"SCContentFilter").ok_or("SCContentFilter indisponível")?;
    let config_cls =
        AnyClass::get(c"SCStreamConfiguration").ok_or("SCStreamConfiguration indisponível")?;

    // Janela transparente ao mouse, acima de tudo, em todos os Spaces.
    let frame = info.frame;
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            frame,
            NSWindowStyleMask::Borderless,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    let view: Retained<LiveView> = unsafe {
        msg_send![LiveView::alloc(mtm), initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), frame.size)]
    };
    unsafe { window.setReleasedWhenClosed(false) };
    window.setLevel(1000);
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setHasShadow(false);
    window.setIgnoresMouseEvents(true);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    window.setContentView(Some(&view));
    window.orderFrontRegardless();

    let fail = |e: String| {
        window.orderOut(None);
        window.close();
        Err(e)
    };

    // Filtro: monitor inteiro, menos a nossa janela (sem isso a lupa captura
    // a si mesma: zoom infinito). A janela precisa estar na tela para o
    // ScreenCaptureKit listá-la; um app só de barra de menus não aparece na
    // lista de aplicativos enquanto não tem janela, por isso buscamos as duas.
    let me = std::process::id() as i32;
    let win_id = window.windowNumber() as u32;
    let mut found = None;
    for attempt in 0..8 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        let content = match capture::shareable_content() {
            Ok(c) => c,
            Err(e) => return fail(e),
        };
        let display = match capture::find_display(&content, info.display_id) {
            Ok(d) => d,
            Err(e) => return fail(e),
        };
        let apps: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*content, applications] };
        let app = apps.iter().find(|a| {
            let pid: i32 = unsafe { msg_send![&**a, processID] };
            pid == me
        });
        let windows: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*content, windows] };
        let ours = windows.iter().find(|w| {
            let id: u32 = unsafe { msg_send![&**w, windowID] };
            id == win_id
        });
        if app.is_some() || ours.is_some() {
            found = Some((display, app, ours));
            break;
        }
    }
    let Some((display, app, ours)) = found else {
        return fail(
            "não foi possível excluir a janela do RustZoom da captura \
             (o Live Zoom mostraria a si mesmo)"
                .into(),
        );
    };
    rustzoom_core::log::info(if app.is_some() {
        "Live Zoom: RustZoom excluído da captura (app)"
    } else {
        "Live Zoom: RustZoom excluído da captura (janela)"
    });
    let empty: Retained<NSArray<AnyObject>> = NSArray::new();
    let filter: Retained<AnyObject> = unsafe {
        let a: objc2::rc::Allocated<AnyObject> = msg_send![filter_cls, alloc];
        match (&app, &ours) {
            (Some(app), _) => {
                let excluded = NSArray::from_retained_slice(std::slice::from_ref(app));
                msg_send![a, initWithDisplay: &*display, excludingApplications: &*excluded, exceptingWindows: &*empty]
            }
            (None, Some(w)) => {
                let excluded = NSArray::from_retained_slice(std::slice::from_ref(w));
                msg_send![a, initWithDisplay: &*display, excludingWindows: &*excluded]
            }
            (None, None) => unreachable!(),
        }
    };

    let fps = (1000 / refresh_ms.max(1)).clamp(15, 120) as i32;
    let config: Retained<AnyObject> = unsafe { msg_send![config_cls, new] };
    unsafe {
        let _: () = msg_send![&*config, setWidth: info.width_px];
        let _: () = msg_send![&*config, setHeight: info.height_px];
        let _: () = msg_send![&*config, setPixelFormat: kCVPixelFormatType_32BGRA];
        let _: () = msg_send![&*config, setShowsCursor: false];
        let _: () = msg_send![&*config, setQueueDepth: 3isize];
        let _: () = msg_send![&*config, setMinimumFrameInterval: CMTime { value: 1, timescale: fps, flags: 1, epoch: 0 }];
    }

    let stream: Retained<AnyObject> = unsafe {
        let a: objc2::rc::Allocated<AnyObject> = msg_send![stream_cls, alloc];
        let delegate: Option<&AnyObject> = None;
        msg_send![a, initWithFilter: &*filter, configuration: &*config, delegate: delegate]
    };

    // O ScreenCaptureKit confere a conformidade ao protocolo da saída.
    if let Some(proto) = AnyProtocol::get(c"SCStreamOutput") {
        unsafe {
            objc2::ffi::class_addProtocol(
                LiveOutput::class() as *const AnyClass as *mut AnyClass,
                proto,
            );
        }
    }
    let output: Retained<LiveOutput> = unsafe { msg_send![LiveOutput::alloc(), init] };
    let queue =
        unsafe { dispatch_queue_create(c"rustzoom.livezoom".as_ptr(), std::ptr::null_mut()) };
    let added: bool = unsafe {
        msg_send![&*stream, addStreamOutput: &*output, type: 0isize, sampleHandlerQueue: queue, error: std::ptr::null_mut::<*mut AnyObject>()]
    };
    if !added {
        return fail("SCStream recusou a saída de vídeo".into());
    }
    let on_start = RcBlock::new(|err: *mut AnyObject| {
        if let Some(e) = unsafe { err.as_ref() } {
            let d: Retained<objc2_foundation::NSString> =
                unsafe { msg_send![e, localizedDescription] };
            rustzoom_core::log::error(format!("Live Zoom: SCStream não iniciou: {d}"));
        }
    });
    unsafe {
        let _: () = msg_send![&*stream, startCaptureWithCompletionHandler: &*on_start];
    }

    let timer = unsafe {
        NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
            refresh_ms.max(1) as f64 / 1000.0,
            ctrl,
            sel!(liveTick:),
            None,
            true,
        )
    };

    let key = |ctrl, key| Hotkey {
        ctrl,
        shift: false,
        alt: false,
        meta: false,
        key,
    };
    hotkeys::register_temporary(&[
        (hotkeys::ID_LIVE_IN, key(true, HotkeyKey::Up)),
        (hotkeys::ID_LIVE_OUT, key(true, HotkeyKey::Down)),
        (hotkeys::ID_LIVE_ESC, key(false, HotkeyKey::Escape)),
    ]);

    LIVE.with(|l| {
        *l.borrow_mut() = Some(LiveZoom {
            window,
            view,
            stream,
            _output: output,
            info,
            level: 1.0,
            target: level.clamp(1.0, 32.0),
            timer,
        })
    });
    rustzoom_core::log::info("Live Zoom ligado");
    Ok(())
}

pub fn stop() {
    let Some(z) = LIVE.with(|l| l.borrow_mut().take()) else {
        return;
    };
    hotkeys::unregister_temporary();
    z.timer.invalidate();
    let done = RcBlock::new(|_err: *mut AnyObject| {});
    unsafe {
        let _: () = msg_send![&*z.stream, stopCaptureWithCompletionHandler: &*done];
    }
    z.window.orderOut(None);
    z.window.close();
    if let Ok(mut l) = LATEST.lock() {
        *l = None;
    }
    rustzoom_core::log::info("Live Zoom desligado");
}

pub fn zoom_by(factor: f32) {
    LIVE.with(|l| {
        if let Some(z) = l.borrow_mut().as_mut() {
            z.target = (z.target * factor).clamp(1.0, 32.0);
        }
    });
}

/// Chamado pelo NSTimer: anima o nível e pede um novo desenho.
pub fn on_tick() {
    LIVE.with(|l| {
        if let Some(z) = l.borrow_mut().as_mut() {
            if (z.level - z.target).abs() > 0.001 {
                z.level += (z.target - z.level) * 0.35;
                if (z.level - z.target).abs() < 0.01 {
                    z.level = z.target;
                }
            }
            z.view.setNeedsDisplay(true);
        }
    });
}

/// Visão equivalente ao estado atual, em pixels do monitor.
fn current_view(z: &LiveZoom) -> ZoomView {
    let (cx, cy) = z.info.to_pixels(NSEvent::mouseLocation());
    ZoomView::new(
        z.info.width_px as f32,
        z.info.height_px as f32,
        z.level,
        Point::new(cx, cy),
    )
}

/// Cursor atual em pixels do monitor do Live Zoom (para o modo desenho).
pub fn cursor_px() -> Option<(f32, f32)> {
    LIVE.with(|l| {
        l.borrow()
            .as_ref()
            .map(|z| z.info.to_pixels(NSEvent::mouseLocation()))
    })
}

fn draw(bounds: NSRect) {
    let src = LIVE.with(|l| {
        l.borrow()
            .as_ref()
            .map(|z| (current_view(z).source_rect(), z.info.width_px))
    });
    let Some((src, width_px)) = src else { return };
    // Retém o quadro fora do lock para não segurar a fila de captura.
    let pb = match LATEST.lock() {
        Ok(l) => match l.as_ref() {
            Some(f) => unsafe { CFRetain(f.0) as *mut c_void },
            None => return,
        },
        Err(_) => return,
    };
    let frame = Frame(pb);
    let Some(gc) = NSGraphicsContext::currentContext() else {
        return;
    };
    let cg: *mut CGContext = unsafe { msg_send![&*gc, CGContext] };
    if cg.is_null() {
        return;
    }
    unsafe {
        if CVPixelBufferGetPixelFormatType(frame.0) != kCVPixelFormatType_32BGRA
            || CVPixelBufferLockBaseAddress(frame.0, kCVPixelBufferLock_ReadOnly) != 0
        {
            return;
        }
        let base = CVPixelBufferGetBaseAddress(frame.0);
        let (w, h) = (
            CVPixelBufferGetWidth(frame.0),
            CVPixelBufferGetHeight(frame.0),
        );
        let bpr = CVPixelBufferGetBytesPerRow(frame.0);
        if !base.is_null() && w > 0 && h > 0 {
            // Sem cópia: a CGImage lê direto do buffer (travado até o fim do desenho).
            let provider = CGDataProviderCreateWithData(std::ptr::null_mut(), base, bpr * h, None);
            let cs = CGColorSpaceCreateDeviceRGB();
            let full = CGImageCreate(
                w,
                h,
                8,
                32,
                bpr,
                cs,
                BGRA_PREMULTIPLIED,
                provider,
                std::ptr::null(),
                false,
                0,
            );
            CGColorSpaceRelease(cs);
            CGDataProviderRelease(provider);
            if !full.is_null() {
                // O quadro pode vir em outra escala que a do monitor.
                let k = w as f64 / width_px.max(1) as f64;
                let crop = CGImageCreateWithImageInRect(
                    full,
                    CGRect {
                        x: src.x as f64 * k,
                        y: src.y as f64 * k,
                        w: src.w as f64 * k,
                        h: src.h as f64 * k,
                    },
                );
                if !crop.is_null() {
                    CGContextSetInterpolationQuality(cg, 0); // padrão (suave)
                    CGContextDrawImage(
                        cg,
                        CGRect {
                            x: bounds.origin.x,
                            y: bounds.origin.y,
                            w: bounds.size.width,
                            h: bounds.size.height,
                        },
                        crop,
                    );
                    CGImageRelease(crop);
                }
                CGImageRelease(full);
            }
        }
        CVPixelBufferUnlockBaseAddress(frame.0, kCVPixelBufferLock_ReadOnly);
    }
}
