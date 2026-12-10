//! Atalhos globais no macOS com `RegisterEventHotKey` (Carbon).
//!
//! Vantagens: não exige permissão de Acessibilidade/Monitoramento de Entrada
//! e não intercepta outras teclas. Limitação: atalhos de sistema (Spotlight,
//! Mission Control, capturas do macOS) não são reportados como conflito pela
//! API — por isso a documentação lista os conflitos conhecidos.

use super::ffi::*;
use rustzoom_core::actions::Action;
use rustzoom_core::hotkey::{Hotkey, HotkeyKey};
use std::cell::RefCell;

const SIGNATURE: u32 = four_cc(b"RZom");

/// Ids dos atalhos temporários (fora da faixa das `Action`s).
pub const ID_LIVE_IN: u32 = 100;
pub const ID_LIVE_OUT: u32 = 101;
pub const ID_LIVE_ESC: u32 = 102;

thread_local! {
    static REGISTERED: RefCell<Vec<EventHotKeyRef>> = const { RefCell::new(Vec::new()) };
    static TEMPORARY: RefCell<Vec<EventHotKeyRef>> = const { RefCell::new(Vec::new()) };
    static HANDLER_INSTALLED: RefCell<bool> = const { RefCell::new(false) };
}

/// Códigos de tecla virtuais do layout ANSI (`kVK_ANSI_*`, Events.h).
/// São posições físicas: em teclados ABNT2/ISO a tecla física é a mesma.
pub fn keycode_of(k: HotkeyKey) -> Option<u32> {
    Some(match k {
        HotkeyKey::Char(c) => match c {
            'A' => 0x00,
            'S' => 0x01,
            'D' => 0x02,
            'F' => 0x03,
            'H' => 0x04,
            'G' => 0x05,
            'Z' => 0x06,
            'X' => 0x07,
            'C' => 0x08,
            'V' => 0x09,
            'B' => 0x0B,
            'Q' => 0x0C,
            'W' => 0x0D,
            'E' => 0x0E,
            'R' => 0x0F,
            'Y' => 0x10,
            'T' => 0x11,
            '1' => 0x12,
            '2' => 0x13,
            '3' => 0x14,
            '4' => 0x15,
            '6' => 0x16,
            '5' => 0x17,
            '9' => 0x19,
            '7' => 0x1A,
            '8' => 0x1C,
            '0' => 0x1D,
            'O' => 0x1F,
            'U' => 0x20,
            'I' => 0x22,
            'P' => 0x23,
            'L' => 0x25,
            'J' => 0x26,
            'K' => 0x28,
            'N' => 0x2D,
            'M' => 0x2E,
            _ => return None,
        },
        HotkeyKey::F(n) => match n {
            1 => 0x7A,
            2 => 0x78,
            3 => 0x63,
            4 => 0x76,
            5 => 0x60,
            6 => 0x61,
            7 => 0x62,
            8 => 0x64,
            9 => 0x65,
            10 => 0x6D,
            11 => 0x67,
            12 => 0x6F,
            13 => 0x69,
            14 => 0x6B,
            15 => 0x71,
            16 => 0x6A,
            17 => 0x40,
            18 => 0x4F,
            19 => 0x50,
            20 => 0x5A,
            _ => return None,
        },
        HotkeyKey::Space => 0x31,
        HotkeyKey::Escape => 0x35,
        HotkeyKey::Left => 0x7B,
        HotkeyKey::Right => 0x7C,
        HotkeyKey::Down => 0x7D,
        HotkeyKey::Up => 0x7E,
        HotkeyKey::PrintScreen => return None,
    })
}

fn carbon_mods(h: &Hotkey) -> u32 {
    let mut m = 0;
    if h.ctrl {
        m |= controlKey;
    }
    if h.shift {
        m |= shiftKey;
    }
    if h.alt {
        m |= optionKey;
    }
    if h.meta {
        m |= cmdKey;
    }
    m
}

