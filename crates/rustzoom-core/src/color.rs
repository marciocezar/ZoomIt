//! Cores (RGBA não pré-multiplicado, 8 bits por canal) e a paleta padrão.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }
}

/// Cor nomeada da paleta. Os nomes são usados no arquivo de configuração.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NamedColor {
    pub name: &'static str,
    pub label_pt: &'static str,
    pub color: Color,
    /// Tecla de letra (compatível com o comportamento documentado do ZoomIt quando existir).
    pub letter: Option<char>,
    /// Tecla numérica alternativa (1..8) — extensão do RustZoom.
    pub digit: char,
}

/// Paleta inicial: vermelho, verde, azul, amarelo, laranja, rosa, branco, preto.
pub const PALETTE: [NamedColor; 8] = [
    NamedColor {
        name: "red",
        label_pt: "Vermelho",
        color: Color::rgb(230, 30, 30),
        letter: Some('r'),
        digit: '1',
    },
    NamedColor {
        name: "green",
        label_pt: "Verde",
        color: Color::rgb(20, 170, 40),
        letter: Some('g'),
        digit: '2',
    },
    NamedColor {
        name: "blue",
        label_pt: "Azul",
        color: Color::rgb(30, 90, 235),
        letter: Some('b'),
        digit: '3',
    },
    NamedColor {
        name: "yellow",
        label_pt: "Amarelo",
        color: Color::rgb(250, 215, 0),
        letter: Some('y'),
        digit: '4',
    },
    NamedColor {
        name: "orange",
        label_pt: "Laranja",
        color: Color::rgb(255, 130, 0),
        letter: Some('o'),
        digit: '5',
    },
    NamedColor {
        name: "pink",
        label_pt: "Rosa",
        color: Color::rgb(240, 80, 170),
        letter: Some('p'),
        digit: '6',
    },
    NamedColor {
        name: "white",
        label_pt: "Branco",
        color: Color::rgb(255, 255, 255),
        letter: None,
        digit: '7',
    },
    NamedColor {
        name: "black",
        label_pt: "Preto",
        color: Color::rgb(0, 0, 0),
        letter: None,
        digit: '8',
    },
];

/// Procura uma cor pelo nome (`"red"`) ou por hexadecimal (`"#RRGGBB"`).
pub fn parse_color(s: &str) -> Option<Color> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 6 {
            let v = u32::from_str_radix(hex, 16).ok()?;
            return Some(Color::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8));
        }
        return None;
    }
    PALETTE
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(s))
        .map(|c| c.color)
}

/// Cor associada a uma tecla de cor (letra ou dígito), se houver.
pub fn color_for_key(c: char) -> Option<Color> {
    let c = c.to_ascii_lowercase();
    PALETTE
        .iter()
        .find(|p| p.letter == Some(c) || p.digit == c)
        .map(|p| p.color)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_names_and_hex() {
        assert_eq!(parse_color("Red"), Some(PALETTE[0].color));
        assert_eq!(parse_color("#102030"), Some(Color::rgb(0x10, 0x20, 0x30)));
        assert_eq!(parse_color("#12"), None);
        assert_eq!(parse_color("purple"), None);
    }
    #[test]
    fn key_mapping() {
        assert_eq!(color_for_key('R'), Some(PALETTE[0].color));
        assert_eq!(color_for_key('7'), Some(Color::rgb(255, 255, 255)));
        assert_eq!(color_for_key('z'), None);
    }
}
