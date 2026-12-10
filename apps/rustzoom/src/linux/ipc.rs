//! Controle da instância em execução por um socket Unix local
//! (`$XDG_RUNTIME_DIR/rustzoom.sock`, permissão 0600).
//!
//! Serve para:
//! - atalhos globais no **Wayland**: o usuário associa, nos atalhos do GNOME,
//!   KDE, Sway, Hyprland etc., o comando `rustzoom --action zoom`;
//! - scripts (`rustzoom --action snip`);
//! - impedir duas instâncias simultâneas.
//!
//! Protocolo: uma linha de texto com o nome do comando. Nada sai da máquina.

use rustzoom_core::actions::Action;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Action(Action),
    ShowTimer,
    Reload,
    Quit,
}

/// Nomes aceitos por `--action` (e exibidos em `--help`).
pub const NAMES: &[(&str, &str)] = &[
    ("zoom", "zoom estático (Ctrl+1)"),
    ("draw", "desenhar (Ctrl+2)"),
    ("timer", "temporizador (Ctrl+3)"),
    ("record", "gravar a tela / parar (Ctrl+5)"),
    ("record-region", "gravar uma região / parar (Ctrl+Shift+5)"),
    ("snip", "recortar região para o clipboard (Ctrl+6)"),
    ("snip-save", "recortar região e salvar PNG (Ctrl+Shift+6)"),
    ("show-timer", "mostrar o temporizador oculto"),
    ("reload", "recarregar settings.toml"),
    ("quit", "encerrar o RustZoom"),
];

pub fn parse(name: &str) -> Option<Command> {
    Some(match name.trim().to_ascii_lowercase().as_str() {
        "zoom" => Command::Action(Action::Zoom),
        "draw" => Command::Action(Action::Draw),
        "timer" => Command::Action(Action::Timer),
        "live-zoom" => Command::Action(Action::LiveZoom),
        "record" => Command::Action(Action::Record),
        "record-region" => Command::Action(Action::RecordRegion),
        "snip" => Command::Action(Action::Snip),
        "snip-save" => Command::Action(Action::SnipSave),
        "show-timer" => Command::ShowTimer,
        "reload" => Command::Reload,
        "quit" => Command::Quit,
        _ => return None,
    })
}

pub fn socket_path() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) {
        Some(d) if d.is_absolute() => d.join("rustzoom.sock"),
        _ => std::env::temp_dir().join(format!("rustzoom-{}.sock", unsafe { libc::getuid() })),
    }
}

/// Cliente: envia um comando à instância em execução.
pub fn send(name: &str) -> Result<(), String> {
    if parse(name).is_none() {
        return Err(format!("ação desconhecida: '{name}' (veja --help)"));
    }
    let path = socket_path();
    let mut s = UnixStream::connect(&path).map_err(|e| {
        format!(
            "o RustZoom não parece estar em execução ({}: {e})",
            path.display()
        )
    })?;
    writeln!(s, "{}", name.trim()).map_err(|e| e.to_string())
}

/// Servidor: cria o socket e trata cada conexão num thread próprio.
/// Falha se outra instância já estiver ouvindo.
pub const ALREADY_RUNNING: &str = "o RustZoom já está em execução";

pub fn listen(on_command: impl Fn(Command) + Send + 'static) -> Result<(), String> {
    let path = socket_path();
    if UnixStream::connect(&path).is_ok() {
        return Err(ALREADY_RUNNING.into());
    }
    let _ = std::fs::remove_file(&path); // socket órfão de uma execução anterior
    let listener = UnixListener::bind(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    std::thread::Builder::new()
        .name("rustzoom-ipc".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut line = String::new();
                // Uma conexão sem texto é a sondagem de outra instância.
                if BufReader::new(stream).read_line(&mut line).is_ok() && !line.trim().is_empty() {
                    match parse(&line) {
                        Some(c) => on_command(c),
                        None => rustzoom_core::log::warn(format!(
                            "ipc: comando desconhecido '{}'",
                            line.trim()
                        )),
                    }
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn cleanup() {
    let _ = std::fs::remove_file(socket_path());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_documented_name_parses() {
        for (n, _) in NAMES {
            assert!(parse(n).is_some(), "{n}");
        }
        assert_eq!(parse(" Zoom\n"), Some(Command::Action(Action::Zoom)));
        assert_eq!(parse("banana"), None);
    }
}
