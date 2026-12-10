//! Gravação de tela em **MP4 (H.264)** com Media Foundation.
//!
//! Fluxo (num thread dedicado, para não travar a interface):
//!
//! ```text
//! BitBlt (ScreenGrabber, DIB persistente) ──► IMFSample (RGB32)
//!        ──► IMFSinkWriter ──(conversor de cor + encoder H.264 do sistema)──► .mp4
//! ```
//!
//! - Nenhum encoder foi escrito do zero: usamos o encoder H.264 do Windows
//!   (hardware quando disponível, via `MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS`).
//! - O ritmo é controlado por `thread::sleep` até o próximo quadro (sem espera
//!   ativa). Se a captura atrasar, o carimbo de tempo segue o relógio real.
//! - Só grava após ação explícita do usuário; um indicador visível fica na tela
//!   e o ícone da bandeja muda enquanto grava. Nada é enviado para a rede.

use super::capture::ScreenGrabber;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::HSTRING;

pub struct RecordingParams {
    pub rect: RECT,
    pub fps: u32,
    pub bitrate_kbps: u32,
    pub cursor: bool,
    pub path: PathBuf,
}

pub struct Recorder {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<Result<RecordingStats, String>>>,
    pub started: Instant,
}

#[derive(Debug, Clone)]
pub struct RecordingStats {
    pub path: PathBuf,
    pub frames: u64,
    pub duration: Duration,
    pub width: u32,
    pub height: u32,
}

impl Recorder {
    /// Inicia a gravação. `on_finish` é chamado no thread de gravação ao terminar.
    pub fn start(
        p: RecordingParams,
        on_finish: impl FnOnce(Result<RecordingStats, String>) + Send + 'static,
    ) -> Recorder {
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let thread = std::thread::Builder::new()
            .name("rustzoom-recorder".into())
            .spawn(move || {
                let r = record(&p, &stop2);
                on_finish(r.clone());
                r
            })
            .expect("thread de gravação");
        Recorder {
            stop,
            thread: Some(thread),
            started: Instant::now(),
        }
    }

    /// Pede para parar; o arquivo é finalizado de forma assíncrona.
    pub fn request_stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// Para e espera o término (usado ao encerrar o aplicativo).
    pub fn stop_and_wait(mut self) {
        self.request_stop();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }
}

fn e(ctx: &str) -> impl Fn(windows::core::Error) -> String + '_ {
    move |err| format!("{ctx}: {}", err.message())
}

fn record(p: &RecordingParams, stop: &AtomicBool) -> Result<RecordingStats, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let r = (|| {
            MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(e("MFStartup"))?;
            let r = encode(p, stop);
            let _ = MFShutdown();
            r
        })();
        CoUninitialize();
        r
    }
}

