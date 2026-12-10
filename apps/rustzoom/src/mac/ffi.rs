//! FFI mínimo para frameworks C do macOS que o RustZoom usa diretamente.
//!
//! - **Carbon** (`RegisterEventHotKey`): atalhos globais sem pedir a permissão
//!   de Acessibilidade nem de Monitoramento de Entrada — é a mesma API usada
//!   por muitos utilitários de barra de menus.
//! - **CoreGraphics**: permissão de Gravação de Tela e captura de fallback.
//! - **ScreenCaptureKit / ServiceManagement**: só precisam ser *linkados*; as
//!   classes são usadas pelo runtime Objective-C (`AnyClass::get`).

#![allow(non_upper_case_globals, dead_code)]

use std::ffi::c_void;

pub type OSStatus = i32;
pub type EventTargetRef = *mut c_void;
pub type EventHandlerRef = *mut c_void;
pub type EventHandlerCallRef = *mut c_void;
pub type EventRef = *mut c_void;
pub type EventHotKeyRef = *mut c_void;
pub type EventHandlerUPP = extern "C" fn(EventHandlerCallRef, EventRef, *mut c_void) -> OSStatus;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EventTypeSpec {
    pub event_class: u32,
    pub event_kind: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct EventHotKeyID {
    pub signature: u32,
    pub id: u32,
}

pub const fn four_cc(s: &[u8; 4]) -> u32 {
    ((s[0] as u32) << 24) | ((s[1] as u32) << 16) | ((s[2] as u32) << 8) | s[3] as u32
}

pub const kEventClassKeyboard: u32 = four_cc(b"keyb");
pub const kEventHotKeyPressed: u32 = 5;
pub const kEventParamDirectObject: u32 = four_cc(b"----");
pub const typeEventHotKeyID: u32 = four_cc(b"hkid");
pub const eventHotKeyExistsErr: OSStatus = -9878;

// Modificadores Carbon
pub const cmdKey: u32 = 1 << 8;
pub const shiftKey: u32 = 1 << 9;
pub const optionKey: u32 = 1 << 11;
pub const controlKey: u32 = 1 << 12;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    pub fn GetApplicationEventTarget() -> EventTargetRef;
    pub fn InstallEventHandler(
        target: EventTargetRef,
        handler: EventHandlerUPP,
        num_types: u32,
        list: *const EventTypeSpec,
        user_data: *mut c_void,
        out_ref: *mut EventHandlerRef,
    ) -> OSStatus;
    pub fn RegisterEventHotKey(
        key_code: u32,
        modifiers: u32,
        id: EventHotKeyID,
        target: EventTargetRef,
        options: u32,
        out_ref: *mut EventHotKeyRef,
    ) -> OSStatus;
    pub fn UnregisterEventHotKey(r: EventHotKeyRef) -> OSStatus;
    pub fn GetEventParameter(
        event: EventRef,
        name: u32,
        desired_type: u32,
        actual_type: *mut u32,
        buffer_size: usize,
        actual_size: *mut usize,
        data: *mut c_void,
    ) -> OSStatus;
}

/// Tipo opaco `CGImage` com a codificação Objective-C correta, para poder
/// passá-lo a `msg_send!` (o objc2 verifica codificações em debug).
#[repr(C)]
pub struct CGImage {
    _priv: [u8; 0],
}

unsafe impl objc2::RefEncode for CGImage {
    const ENCODING_REF: objc2::Encoding =
        objc2::Encoding::Pointer(&objc2::Encoding::Struct("CGImage", &[]));
}

/// Tipo opaco `CGContext` (mesma ideia de [`CGImage`]).
#[repr(C)]
pub struct CGContext {
    _priv: [u8; 0],
}

unsafe impl objc2::RefEncode for CGContext {
    const ENCODING_REF: objc2::Encoding =
        objc2::Encoding::Pointer(&objc2::Encoding::Struct("CGContext", &[]));
}

