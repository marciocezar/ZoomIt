//! Keysyms X11 usados pelo RustZoom: tradução para teclas do núcleo, para
//! caracteres de texto (Latin-1 e Unicode) e composição de teclas mortas
//! (acentos do português: ´ ` ^ ~ ¨ e ç).
//!
//! Valores de `X11/keysymdef.h`.

use rustzoom_core::hotkey::HotkeyKey;
use rustzoom_core::session::Key;

pub const XK_BACKSPACE: u32 = 0xff08;
pub const XK_TAB: u32 = 0xff09;
pub const XK_ISO_LEFT_TAB: u32 = 0xfe20;
pub const XK_RETURN: u32 = 0xff0d;
pub const XK_KP_ENTER: u32 = 0xff8d;
pub const XK_ESCAPE: u32 = 0xff1b;
pub const XK_LEFT: u32 = 0xff51;
pub const XK_UP: u32 = 0xff52;
pub const XK_RIGHT: u32 = 0xff53;
pub const XK_DOWN: u32 = 0xff54;
pub const XK_PRINT: u32 = 0xff61;
pub const XK_F1: u32 = 0xffbe;
pub const XK_SPACE: u32 = 0x0020;
pub const XK_NUM_LOCK: u32 = 0xff7f;
pub const XK_MODE_SWITCH: u32 = 0xff7e;
pub const XK_ISO_LEVEL3_SHIFT: u32 = 0xfe03;
pub const XK_ALT_L: u32 = 0xffe9;
pub const XK_ALT_R: u32 = 0xffea;
pub const XK_META_L: u32 = 0xffe7;
pub const XK_SUPER_L: u32 = 0xffeb;
pub const XK_SUPER_R: u32 = 0xffec;
const XK_KP_0: u32 = 0xffb0;
const XK_KP_9: u32 = 0xffb9;

pub const DEAD_GRAVE: u32 = 0xfe50;
pub const DEAD_ACUTE: u32 = 0xfe51;
pub const DEAD_CIRCUMFLEX: u32 = 0xfe52;
pub const DEAD_TILDE: u32 = 0xfe53;
pub const DEAD_DIAERESIS: u32 = 0xfe57;
pub const DEAD_CEDILLA: u32 = 0xfe5b;

/// Keysym da tecla principal de um atalho global (coluna sem Shift).
pub fn hotkey_keysym(k: HotkeyKey) -> u32 {
    match k {
        // Letras: keysym minúsculo; dígitos: o próprio ASCII.
        HotkeyKey::Char(c) => c.to_ascii_lowercase() as u32,
        HotkeyKey::F(n) => XK_F1 + (n as u32).saturating_sub(1),
        HotkeyKey::Space => XK_SPACE,
        HotkeyKey::Escape => XK_ESCAPE,
        HotkeyKey::Up => XK_UP,
        HotkeyKey::Down => XK_DOWN,
        HotkeyKey::Left => XK_LEFT,
        HotkeyKey::Right => XK_RIGHT,
        HotkeyKey::PrintScreen => XK_PRINT,
    }
}

/// Tecla do núcleo a partir do keysym **sem modificadores** (coluna 0).
pub fn to_key(ks: u32) -> Key {
    match ks {
        XK_ESCAPE => Key::Escape,
        XK_RETURN | XK_KP_ENTER => Key::Enter,
        XK_BACKSPACE => Key::Backspace,
        XK_SPACE => Key::Space,
        XK_TAB | XK_ISO_LEFT_TAB => Key::Tab,
        XK_UP => Key::Up,
        XK_DOWN => Key::Down,
        XK_LEFT => Key::Left,
        XK_RIGHT => Key::Right,
        XK_KP_0..=XK_KP_9 => Key::Char(char::from(b'0' + (ks - XK_KP_0) as u8)),
        _ => match keysym_to_char(ks) {
            Some(c) if c.is_ascii_alphanumeric() => Key::Char(c.to_ascii_lowercase()),
            _ => Key::Other,
        },
    }
}

