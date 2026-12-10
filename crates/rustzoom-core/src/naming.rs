//! Nomes automáticos de arquivos: `RustZoom_2026-12-10_14-03-05.png`.

/// Data/hora local já decomposta (fornecida pelo backend da plataforma,
/// que sabe consultar o fuso horário do sistema).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalDateTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// Monta o nome do arquivo. `prefix` normalmente é "RustZoom" ou "RustZoom_Rec".
pub fn timestamped_name(prefix: &str, t: LocalDateTime, ext: &str) -> String {
    format!(
        "{prefix}_{:04}-{:02}-{:02}_{:02}-{:02}-{:02}.{ext}",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    )
}

/// Se `candidate` já existir, acrescenta `_2`, `_3`, ... antes da extensão.
pub fn unique_path(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s.to_string(), format!(".{e}")),
        None => (name.to_string(), String::new()),
    };
    (2..)
        .map(|i| dir.join(format!("{stem}_{i}{ext}")))
        .find(|p| !p.exists())
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_format() {
        let t = LocalDateTime {
            year: 2026,
            month: 3,
            day: 9,
            hour: 7,
            minute: 5,
            second: 1,
        };
        assert_eq!(
            timestamped_name("RustZoom", t, "png"),
            "RustZoom_2026-03-09_07-05-01.png"
        );
    }

    #[test]
    fn unique_path_adds_suffix() {
        let dir = std::env::temp_dir().join(format!("rustzoom-naming-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p1 = unique_path(&dir, "a.png");
        assert_eq!(p1, dir.join("a.png"));
        std::fs::write(&p1, b"x").unwrap();
        assert_eq!(unique_path(&dir, "a.png"), dir.join("a_2.png"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
