//! RustZoom — ponto de entrada.
//!
//! Cada plataforma tem seu backend nativo:
//! - `win`: aplicativo de bandeja do sistema (Win32, GDI, Magnification API, Media Foundation);
//! - `mac`: aplicativo de barra de menus (AppKit, CoreGraphics, Carbon hotkeys);
//! - `linux`: aplicativo de bandeja (X11/XWayland via x11rb, StatusNotifierItem,
//!   portais xdg-desktop-portal no Wayland).
//!
//! Toda a lógica de interação e o desenho vêm dos crates compartilhados
//! `rustzoom-core` e `rustzoom-render`.

// Em release não abre console no Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod win;

#[cfg(target_os = "macos")]
mod mac;

#[cfg(target_os = "linux")]
mod linux;

// As partes puras do backend Linux (layout de pixels X11, keysyms) também são
// testadas nos outros hosts, para que `cargo test` no Windows/macOS as cubra.
#[cfg(all(test, not(target_os = "linux")))]
#[allow(dead_code)]
#[path = "linux/keysym.rs"]
mod linux_keysym;
#[cfg(all(test, not(target_os = "linux")))]
#[allow(dead_code)]
#[path = "linux/pixels.rs"]
mod linux_pixels;

fn main() {
    #[cfg(windows)]
    win::run();

    #[cfg(target_os = "macos")]
    mac::run();

    #[cfg(target_os = "linux")]
    linux::run();

    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    eprintln!("RustZoom suporta apenas Windows, macOS e Linux.");
}
