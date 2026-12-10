//! Atalhos globais com `RegisterHotKey`.
//!
//! - Não há hook de teclado (`SetWindowsHookEx`): o próprio Windows entrega
//!   `WM_HOTKEY` à janela oculta do RustZoom — é a API oficial e não invasiva.
//! - Se outro programa já registrou a mesma combinação, `RegisterHotKey`
//!   falha: isso é exatamente a **detecção de conflito** e é reportado ao usuário.
//! - `MOD_NOREPEAT` evita disparos repetidos ao segurar as teclas.

use rustzoom_core::actions::Action;
use rustzoom_core::hotkey::{Hotkey, HotkeyKey};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    UnregisterHotKey,
};

/// Ids >= 100 são atalhos temporários (ex.: controles do Live Zoom).
pub const ID_LIVE_IN: i32 = 101;
pub const ID_LIVE_OUT: i32 = 102;
pub const ID_LIVE_ESC: i32 = 103;

pub fn vk_of(k: HotkeyKey) -> u32 {
    match k {
        HotkeyKey::Char(c) => c as u32, // 'A'..'Z' e '0'..'9' coincidem com os VK
        HotkeyKey::F(n) => 0x70 + (n as u32 - 1),
        HotkeyKey::Space => 0x20,
        HotkeyKey::Escape => 0x1B,
        HotkeyKey::Left => 0x25,
        HotkeyKey::Up => 0x26,
        HotkeyKey::Right => 0x27,
        HotkeyKey::Down => 0x28,
        HotkeyKey::PrintScreen => 0x2C,
    }
}

/// Inverso de [`vk_of`] (usado pela janela de configurações).
pub fn key_of_vk(vk: u32) -> Option<HotkeyKey> {
    Some(match vk {
        0x30..=0x39 | 0x41..=0x5A => HotkeyKey::Char(char::from_u32(vk)?),
        0x70..=0x87 => HotkeyKey::F((vk - 0x70 + 1) as u8),
        0x20 => HotkeyKey::Space,
        0x1B => HotkeyKey::Escape,
        0x25 => HotkeyKey::Left,
        0x26 => HotkeyKey::Up,
        0x27 => HotkeyKey::Right,
        0x28 => HotkeyKey::Down,
        0x2C => HotkeyKey::PrintScreen,
        _ => return None,
    })
}

pub fn modifiers_of(h: &Hotkey) -> HOT_KEY_MODIFIERS {
    let mut m = MOD_NOREPEAT;
    if h.ctrl {
        m |= MOD_CONTROL;
    }
    if h.shift {
        m |= MOD_SHIFT;
    }
    if h.alt {
        m |= MOD_ALT;
    }
    if h.meta {
        m |= MOD_WIN;
    }
    m
}

pub fn register_raw(hwnd: HWND, id: i32, h: &Hotkey) -> bool {
    unsafe { RegisterHotKey(Some(hwnd), id, modifiers_of(h), vk_of(h.key)).is_ok() }
}

pub fn unregister(hwnd: HWND, id: i32) {
    unsafe {
        let _ = UnregisterHotKey(Some(hwnd), id);
    }
}

/// Registra os atalhos e retorna a lista de problemas (conflitos/erros).
pub fn register_all(hwnd: HWND, list: &[(Action, Hotkey)]) -> Vec<String> {
    let mut problems = Vec::new();
    for (a, h) in list {
        if !a.is_available() {
            continue; // recurso planejado: não ocupa o atalho de ninguém
        }
        if !register_raw(hwnd, a.id() as i32, h) {
            problems.push(format!(
                "{} ({}) já está em uso por outro programa",
                h.display(false),
                a.label_pt()
            ));
        }
    }
    problems
}

pub fn unregister_all(hwnd: HWND) {
    for a in Action::ALL {
        unregister(hwnd, a.id() as i32);
    }
}
