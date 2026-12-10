//! Log local mínimo (sem dependências): uma linha por evento em
//! `<diretório de configuração>/rustzoom.log`. Nada é enviado para a rede.
//!
//! O arquivo é truncado quando passa de 1 MiB para não crescer sem limite.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

static LOG_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);
const MAX_BYTES: u64 = 1024 * 1024;

/// Define o arquivo de log. Sem chamar `init`, as mensagens vão só para stderr.
pub fn init(path: PathBuf) {
    if let Ok(meta) = std::fs::metadata(&path) {
        if meta.len() > MAX_BYTES {
            let _ = std::fs::remove_file(&path);
        }
    }
    *LOG_PATH.lock().unwrap() = Some(path);
}

pub fn info(msg: impl AsRef<str>) {
    write("INFO", msg.as_ref());
}

pub fn warn(msg: impl AsRef<str>) {
    write("WARN", msg.as_ref());
}

pub fn error(msg: impl AsRef<str>) {
    write("ERROR", msg.as_ref());
}

fn write(level: &str, msg: &str) {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let line = format!("{ts} [{level}] {msg}\n");
    if cfg!(debug_assertions) {
        eprint!("{line}");
    }
    let guard = LOG_PATH.lock().unwrap();
    if let Some(p) = guard.as_ref() {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)
        {
            let _ = f.write_all(line.as_bytes());
        }
    }
}