pub type CGColorSpaceRef = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CGRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// `kCGImageAlphaPremultipliedFirst | kCGBitmapByteOrder32Little`: BGRA
/// pré-multiplicado na memória — exatamente o layout do `rustzoom-render`.
pub const BGRA_PREMULTIPLIED: u32 = 2 | (2 << 12);
/// `kCGInterpolationNone`
pub const kCGInterpolationNone: i32 = 1;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    pub fn CGColorSpaceCreateDeviceRGB() -> CGColorSpaceRef;
    pub fn CGColorSpaceRelease(cs: CGColorSpaceRef);
    pub fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: CGColorSpaceRef,
        bitmap_info: u32,
    ) -> *mut CGContext;
    pub fn CGBitmapContextGetData(ctx: *mut CGContext) -> *mut c_void;
    pub fn CGBitmapContextCreateImage(ctx: *mut CGContext) -> *mut CGImage;
    pub fn CGContextRelease(ctx: *mut CGContext);
    pub fn CGContextDrawImage(ctx: *mut CGContext, rect: CGRect, image: *mut CGImage);
    pub fn CGContextSetInterpolationQuality(ctx: *mut CGContext, q: i32);
    pub fn CGDataProviderCreateWithData(
        info: *mut c_void,
        data: *const c_void,
        size: usize,
        release: Option<extern "C" fn(*mut c_void, *const c_void, usize)>,
    ) -> *mut c_void;
    pub fn CGDataProviderRelease(p: *mut c_void);
    pub fn CGImageCreate(
        width: usize,
        height: usize,
        bits_per_component: usize,
        bits_per_pixel: usize,
        bytes_per_row: usize,
        space: CGColorSpaceRef,
        bitmap_info: u32,
        provider: *mut c_void,
        decode: *const f64,
        should_interpolate: bool,
        intent: i32,
    ) -> *mut CGImage;
    pub fn CGImageCreateWithImageInRect(image: *mut CGImage, rect: CGRect) -> *mut CGImage;
    pub fn CGPreflightScreenCaptureAccess() -> bool;
    pub fn CGRequestScreenCaptureAccess() -> bool;
    pub fn CGDisplayCreateImage(display: u32) -> *mut CGImage;
    pub fn CGImageRelease(image: *mut CGImage);
    pub fn CGImageRetain(image: *mut CGImage) -> *mut CGImage;
}

/// `CMTime` (CoreMedia), passado por valor a `setMinimumFrameInterval:`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CMTime {
    pub value: i64,
    pub timescale: i32,
    pub flags: u32,
    pub epoch: i64,
}

unsafe impl objc2::Encode for CMTime {
    const ENCODING: objc2::Encoding = objc2::Encoding::Struct(
        "?",
        &[
            objc2::Encoding::LongLong,
            objc2::Encoding::Int,
            objc2::Encoding::UInt,
            objc2::Encoding::LongLong,
        ],
    );
}

/// `kCVPixelFormatType_32BGRA`
pub const kCVPixelFormatType_32BGRA: u32 = four_cc(b"BGRA");
/// `kCVPixelBufferLock_ReadOnly`
pub const kCVPixelBufferLock_ReadOnly: u64 = 1;

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    pub fn CMSampleBufferGetImageBuffer(sbuf: *mut c_void) -> *mut c_void;
}

#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    pub fn CVPixelBufferLockBaseAddress(pb: *mut c_void, flags: u64) -> i32;
    pub fn CVPixelBufferUnlockBaseAddress(pb: *mut c_void, flags: u64) -> i32;
    pub fn CVPixelBufferGetBaseAddress(pb: *mut c_void) -> *mut c_void;
    pub fn CVPixelBufferGetBytesPerRow(pb: *mut c_void) -> usize;
    pub fn CVPixelBufferGetWidth(pb: *mut c_void) -> usize;
    pub fn CVPixelBufferGetHeight(pb: *mut c_void) -> usize;
    pub fn CVPixelBufferGetPixelFormatType(pb: *mut c_void) -> u32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    pub fn CFRetain(p: *const c_void) -> *const c_void;
    pub fn CFRelease(p: *const c_void);
}

unsafe extern "C" {
    pub fn dispatch_queue_create(
        label: *const std::ffi::c_char,
        attr: *mut c_void,
    ) -> *mut objc2::runtime::AnyObject;
}

#[link(name = "ScreenCaptureKit", kind = "framework")]
unsafe extern "C" {}

#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}
