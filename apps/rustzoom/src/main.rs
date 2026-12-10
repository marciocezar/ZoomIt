//! RustZoom — ponto de entrada.
//!
//! Cada plataforma tem seu backend nativo:
//! - `win`: aplicativo de bandeja do sistema (Win32, GDI, Magnification API, Media Foundation);
//! - `mac`: aplicativo de barra de menus (AppKit, CoreGraphics, Carbon hotkeys).
//!
//! Toda a lógica de interação e o desenho vêm dos crates compartilhados
//! `rustzoom-core` e `rustzoom-render`.

// Em release não abre console no Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod win;

#[cfg(target_os = "macos")]
mod mac;

fn main() {
    #[cfg(windows)]
    win::run();

    #[cfg(target_os = "macos")]
    mac::run();

    #[cfg(not(any(windows, target_os = "macos")))]
    eprintln!("RustZoom suporta apenas Windows e macOS.");
}