/// Caractere imprimível de um keysym (Latin-1 direto ou faixa Unicode
/// `0x01000000 + U`). Teclas de função e mortas devolvem `None`.
pub fn keysym_to_char(ks: u32) -> Option<char> {
    match ks {
        0x20..=0x7e | 0xa0..=0xff => char::from_u32(ks),
        0x0100_0100..=0x0110_ffff => char::from_u32(ks - 0x0100_0000),
        XK_KP_0..=XK_KP_9 => Some(char::from(b'0' + (ks - XK_KP_0) as u8)),
        _ => None,
    }
}

pub fn is_dead(ks: u32) -> bool {
    (0xfe50..=0xfe8f).contains(&ks)
}

/// Caractere "solto" de uma tecla morta (ex.: `´` seguido de espaço).
pub fn dead_spacing(dead: u32) -> Option<char> {
    Some(match dead {
        DEAD_GRAVE => '`',
        DEAD_ACUTE => '´',
        DEAD_CIRCUMFLEX => '^',
        DEAD_TILDE => '~',
        DEAD_DIAERESIS => '¨',
        DEAD_CEDILLA => '¸',
        _ => return None,
    })
}

/// Combina tecla morta + letra (`´` + `a` = `á`). Inclui `´` + `c` = `ç`,
/// convenção do layout US-Internacional muito usada no Brasil.
pub fn compose(dead: u32, c: char) -> Option<char> {
    let (from, to): (&str, &str) = match dead {
        DEAD_ACUTE => ("aeiouycAEIOUYC", "áéíóúýçÁÉÍÓÚÝÇ"),
        DEAD_GRAVE => ("aeiouAEIOU", "àèìòùÀÈÌÒÙ"),
        DEAD_CIRCUMFLEX => ("aeiouAEIOU", "âêîôûÂÊÎÔÛ"),
        DEAD_TILDE => ("aonAON", "ãõñÃÕÑ"),
        DEAD_DIAERESIS => ("aeiouyAEIOU", "äëïöüÿÄËÏÖÜ"),
        DEAD_CEDILLA => ("cC", "çÇ"),
        _ => return None,
    };
    let i = from.chars().position(|x| x == c)?;
    to.chars().nth(i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_keysyms() {
        assert_eq!(hotkey_keysym(HotkeyKey::Char('1')), 0x31);
        assert_eq!(hotkey_keysym(HotkeyKey::Char('Z')), 0x7a);
        assert_eq!(hotkey_keysym(HotkeyKey::F(1)), 0xffbe);
        assert_eq!(hotkey_keysym(HotkeyKey::F(12)), 0xffc9);
        assert_eq!(hotkey_keysym(HotkeyKey::PrintScreen), 0xff61);
    }

    #[test]
    fn keys_for_session() {
        assert_eq!(to_key(0x72), Key::Char('r'));
        assert_eq!(to_key(0x52), Key::Char('r'));
        assert_eq!(to_key(0x35), Key::Char('5'));
        assert_eq!(to_key(XK_ESCAPE), Key::Escape);
        assert_eq!(to_key(XK_KP_ENTER), Key::Enter);
        assert_eq!(to_key(0xe7), Key::Other); // ç não é atalho de sessão
    }

    #[test]
    fn text_chars() {
        assert_eq!(keysym_to_char(0x41), Some('A'));
        assert_eq!(keysym_to_char(0xe7), Some('ç'));
        assert_eq!(keysym_to_char(0x0100_20ac), Some('€'));
        assert_eq!(keysym_to_char(XK_RETURN), None);
        assert_eq!(keysym_to_char(DEAD_ACUTE), None);
    }

    #[test]
    fn dead_keys_compose_portuguese() {
        assert!(is_dead(DEAD_TILDE));
        assert_eq!(compose(DEAD_TILDE, 'a'), Some('ã'));
        assert_eq!(compose(DEAD_ACUTE, 'E'), Some('É'));
        assert_eq!(compose(DEAD_ACUTE, 'c'), Some('ç'));
        assert_eq!(compose(DEAD_CIRCUMFLEX, 'o'), Some('ô'));
        assert_eq!(compose(DEAD_GRAVE, 'a'), Some('à'));
        assert_eq!(compose(DEAD_TILDE, 'x'), None);
        assert_eq!(dead_spacing(DEAD_TILDE), Some('~'));
    }
}
