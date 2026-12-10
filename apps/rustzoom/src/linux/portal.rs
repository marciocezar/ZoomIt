//! D-Bus da sessão (via `zbus`, Rust puro):
//! - captura de tela pelo portal `org.freedesktop.portal.Screenshot`
//!   (Wayland, onde o XWayland não enxerga as janelas nativas);
//! - notificações `org.freedesktop.Notifications` (avisos e erros).

use rustzoom_render::Image;
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Duration;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

/// Envia uma notificação de área de trabalho (sem bloquear o chamador).
pub fn notify(summary: &str, body: &str) {
    let (summary, body) = (summary.to_string(), body.to_string());
    let _ = std::thread::Builder::new()
        .name("rustzoom-notify".into())
        .spawn(move || {
            let r = Connection::session().and_then(|c| {
                let hints: HashMap<&str, Value> = HashMap::new();
                c.call_method(
                    Some("org.freedesktop.Notifications"),
                    "/org/freedesktop/Notifications",
                    Some("org.freedesktop.Notifications"),
                    "Notify",
                    &(
                        "RustZoom",
                        0u32,
                        "zoom-in",
                        summary.as_str(),
                        body.as_str(),
                        Vec::<&str>::new(),
                        hints,
                        8000i32,
                    ),
                )
                .map(|_| ())
            });
            if let Err(e) = r {
                eprintln!("RustZoom: {summary}: {body} (notificação indisponível: {e})");
            }
        });
}

/// Captura a área de trabalho inteira pelo portal (PNG decodificado para
/// BGRA). O arquivo temporário criado pelo portal é removido em seguida.
pub fn screenshot() -> Result<Image, String> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("rustzoom-portal".into())
        .spawn(move || {
            let _ = tx.send(screenshot_blocking());
        })
        .map_err(|e| e.to_string())?;
    // A primeira vez o ambiente pode pedir permissão ao usuário.
    rx.recv_timeout(Duration::from_secs(30))
        .map_err(|_| "o portal de captura não respondeu em 30 s".to_string())?
}

fn screenshot_blocking() -> Result<Image, String> {
    let e = |e: zbus::Error| format!("portal Screenshot: {e}");
    let conn = Connection::session().map_err(e)?;
    let token = format!("rustzoom{}", std::process::id());
    let sender = conn
        .unique_name()
        .map(|n| n.as_str().trim_start_matches(':').replace('.', "_"))
        .ok_or("conexão D-Bus sem nome único")?;
    let path = format!("/org/freedesktop/portal/desktop/request/{sender}/{token}");
    // Assina o sinal Response antes de chamar, para não perdê-lo.
    let request = Proxy::new(
        &conn,
        "org.freedesktop.portal.Desktop",
        path.as_str(),
        "org.freedesktop.portal.Request",
    )
    .map_err(e)?;
    let mut responses = request.receive_signal("Response").map_err(e)?;
    let mut opts: HashMap<&str, Value> = HashMap::new();
    opts.insert("handle_token", Value::from(token.as_str()));
    opts.insert("interactive", Value::from(false));
    opts.insert("modal", Value::from(false));
    conn.call_method(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.portal.Screenshot"),
        "Screenshot",
        &("", opts),
    )
    .map_err(e)?;
    let msg = responses.next().ok_or("portal Screenshot: sem resposta")?;
    let (code, results): (u32, HashMap<String, OwnedValue>) =
        msg.body().deserialize().map_err(e)?;
    if code != 0 {
        return Err(if code == 1 {
            "captura cancelada ou negada no portal".into()
        } else {
            format!("portal Screenshot falhou (código {code})")
        });
    }
    let uri: String = results
        .get("uri")
        .and_then(|v| String::try_from(v.clone()).ok())
        .ok_or("portal Screenshot: resposta sem 'uri'")?;
    let file = uri_to_path(&uri).ok_or_else(|| format!("URI inesperada do portal: {uri}"))?;
    let data = std::fs::read(&file).map_err(|err| format!("{}: {err}", file.display()))?;
    let _ = std::fs::remove_file(&file);
    decode_png_bgra(&data)
}

/// `file:///home/x/Imagens/Captura%20de%20tela.png` → caminho.
fn uri_to_path(uri: &str) -> Option<std::path::PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?, 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    use std::os::unix::ffi::OsStringExt;
    Some(std::ffi::OsString::from_vec(out).into())
}

/// Decodifica um PNG (RGB/RGBA, 8 bits) para BGRA opaco.
pub fn decode_png_bgra(data: &[u8]) -> Result<Image, String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(data));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| format!("PNG: {e}"))?;
    let mut buf = vec![0u8; reader.output_buffer_size().ok_or("PNG grande demais")?];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("PNG: {e}"))?;
    let (w, h) = (info.width, info.height);
    let src = &buf[..info.buffer_size()];
    let ch = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        png::ColorType::Indexed => return Err("PNG indexado não expandido".into()),
    };
    let mut bgra = Vec::with_capacity(w as usize * h as usize * 4);
    for px in src.chunks_exact(ch) {
        let (r, g, b) = match ch {
            1 | 2 => (px[0], px[0], px[0]),
            _ => (px[0], px[1], px[2]),
        };
        bgra.extend_from_slice(&[b, g, r, 255]);
    }
    Ok(Image {
        width: w,
        height: h,
        bgra,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_uri_is_decoded() {
        assert_eq!(
            uri_to_path("file:///tmp/Captura%20de%20tela.png").unwrap(),
            std::path::PathBuf::from("/tmp/Captura de tela.png")
        );
        assert!(uri_to_path("https://x").is_none());
    }

    #[test]
    fn png_roundtrip_keeps_red() {
        let img = Image {
            width: 1,
            height: 1,
            bgra: vec![0, 0, 255, 255],
        };
        let png = rustzoom_render::encode_png(&img).unwrap();
        assert_eq!(decode_png_bgra(&png).unwrap().bgra, vec![0, 0, 255, 255]);
    }
}
