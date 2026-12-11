//! Representação textual e parsing de atalhos globais.
//!
//! Formato usado no arquivo de configuração: modificadores e tecla separados
//! por `+`, sem diferenciar maiúsculas: `"Ctrl+1"`, `"Ctrl+Shift+5"`,
//! `"Alt+F9"`, `"Cmd+Shift+2"`.
//!
//! | Texto                       | Significado                          |
//! |-----------------------------|--------------------------------------|
//! | `Ctrl`, `Control`           | Control (Windows e macOS)            |
//! | `Shift`                     | Shift                                |
//! | `Alt`, `Option`, `Opt`      | Alt (Windows) / Option (macOS)       |
//! | `Win`, `Cmd`, `Command`, `Meta`, `Super` | Windows / Command       |
//!
//! A tradução para códigos de tecla nativos (virtual-key no Windows,
//! `kVK_*` no macOS) fica no backend de cada plataforma.

use crate::session::Mods;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HotkeyKey {
    /// `A`–`Z` ou `0`–`9` (sempre maiúscula).
    Char(char),
    /// F1–F24.
    F(u8),
    Space,
    Escape,
    Up,
    Down,
    Left,
    Right,
    PrintScreen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Hotkey {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
    pub key: HotkeyKey,
}

#[derive(Debug, PartialEq, Eq)]
pub enum HotkeyError {
    Empty,
    UnknownToken(String),
    MissingKey,
    MultipleKeys,
    /// Atalho global sem modificador roubaria a tecla de todos os programas.
    NoModifier,
}

impl fmt::Display for HotkeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HotkeyError::Empty => write!(f, "atalho vazio"),
            HotkeyError::UnknownToken(t) => write!(f, "parte desconhecida: '{t}'"),
            HotkeyError::MissingKey => write!(f, "falta a tecla principal"),
            HotkeyError::MultipleKeys => write!(f, "mais de uma tecla principal"),
            HotkeyError::NoModifier => write!(
                f,
                "use pelo menos um modificador (Ctrl, Alt, Shift, Win/Cmd)"
            ),
        }
    }
}

impl std::error::Error for HotkeyError {}

impl Hotkey {
    pub fn mods(&self) -> Mods {
        Mods {
            ctrl: self.ctrl,
            shift: self.shift,
            alt: self.alt,
            meta: self.meta,
        }
    }

    /// Faz o parsing de `"Ctrl+Shift+5"`. Uma string vazia ou `"none"` significa "desativado".
    pub fn parse(s: &str) -> Result<Hotkey, HotkeyError> {
        let s = s.trim();
        if s.is_empty() {
            return Err(HotkeyError::Empty);
        }
        let (mut ctrl, mut shift, mut alt, mut meta) = (false, false, false, false);
        let mut key = None;
        for raw in s.split('+') {
            let t = raw.trim();
            let lower = t.to_ascii_lowercase();
            match lower.as_str() {
                "ctrl" | "control" => ctrl = true,
                "shift" => shift = true,
                "alt" | "option" | "opt" => alt = true,
                "win" | "cmd" | "command" | "meta" | "super" => meta = true,
                _ => {
                    let k = parse_key(&lower)
                        .ok_or_else(|| HotkeyError::UnknownToken(t.to_string()))?;
                    if key.replace(k).is_some() {
                        return Err(HotkeyError::MultipleKeys);
                    }
                }
            }
        }
        let key = key.ok_or(HotkeyError::MissingKey)?;
        if !(ctrl || shift || alt || meta) {
            return Err(HotkeyError::NoModifier);
        }
        Ok(Hotkey {
            ctrl,
            shift,
            alt,
            meta,
            key,
        })
    }

    /// Texto para exibição. `mac` usa os nomes do macOS (Option/Cmd).
    pub fn display(&self, mac: bool) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.ctrl {
            parts.push("Ctrl".into());
        }
        if self.alt {
            parts.push(if mac { "Option" } else { "Alt" }.into());
        }
        if self.shift {
            parts.push("Shift".into());
        }
        if self.meta {
            parts.push(if mac { "Cmd" } else { "Win" }.into());
        }
        parts.push(key_name(self.key));
        parts.join("+")
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display(cfg!(target_os = "macos")))
    }
}

fn parse_key(lower: &str) -> Option<HotkeyKey> {
    let mut chars = lower.chars();
    if let (Some(c), None) = (chars.next(), chars.clone().next()) {
        if c.is_ascii_alphanumeric() {
            return Some(HotkeyKey::Char(c.to_ascii_uppercase()));
        }
    }
    if let Some(n) = lower.strip_prefix('f') {
        if let Ok(n) = n.parse::<u8>() {
            if (1..=24).contains(&n) {
                return Some(HotkeyKey::F(n));
            }
        }
    }
    Some(match lower {
        "space" => HotkeyKey::Space,
        "esc" | "escape" => HotkeyKey::Escape,
        "up" => HotkeyKey::Up,
        "down" => HotkeyKey::Down,
        "left" => HotkeyKey::Left,
        "right" => HotkeyKey::Right,
        "printscreen" | "prtsc" | "print" => HotkeyKey::PrintScreen,
        _ => return None,
    })
}

fn key_name(k: HotkeyKey) -> String {
    match k {
        HotkeyKey::Char(c) => c.to_string(),
        HotkeyKey::F(n) => format!("F{n}"),
        HotkeyKey::Space => "Space".into(),
        HotkeyKey::Escape => "Esc".into(),
        HotkeyKey::Up => "Up".into(),
        HotkeyKey::Down => "Down".into(),
        HotkeyKey::Left => "Left".into(),
        HotkeyKey::Right => "Right".into(),
        HotkeyKey::PrintScreen => "PrintScreen".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_simple_and_compound() {
        let h = Hotkey::parse("Ctrl+1").unwrap();
        assert!(h.ctrl && !h.shift && !h.alt && !h.meta);
        assert_eq!(h.key, HotkeyKey::Char('1'));
        let h = Hotkey::parse(" ctrl + SHIFT + f12 ").unwrap();
        assert!(h.ctrl && h.shift);
        assert_eq!(h.key, HotkeyKey::F(12));
        let h = Hotkey::parse("Cmd+Option+z").unwrap();
        assert!(h.meta && h.alt);
        assert_eq!(h.key, HotkeyKey::Char('Z'));
    }

    #[test]
    fn errors() {
        assert_eq!(Hotkey::parse(""), Err(HotkeyError::Empty));
        assert_eq!(Hotkey::parse("Ctrl+Shift"), Err(HotkeyError::MissingKey));
        assert_eq!(Hotkey::parse("Ctrl+A+B"), Err(HotkeyError::MultipleKeys));
        assert_eq!(Hotkey::parse("A"), Err(HotkeyError::NoModifier));
        assert!(matches!(
            Hotkey::parse("Ctrl+Banana"),
            Err(HotkeyError::UnknownToken(_))
        ));
        assert!(matches!(
            Hotkey::parse("Ctrl+F25"),
            Err(HotkeyError::UnknownToken(_))
        ));
    }

    #[test]
    fn display_roundtrip() {
        for s in [
            "Ctrl+1",
            "Ctrl+Alt+Shift+Win+F5",
            "Ctrl+Shift+Space",
            "Alt+PrintScreen",
        ] {
            let h = Hotkey::parse(s).unwrap();
            assert_eq!(h.display(false), s);
            assert_eq!(Hotkey::parse(&h.display(true)).unwrap(), h);
        }
        assert_eq!(
            Hotkey::parse("Ctrl+Alt+Win+1").unwrap().display(true),
            "Ctrl+Option+Cmd+1"
        );
    }
}
