//! Gravação de tela em **MP4 (H.264)** no Linux com o `ffmpeg` do sistema
//! (`-f x11grab`). Nenhum encoder é embutido: o RustZoom só monta a linha de
//! comando, acompanha o processo e o encerra com `q` (o ffmpeg finaliza o
//! arquivo corretamente).
//!
//! Limitações: exige `ffmpeg` com `libx264` instalado e uma sessão **X11**
//! (no Wayland o `x11grab` só enxerga janelas do XWayland; a gravação via
//! portal ScreenCast/PipeWire está planejada). Sem áudio, como no Windows.

use super::x11::MonRect;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub struct RecordingParams {
    pub display: String,
    pub rect: MonRect,
    pub fps: u32,
    pub bitrate_kbps: u32,
    pub cursor: bool,
    pub path: PathBuf,
}

pub struct Recorder {
    child: Child,
    pub path: PathBuf,
    pub started: Instant,
}

/// H.264 com yuv420p exige largura e altura pares.
fn even(v: u32) -> u32 {
    (v & !1).max(2)
}

pub fn ffmpeg_args(p: &RecordingParams) -> Vec<String> {
    let (w, h) = (even(p.rect.w), even(p.rect.h));
    vec![
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-y".into(),
        "-f".into(),
        "x11grab".into(),
        "-framerate".into(),
        p.fps.clamp(1, 120).to_string(),
        "-video_size".into(),
        format!("{w}x{h}"),
        "-draw_mouse".into(),
        if p.cursor { "1" } else { "0" }.into(),
        "-i".into(),
        format!("{}+{},{}", p.display, p.rect.x, p.rect.y),
        "-c:v".into(),
        "libx264".into(),
        "-preset".into(),
        "veryfast".into(),
        "-pix_fmt".into(),
        "yuv420p".into(),
        "-b:v".into(),
        format!("{}k", p.bitrate_kbps.max(100)),
        "-movflags".into(),
        "+faststart".into(),
        p.path.display().to_string(),
    ]
}

impl Recorder {
    pub fn start(p: RecordingParams) -> Result<Recorder, String> {
        if let Some(dir) = p.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        // stdin fica aberto: é o canal de controle ("q" encerra a gravação).
        let args = ffmpeg_args(&p);
        let child = Command::new("ffmpeg")
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    "ffmpeg não encontrado. Instale-o (ex.: sudo apt install ffmpeg) para gravar a tela."
                        .to_string()
                } else {
                    format!("ffmpeg: {e}")
                }
            })?;
        Ok(Recorder {
            child,
            path: p.path,
            started: Instant::now(),
        })
    }

    /// O ffmpeg terminou sozinho (erro)? Devolve a mensagem.
    pub fn failed(&mut self) -> Option<String> {
        match self.child.try_wait() {
            Ok(Some(st)) => Some(format!("ffmpeg encerrou ({st}): {}", self.stderr())),
            _ => None,
        }
    }

    fn stderr(&mut self) -> String {
        let mut s = String::new();
        if let Some(mut e) = self.child.stderr.take() {
            let _ = e.read_to_string(&mut s);
        }
        s.trim().lines().last().unwrap_or("").to_string()
    }

    /// Para a gravação num thread (o ffmpeg pode levar alguns segundos para
    /// finalizar o MP4) e chama `done` com o resultado.
    pub fn stop(mut self, done: impl FnOnce(Result<String, String>) + Send + 'static) {
        std::thread::spawn(move || {
            if let Some(mut stdin) = self.child.stdin.take() {
                let _ = stdin.write_all(b"q\n");
            }
            let deadline = Instant::now() + Duration::from_secs(10);
            let status = loop {
                match self.child.try_wait() {
                    Ok(Some(st)) => break Some(st),
                    Ok(None) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(50))
                    }
                    _ => {
                        let _ = self.child.kill();
                        break self.child.wait().ok();
                    }
                }
            };
            let secs = self.started.elapsed().as_secs();
            let r = match status {
                Some(st) if st.success() && self.path.exists() => Ok(format!(
                    "{} ({}:{:02})",
                    self.path.display(),
                    secs / 60,
                    secs % 60
                )),
                _ => Err(format!("a gravação falhou: {}", self.stderr())),
            };
            done(r);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffmpeg_command_line() {
        let p = RecordingParams {
            display: ":0".into(),
            rect: MonRect {
                x: 1920,
                y: 10,
                w: 801,
                h: 601,
            },
            fps: 30,
            bitrate_kbps: 8000,
            cursor: true,
            path: PathBuf::from("/tmp/a.mp4"),
        };
        let a = ffmpeg_args(&p).join(" ");
        assert!(a.contains("-f x11grab"));
        assert!(a.contains("-video_size 800x600"), "{a}");
        assert!(a.contains("-i :0+1920,10"));
        assert!(a.contains("-b:v 8000k"));
        assert!(a.ends_with("/tmp/a.mp4"));
    }
}
