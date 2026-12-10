//! Ferramenta de verificação: extrai um quadro de um MP4 (via Media Foundation
//! SourceReader) e salva como PNG. Usada nos testes para conferir se as
//! gravações estão legíveis e na orientação correta.
//!
//! Uso: `cargo run -p rustzoom --example mp4_frame -- <video.mp4> <saida.png> [segundos]`

#[cfg(windows)]
fn main() -> Result<(), String> {
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::core::HSTRING;

    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        return Err("uso: mp4_frame <video.mp4> <saida.png> [segundos]".into());
    }
    let secs: f64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let e = |c: &'static str| move |err: windows::core::Error| format!("{c}: {}", err.message());
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(e("MFStartup"))?;
        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 1).map_err(e("attrs"))?;
        let attrs = attrs.unwrap();
        attrs
            .SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
            .map_err(e("video processing"))?;
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(args[1].as_str()), &attrs)
            .map_err(e("open"))?;
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let t = MFCreateMediaType().map_err(e("type"))?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(e("major"))?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
            .map_err(e("subtype"))?;
        reader
            .SetCurrentMediaType(stream, None, &t)
            .map_err(e("SetCurrentMediaType"))?;
        let cur = reader
            .GetCurrentMediaType(stream)
            .map_err(e("GetCurrentMediaType"))?;
        let size = cur.GetUINT64(&MF_MT_FRAME_SIZE).map_err(e("size"))?;
        let (w, h) = ((size >> 32) as u32, (size & 0xFFFF_FFFF) as u32);
        let stride = cur
            .GetUINT32(&MF_MT_DEFAULT_STRIDE)
            .map(|s| s as i32)
            .unwrap_or((w * 4) as i32);

        // Lê quadros em sequência até o instante pedido (sem seek, mais simples).
        let target = (secs * 10_000_000.0) as i64;
        let mut flags = 0u32;
        let mut ts = 0i64;
        let mut sample: Option<IMFSample> = None;
        for _ in 0..10_000 {
            let mut s: Option<IMFSample> = None;
            reader
                .ReadSample(
                    stream,
                    0,
                    None,
                    Some(&mut flags),
                    Some(&mut ts),
                    Some(&mut s),
                )
                .map_err(e("ReadSample"))?;
            if s.is_some() {
                sample = s;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0
                || (sample.is_some() && ts >= target)
            {
                break;
            }
        }
        let sample = sample.ok_or("nenhum quadro decodificado")?;
        let buf = sample.ConvertToContiguousBuffer().map_err(e("buffer"))?;
        let mut p: *mut u8 = std::ptr::null_mut();
        let mut len = 0u32;
        buf.Lock(&mut p, None, Some(&mut len)).map_err(e("lock"))?;
        let data = std::slice::from_raw_parts(p, len as usize);
        let mut bgra = Vec::with_capacity((w * h * 4) as usize);
        for row in 0..h as i32 {
            let src_row = if stride < 0 { h as i32 - 1 - row } else { row };
            let off = (src_row * stride.abs()) as usize;
            bgra.extend_from_slice(&data[off..off + (w * 4) as usize]);
        }
        buf.Unlock().ok();
        let mut img = rustzoom_render::Image {
            width: w,
            height: h,
            bgra,
        };
        img.force_opaque();
        std::fs::write(
            &args[2],
            rustzoom_render::encode_png(&img).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        println!(
            "quadro em {:.2}s: {}x{} (stride {}) -> {}",
            ts as f64 / 1e7,
            w,
            h,
            stride,
            args[2]
        );
        let _ = MFShutdown();
    }
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("somente Windows");
}
