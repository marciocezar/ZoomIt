//! Layout de pixels de um visual X11 e conversão de/para o BGRA do
//! `rustzoom-render`.
//!
//! No caso comum (Xorg/XWayland em x86_64 ou aarch64) o visual raiz é
//! TrueColor de profundidade 24, `ZPixmap` usa 32 bits por pixel, as máscaras
//! são `R=0xFF0000, G=0x00FF00, B=0x0000FF` e a ordem de bytes da imagem é
//! LSBFirst. Cada pixel é o inteiro `0x00RRGGBB` gravado em little-endian, ou
//! seja, os bytes em memória são **B, G, R, X** — exatamente o BGRA do
//! renderizador (o 4.º byte é ignorado pelo servidor). Nesse caso nenhum
//! byte é copiado nem trocado.
//!
//! Qualquer outro layout de 32 bpp (servidor big-endian, máscaras RGB
//! invertidas, VNC exótico) é convertido aqui — é a mesma classe de bug que
//! deixou o zoom azul no macOS (buffer ARGB lido como BGRA), por isso há
//! testes com um pixel vermelho para cada variante.

use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelLayout {
    /// Bits por pixel do formato `ZPixmap` para a profundidade do visual.
    pub bits_per_pixel: u8,
    /// Alinhamento de cada linha, em bits.
    pub scanline_pad: u8,
    pub red_mask: u32,
    pub green_mask: u32,
    pub blue_mask: u32,
    /// `image_byte_order` do servidor é MSBFirst (big-endian).
    pub msb_first: bool,
}

impl PixelLayout {
    /// Layout de um Xorg/XWayland típico (BGRX em memória).
    #[cfg_attr(not(test), allow(dead_code))]
    pub const BGRX: PixelLayout = PixelLayout {
        bits_per_pixel: 32,
        scanline_pad: 32,
        red_mask: 0x00FF_0000,
        green_mask: 0x0000_FF00,
        blue_mask: 0x0000_00FF,
        msb_first: false,
    };

    /// Os bytes do servidor já são BGRA/BGRX (sem conversão).
    pub fn is_native_bgrx(&self) -> bool {
        self.bits_per_pixel == 32
            && self.red_mask == 0x00FF_0000
            && self.green_mask == 0x0000_FF00
            && self.blue_mask == 0x0000_00FF
            && !self.msb_first
    }

    /// Índice, dentro dos 4 bytes do pixel no servidor, do byte de cada canal
    /// `[b, g, r]`. `None` se o layout não for suportado.
    fn byte_offsets(&self) -> Option<[usize; 3]> {
        if self.bits_per_pixel != 32 {
            return None;
        }
        let off = |mask: u32| -> Option<usize> {
            let shift = mask.trailing_zeros();
            if mask >> shift != 0xFF || shift % 8 != 0 {
                return None;
            }
            let lsb_index = (shift / 8) as usize;
            Some(if self.msb_first {
                3 - lsb_index
            } else {
                lsb_index
            })
        };
        Some([
            off(self.blue_mask)?,
            off(self.green_mask)?,
            off(self.red_mask)?,
        ])
    }

    pub fn is_supported(&self) -> bool {
        self.byte_offsets().is_some()
    }

    /// Descrição curta para o log.
    pub fn describe(&self) -> String {
        format!(
            "{} bpp, R={:#08x} G={:#08x} B={:#08x}, {}{}",
            self.bits_per_pixel,
            self.red_mask,
            self.green_mask,
            self.blue_mask,
            if self.msb_first {
                "MSBFirst"
            } else {
                "LSBFirst"
            },
            if self.is_native_bgrx() {
                " (BGRX nativo)"
            } else {
                " (convertido)"
            }
        )
    }

    /// Bytes de uma linha no servidor (com o preenchimento de `scanline_pad`).
    pub fn stride(&self, width: u32) -> usize {
        let bits = width as usize * self.bits_per_pixel as usize;
        let pad = self.scanline_pad.max(8) as usize;
        bits.div_ceil(pad) * pad / 8
    }

    /// Converte uma imagem `ZPixmap` do servidor (`width` x `height`) para
    /// BGRA opaco, linhas contíguas (`stride = width*4`).
    pub fn server_to_bgra(&self, src: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
        let [ob, og, or] = self
            .byte_offsets()
            .ok_or_else(|| format!("formato de pixel X11 não suportado: {}", self.describe()))?;
        let (w, h) = (width as usize, height as usize);
        let stride = self.stride(width);
        if src.len() < stride * h {
            return Err(format!(
                "imagem X11 curta: {} bytes, esperado {}",
                src.len(),
                stride * h
            ));
        }
        let mut out = vec![0u8; w * h * 4];
        if self.is_native_bgrx() && stride == w * 4 {
            out.copy_from_slice(&src[..w * h * 4]);
            for px in out.chunks_exact_mut(4) {
                px[3] = 255;
            }
            return Ok(out);
        }
        for y in 0..h {
            let row = &src[y * stride..y * stride + w * 4];
            let dst = &mut out[y * w * 4..(y + 1) * w * 4];
            for (s, d) in row.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
                d[0] = s[ob];
                d[1] = s[og];
                d[2] = s[or];
                d[3] = 255;
            }
        }
        Ok(out)
    }

    /// Converte BGRA (linhas contíguas) para o layout do servidor. No caso
    /// nativo devolve o próprio buffer, sem cópia.
    pub fn bgra_to_server<'a>(&self, bgra: &'a [u8], width: u32) -> Result<Cow<'a, [u8]>, String> {
        let stride = self.stride(width);
        let w = width as usize;
        if self.is_native_bgrx() && stride == w * 4 {
            return Ok(Cow::Borrowed(bgra));
        }
        let [ob, og, or] = self
            .byte_offsets()
            .ok_or_else(|| format!("formato de pixel X11 não suportado: {}", self.describe()))?;
        let h = if w == 0 { 0 } else { bgra.len() / (w * 4) };
        let mut out = vec![0u8; stride * h];
        for y in 0..h {
            let src = &bgra[y * w * 4..(y + 1) * w * 4];
            let dst = &mut out[y * stride..y * stride + w * 4];
            for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
                d[ob] = s[0];
                d[og] = s[1];
                d[or] = s[2];
            }
        }
        Ok(Cow::Owned(out))
    }
}

