//! Área de transferência no Linux (imagem PNG).
//!
//! Usa `arboard` (X11 puro via x11rb; Wayland via `wlr-data-control`, com
//! recuo para o X11/XWayland). No X11 a imagem só fica disponível enquanto o
//! dono da seleção existir, por isso o `Clipboard` vive junto com o app.
//! Se o `arboard` falhar, tenta `wl-copy` (Wayland) ou `xclip` (X11).

use rustzoom_render::{Image, encode_png};
use std::io::Write;
use std::process::{Command, Stdio};

#[derive(Default)]
pub struct Clip {
    inner: Option<arboard::Clipboard>,
}

impl Clip {
    pub fn copy_png(&mut self, img: &Image) -> Result<(), String> {
        let first = self.copy_arboard(img);
        match first {
            Ok(()) => Ok(()),
            Err(e) => {
                rustzoom_core::log::warn(format!("arboard: {e}; tentando wl-copy/xclip"));
                copy_with_tool(img).map_err(|e2| format!("{e}; {e2}"))
            }
        }
    }

    fn copy_arboard(&mut self, img: &Image) -> Result<(), String> {
        if self.inner.is_none() {
            self.inner = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
        }
        let cb = self.inner.as_mut().expect("criado acima");
        let mut rgba = img.bgra.clone();
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        cb.set_image(arboard::ImageData {
            width: img.width as usize,
            height: img.height as usize,
            bytes: rgba.into(),
        })
        .map_err(|e| e.to_string())
    }
}

fn copy_with_tool(img: &Image) -> Result<(), String> {
    let png = encode_png(img).map_err(|e| e.to_string())?;
    let wayland = super::x11::session_is_wayland();
    let tools: &[(&str, &[&str])] = if wayland {
        &[
            ("wl-copy", &["--type", "image/png"]),
            (
                "xclip",
                &["-selection", "clipboard", "-t", "image/png", "-i"],
            ),
        ]
    } else {
        &[(
            "xclip",
            &["-selection", "clipboard", "-t", "image/png", "-i"],
        )]
    };
    let mut last = String::from("nenhuma ferramenta de clipboard encontrada");
    for (cmd, args) in tools {
        match Command::new(cmd)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(mut child) => {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(&png);
                }
                // xclip/wl-copy continuam em segundo plano servindo a seleção.
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                return Ok(());
            }
            Err(e) => last = format!("{cmd}: {e}"),
        }
    }
    Err(last)
}