unsafe fn encode(p: &RecordingParams, stop: &AtomicBool) -> Result<RecordingStats, String> {
    unsafe {
        // H.264 exige dimensões pares.
        let w = ((p.rect.right - p.rect.left) & !1).max(2) as u32;
        let h = ((p.rect.bottom - p.rect.top) & !1).max(2) as u32;
        let fps = p.fps.clamp(1, 60);
        if let Some(dir) = p.path.parent() {
            std::fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
        }

        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 2).map_err(e("MFCreateAttributes"))?;
        let attrs = attrs.ok_or("atributos nulos")?;
        attrs
            .SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)
            .map_err(e("HW transforms"))?;

        let url = HSTRING::from(p.path.as_os_str());
        let writer = MFCreateSinkWriterFromURL(&url, None, &attrs)
            .map_err(e("MFCreateSinkWriterFromURL"))?;

        let frame_size = ((w as u64) << 32) | h as u64;
        let frame_rate = ((fps as u64) << 32) | 1;
        let aspect = (1u64 << 32) | 1;

        let out = MFCreateMediaType().map_err(e("MFCreateMediaType"))?;
        out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(e("out major"))?;
        out.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)
            .map_err(e("out subtype"))?;
        out.SetUINT32(&MF_MT_AVG_BITRATE, p.bitrate_kbps * 1000)
            .map_err(e("bitrate"))?;
        out.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
            .map_err(e("interlace"))?;
        out.SetUINT64(&MF_MT_FRAME_SIZE, frame_size)
            .map_err(e("frame size"))?;
        out.SetUINT64(&MF_MT_FRAME_RATE, frame_rate)
            .map_err(e("frame rate"))?;
        out.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, aspect)
            .map_err(e("aspect"))?;
        let stream = writer
            .AddStream(&out)
            .map_err(e("AddStream (encoder H.264 disponível?)"))?;

        let input = MFCreateMediaType().map_err(e("MFCreateMediaType"))?;
        input
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(e("in major"))?;
        input
            .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
            .map_err(e("in subtype"))?;
        input
            .SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
            .map_err(e("in interlace"))?;
        input
            .SetUINT64(&MF_MT_FRAME_SIZE, frame_size)
            .map_err(e("in size"))?;
        input
            .SetUINT64(&MF_MT_FRAME_RATE, frame_rate)
            .map_err(e("in rate"))?;
        input
            .SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, aspect)
            .map_err(e("in aspect"))?;
        // Stride positivo = imagem "top-down", que é como a DIB foi criada.
        input
            .SetUINT32(&MF_MT_DEFAULT_STRIDE, w * 4)
            .map_err(e("stride"))?;
        writer
            .SetInputMediaType(stream, &input, None)
            .map_err(e("SetInputMediaType"))?;
        writer.BeginWriting().map_err(e("BeginWriting"))?;

        let mut grabber = ScreenGrabber::new(w as i32, h as i32).map_err(e("ScreenGrabber"))?;
        let frame_bytes = (w * h * 4) as usize;
        let interval = Duration::from_nanos(1_000_000_000 / fps as u64);
        let start = Instant::now();
        let mut next = start;
        let mut frames: u64 = 0;
        let mut last_ts: i64 = -1;
        let frame_dur = 10_000_000 / fps as i64; // unidades de 100 ns

        while !stop.load(Ordering::SeqCst) {
            let now = Instant::now();
            if now < next {
                std::thread::sleep(next - now);
                continue;
            }
            let ts = (start.elapsed().as_nanos() / 100) as i64;
            let ts = if ts <= last_ts { last_ts + 1 } else { ts };
            let data = grabber
                .grab(p.rect.left, p.rect.top, p.cursor)
                .map_err(e("BitBlt"))?;

            let buffer =
                MFCreateMemoryBuffer(frame_bytes as u32).map_err(e("MFCreateMemoryBuffer"))?;
            let mut ptr: *mut u8 = std::ptr::null_mut();
            buffer.Lock(&mut ptr, None, None).map_err(e("Lock"))?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, frame_bytes);
            // Alfa da DIB vem 0; o H.264 ignora, mas mantemos o buffer coerente.
            buffer.Unlock().map_err(e("Unlock"))?;
            buffer
                .SetCurrentLength(frame_bytes as u32)
                .map_err(e("SetCurrentLength"))?;

            let sample = MFCreateSample().map_err(e("MFCreateSample"))?;
            sample.AddBuffer(&buffer).map_err(e("AddBuffer"))?;
            sample.SetSampleTime(ts).map_err(e("SetSampleTime"))?;
            sample
                .SetSampleDuration(frame_dur)
                .map_err(e("SetSampleDuration"))?;
            writer
                .WriteSample(stream, &sample)
                .map_err(e("WriteSample"))?;
            last_ts = ts;
            frames += 1;

            next += interval;
            let now = Instant::now();
            if next < now {
                // Atrasado (captura lenta): não acumula atraso.
                next = now;
            }
        }
        writer.Finalize().map_err(e("Finalize"))?;
        Ok(RecordingStats {
            path: p.path.clone(),
            frames,
            duration: start.elapsed(),
            width: w,
            height: h,
        })
    }
}