/// Redimensiona BGRA por média de área (usado quando a captura do portal
/// Wayland vem numa escala diferente da do XWayland).
pub fn resize_bgra(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let (sw, sh, dw, dh) = (
        sw.max(1) as usize,
        sh.max(1) as usize,
        dw.max(1) as usize,
        dh.max(1) as usize,
    );
    let mut out = vec![0u8; dw * dh * 4];
    for y in 0..dh {
        let y0 = y * sh / dh;
        let y1 = ((y + 1) * sh / dh).max(y0 + 1).min(sh);
        for x in 0..dw {
            let x0 = x * sw / dw;
            let x1 = ((x + 1) * sw / dw).max(x0 + 1).min(sw);
            let mut acc = [0u32; 4];
            for yy in y0..y1 {
                for xx in x0..x1 {
                    let i = (yy * sw + xx) * 4;
                    for c in 0..4 {
                        acc[c] += src[i + c] as u32;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            let o = (y * dw + x) * 4;
            for c in 0..4 {
                out[o + c] = ((acc[c] + n / 2) / n) as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vermelho puro em BGRA.
    const RED: [u8; 4] = [0, 0, 255, 255];

    #[test]
    fn native_layout_is_bgrx_and_red_stays_red() {
        let l = PixelLayout::BGRX;
        assert!(l.is_native_bgrx());
        // O servidor guarda 0x00FF0000 em little-endian: 00 00 FF 00.
        let server = 0x00FF_0000u32.to_le_bytes();
        assert_eq!(l.server_to_bgra(&server, 1, 1).unwrap(), RED);
        let out = l.bgra_to_server(&RED, 1).unwrap();
        assert!(
            matches!(out, Cow::Borrowed(_)),
            "caso nativo não deve copiar"
        );
        assert_eq!(&out[..3], &server[..3]);
    }

    #[test]
    fn big_endian_server_is_converted() {
        let l = PixelLayout {
            msb_first: true,
            ..PixelLayout::BGRX
        };
        assert!(!l.is_native_bgrx());
        let server = 0x00FF_0000u32.to_be_bytes(); // 00 FF 00 00
        assert_eq!(l.server_to_bgra(&server, 1, 1).unwrap(), RED);
        let back = l.bgra_to_server(&RED, 1).unwrap();
        assert_eq!(&back[1..], &server[1..]);
    }

    #[test]
    fn rgb_masks_are_converted() {
        let l = PixelLayout {
            red_mask: 0x0000_00FF,
            blue_mask: 0x00FF_0000,
            ..PixelLayout::BGRX
        };
        let server = 0x0000_00FFu32.to_le_bytes(); // FF 00 00 00 = vermelho
        assert_eq!(l.server_to_bgra(&server, 1, 1).unwrap(), RED);
        let back = l.bgra_to_server(&RED, 1).unwrap();
        assert_eq!(&back[..3], &server[..3]);
    }

    #[test]
    fn green_and_blue_keep_their_channels() {
        let l = PixelLayout::BGRX;
        let px = [0x11u8, 0x22, 0x33, 0x00, 0x44, 0x55, 0x66, 0x00];
        assert_eq!(
            l.server_to_bgra(&px, 2, 1).unwrap(),
            vec![0x11, 0x22, 0x33, 255, 0x44, 0x55, 0x66, 255]
        );
    }

    #[test]
    fn unsupported_layouts_are_rejected() {
        let l16 = PixelLayout {
            bits_per_pixel: 16,
            red_mask: 0xF800,
            green_mask: 0x07E0,
            blue_mask: 0x001F,
            ..PixelLayout::BGRX
        };
        assert!(!l16.is_supported());
        assert!(l16.server_to_bgra(&[0; 2], 1, 1).is_err());
    }

    #[test]
    fn padded_rows_are_handled() {
        let l = PixelLayout {
            scanline_pad: 128, // 16 bytes por linha para 3 px
            msb_first: true,
            ..PixelLayout::BGRX
        };
        assert_eq!(l.stride(3), 16);
        let mut src = vec![0u8; 32];
        src[16..20].copy_from_slice(&0x00FF_0000u32.to_be_bytes());
        let out = l.server_to_bgra(&src, 3, 2).unwrap();
        assert_eq!(&out[12..16], &RED);
        let back = l.bgra_to_server(&out, 3).unwrap();
        assert_eq!(back.len(), 32);
        assert_eq!(&back[17..20], &src[17..20]);
    }

    #[test]
    fn resize_halves_by_averaging() {
        let src = [
            0, 0, 0, 255, 200, 100, 50, 255, //
            0, 0, 0, 255, 200, 100, 50, 255,
        ];
        let out = resize_bgra(&src, 2, 2, 1, 1);
        assert_eq!(out, vec![100, 50, 25, 255]);
        assert_eq!(resize_bgra(&src, 2, 2, 2, 2), src.to_vec());
    }
}