extern "C" fn on_hotkey(
    _call: EventHandlerCallRef,
    event: EventRef,
    _user: *mut std::ffi::c_void,
) -> OSStatus {
    let mut id = EventHotKeyID::default();
    let st = unsafe {
        GetEventParameter(
            event,
            kEventParamDirectObject,
            typeEventHotKeyID,
            std::ptr::null_mut(),
            std::mem::size_of::<EventHotKeyID>(),
            std::ptr::null_mut(),
            &mut id as *mut _ as *mut _,
        )
    };
    if st == 0 && id.signature == SIGNATURE {
        if id.id >= ID_LIVE_IN {
            super::on_temporary_hotkey(id.id);
        } else if let Some(a) = Action::from_id(id.id) {
            super::on_action(a);
        }
    }
    0
}

fn ensure_handler() {
    HANDLER_INSTALLED.with(|h| {
        if !*h.borrow() {
            let spec = EventTypeSpec {
                event_class: kEventClassKeyboard,
                event_kind: kEventHotKeyPressed,
            };
            let st = unsafe {
                InstallEventHandler(
                    GetApplicationEventTarget(),
                    on_hotkey,
                    1,
                    &spec,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if st == 0 {
                *h.borrow_mut() = true;
            } else {
                rustzoom_core::log::error(format!("InstallEventHandler falhou: {st}"));
            }
        }
    });
}

/// Registra os atalhos e devolve os problemas encontrados.
pub fn register_all(list: &[(Action, Hotkey)]) -> Vec<String> {
    ensure_handler();
    unregister_all();
    let mut problems = Vec::new();
    for (a, h) in list {
        if !a.is_available() {
            continue;
        }
        let Some(code) = keycode_of(h.key) else {
            problems.push(format!("{}: tecla não suportada no macOS", h.display(true)));
            continue;
        };
        let mut r: EventHotKeyRef = std::ptr::null_mut();
        let st = unsafe {
            RegisterEventHotKey(
                code,
                carbon_mods(h),
                EventHotKeyID {
                    signature: SIGNATURE,
                    id: a.id(),
                },
                GetApplicationEventTarget(),
                0,
                &mut r,
            )
        };
        if st == 0 {
            REGISTERED.with(|v| v.borrow_mut().push(r));
        } else if st == eventHotKeyExistsErr {
            problems.push(format!(
                "{} ({}) já está em uso por outro programa",
                h.display(true),
                a.label_pt()
            ));
        } else {
            problems.push(format!("{} ({}): erro {st}", h.display(true), a.label_pt()));
        }
    }
    problems
}

/// Registra atalhos válidos só enquanto um modo está ativo (ex.: Ctrl+↑/↓ e
/// Esc no Live Zoom). Falhas são ignoradas: o modo continua utilizável pelo
/// atalho principal.
pub fn register_temporary(list: &[(u32, Hotkey)]) {
    ensure_handler();
    unregister_temporary();
    for (id, h) in list {
        let Some(code) = keycode_of(h.key) else {
            continue;
        };
        let mut r: EventHotKeyRef = std::ptr::null_mut();
        let st = unsafe {
            RegisterEventHotKey(
                code,
                carbon_mods(h),
                EventHotKeyID {
                    signature: SIGNATURE,
                    id: *id,
                },
                GetApplicationEventTarget(),
                0,
                &mut r,
            )
        };
        if st == 0 {
            TEMPORARY.with(|v| v.borrow_mut().push(r));
        }
    }
}

pub fn unregister_temporary() {
    TEMPORARY.with(|v| {
        for r in v.borrow_mut().drain(..) {
            unsafe {
                UnregisterEventHotKey(r);
            }
        }
    });
}

pub fn unregister_all() {
    REGISTERED.with(|v| {
        for r in v.borrow_mut().drain(..) {
            unsafe {
                UnregisterEventHotKey(r);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn digits_and_letters_have_keycodes() {
        for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789".chars() {
            assert!(keycode_of(HotkeyKey::Char(c)).is_some(), "{c}");
        }
    }
}
