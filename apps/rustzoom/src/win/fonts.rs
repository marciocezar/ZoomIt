//! Resolve o nome de uma família de fonte ("Segoe UI") para o arquivo no
//! disco, consultando o registro de fontes do Windows:
//! - `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts` (todas as contas)
//! - `HKCU\...\Fonts` (fontes instaladas só para o usuário, caminho absoluto)
//!
//! Os valores têm a forma `"Segoe UI (TrueType)" = "segoeui.ttf"`.

use super::util::wide;
use rustzoom_render::FontHandle;
use std::path::PathBuf;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegEnumValueW,
    RegOpenKeyExW,
};
use windows::core::{PCWSTR, PWSTR};

const FONTS_KEY: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts";

fn fonts_dir() -> PathBuf {
    std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Windows"))
        .join("Fonts")
}

fn enum_fonts(root: HKEY) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let key = wide(FONTS_KEY);
    unsafe {
        let mut h = HKEY::default();
        if RegOpenKeyExW(root, PCWSTR(key.as_ptr()), Some(0), KEY_READ, &mut h).is_err() {
            return out;
        }
        let mut i = 0;
        loop {
            let mut name = vec![0u16; 512];
            let mut name_len = name.len() as u32;
            let mut data = vec![0u8; 2048];
            let mut data_len = data.len() as u32;
            let r = RegEnumValueW(
                h,
                i,
                Some(PWSTR(name.as_mut_ptr())),
                &mut name_len,
                None,
                None,
                Some(data.as_mut_ptr()),
                Some(&mut data_len),
            );
            if r.is_err() {
                break;
            }
            let n = String::from_utf16_lossy(&name[..name_len as usize]);
            let words: Vec<u16> = data[..data_len as usize]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let v = String::from_utf16_lossy(&words)
                .trim_end_matches('\0')
                .to_string();
            out.push((n, v));
            i += 1;
        }
        let _ = RegCloseKey(h);
    }
    out
}

/// Caminho do arquivo da família pedida (estilo regular), se existir.
pub fn resolve_family(family: &str) -> Option<PathBuf> {
    let fam = family.trim().to_lowercase();
    if fam.is_empty() {
        return None;
    }
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for (name, file) in enum_fonts(root) {
            // "Cambria & Cambria Math (TrueType)" -> ["cambria", "cambria math"]
            let base = name
                .rsplit_once(" (")
                .map(|(a, _)| a)
                .unwrap_or(&name)
                .to_lowercase();
            if base.split(" & ").any(|part| part.trim() == fam) {
                let p = PathBuf::from(&file);
                let p = if p.is_absolute() {
                    p
                } else {
                    fonts_dir().join(p)
                };
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Carrega a fonte das preferências: arquivo explícito > família > padrão do sistema.
pub fn load_font(font_file: &str, family: &str) -> Option<FontHandle> {
    if !font_file.trim().is_empty() {
        match FontHandle::load(std::path::Path::new(font_file.trim())) {
            Ok(f) => return Some(f),
            Err(e) => rustzoom_core::log::warn(format!("fonte '{font_file}' não carregada: {e}")),
        }
    }
    if let Some(p) = resolve_family(family) {
        match FontHandle::load(&p) {
            Ok(f) => return Some(f),
            Err(e) => {
                rustzoom_core::log::warn(format!("fonte '{}' não carregada: {e}", p.display()))
            }
        }
    }
    rustzoom_render::text::default_system_font()
}
