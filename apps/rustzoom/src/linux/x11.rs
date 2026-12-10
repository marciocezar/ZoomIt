//! Conexão X11 (Xorg ou XWayland) via `x11rb`, em Rust puro (sem Xlib/XCB C).
//!
//! Responsável por: geometria dos monitores (RandR), posição do ponteiro,
//! captura (`GetImage` na janela raiz), apresentação de quadros BGRA
//! (`PutImage` em faixas que cabem no tamanho máximo de requisição),
//! mapa de teclado (keycode → keysym) e cursores.

use super::keysym as ks;
use super::pixels::PixelLayout;
use rustzoom_render::Image;
use std::collections::HashMap;
use std::os::fd::{AsRawFd, RawFd};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{
    ConnectionExt as _, Cursor, Gcontext, ImageFormat, ImageOrder, KeyButMask, ModMask, Window,
};
use x11rb::rust_connection::RustConnection;

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        WM_PROTOCOLS,
        WM_DELETE_WINDOW,
        _NET_WM_NAME,
        _NET_WM_STATE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_ABOVE,
        _NET_WM_STATE_SKIP_TASKBAR,
        _NET_WM_BYPASS_COMPOSITOR,
        _MOTIF_WM_HINTS,
        UTF8_STRING,
    }
}

/// Retângulo de um monitor em coordenadas da tela X (pixels).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonRect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl MonRect {
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && py >= self.y && px < self.x + self.w as i32 && py < self.y + self.h as i32
    }
}

/// Máscaras de modificadores descobertas no mapa do servidor.
#[derive(Clone, Copy, Debug)]
pub struct ModMasks {
    pub alt: u16,
    pub super_: u16,
    pub num_lock: u16,
    pub level3: u16,
}

struct Keymap {
    min: u8,
    per: usize,
    syms: Vec<u32>,
}

impl Keymap {
    fn keysym(&self, code: u8, col: usize) -> u32 {
        if code < self.min || col >= self.per {
            return 0;
        }
        let i = (code - self.min) as usize * self.per + col;
        self.syms.get(i).copied().unwrap_or(0)
    }
}

pub struct X {
    pub conn: RustConnection,
    pub screen_num: usize,
    pub root: Window,
    pub root_depth: u8,
    pub layout: PixelLayout,
    pub atoms: Atoms,
    pub mods: ModMasks,
    /// Sessão Wayland (o RustZoom roda via XWayland).
    pub wayland: bool,
    pub display_name: String,
    keymap: Keymap,
    cursors: HashMap<&'static str, Cursor>,
    blank_cursor: Option<Cursor>,
}

pub type XResult<T> = Result<T, String>;

pub fn err(e: impl std::fmt::Display) -> String {
    format!("X11: {e}")
}

pub fn session_is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v.eq_ignore_ascii_case("wayland"))
}

impl X {
    pub fn connect() -> XResult<X> {
        let (conn, screen_num) = x11rb::connect(None).map_err(|e| {
            format!(
                "não foi possível conectar ao servidor X ({e}). O RustZoom precisa de uma sessão X11 \
                 ou do XWayland (variável DISPLAY)."
            )
        })?;
        let setup = conn.setup();
        let screen = &setup.roots[screen_num];
        let root = screen.root;
        let root_visual = screen.root_visual;
        let root_depth = screen.root_depth;
        let fmt = setup
            .pixmap_formats
            .iter()
            .find(|f| f.depth == root_depth)
            .ok_or("formato de pixmap da profundidade raiz ausente")?;
        let visual = screen
            .allowed_depths
            .iter()
            .flat_map(|d| d.visuals.iter())
            .find(|v| v.visual_id == root_visual)
            .ok_or("visual raiz ausente")?;
        let layout = PixelLayout {
            bits_per_pixel: fmt.bits_per_pixel,
            scanline_pad: fmt.scanline_pad,
            red_mask: visual.red_mask,
            green_mask: visual.green_mask,
            blue_mask: visual.blue_mask,
            msb_first: setup.image_byte_order == ImageOrder::MSB_FIRST,
        };
        let atoms = Atoms::new(&conn).map_err(err)?.reply().map_err(err)?;
        let display_name = std::env::var("DISPLAY").unwrap_or_else(|_| ":0".into());
        let mut x = X {
            conn,
            screen_num,
            root,
            root_depth,
            layout,
            atoms,
            mods: ModMasks {
                alt: u16::from(ModMask::M1),
                super_: u16::from(ModMask::M4),
                num_lock: u16::from(ModMask::M2),
                level3: u16::from(ModMask::M5),
            },
            wayland: session_is_wayland(),
            display_name,
            keymap: Keymap {
                min: 8,
                per: 1,
                syms: Vec::new(),
            },
            cursors: HashMap::new(),
            blank_cursor: None,
        };
        x.refresh_keymap()?;
        Ok(x)
    }

    pub fn fd(&self) -> RawFd {
        self.conn.stream().as_raw_fd()
    }

    pub fn screen_size(&self) -> (u32, u32) {
        let s = &self.conn.setup().roots[self.screen_num];
        (s.width_in_pixels as u32, s.height_in_pixels as u32)
    }

    /// Relê o mapa de teclado e de modificadores (também após `MappingNotify`).
    pub fn refresh_keymap(&mut self) -> XResult<()> {
        let setup = self.conn.setup();
        let (min, max) = (setup.min_keycode, setup.max_keycode);
        let r = self
            .conn
            .get_keyboard_mapping(min, max - min + 1)
            .map_err(err)?
            .reply()
            .map_err(err)?;
        self.keymap = Keymap {
            min,
            per: r.keysyms_per_keycode.max(1) as usize,
            syms: r.keysyms,
        };
        let mm = self
            .conn
            .get_modifier_mapping()
            .map_err(err)?
            .reply()
            .map_err(err)?;
        let per = mm.keycodes.len() / 8;
        let found = |targets: &[u32]| -> Option<u16> {
            for m in 0..8 {
                for &code in &mm.keycodes[m * per..(m + 1) * per] {
                    if code != 0
                        && (0..self.keymap.per)
                            .any(|c| targets.contains(&self.keymap.keysym(code, c)))
                    {
                        return Some(1 << m);
                    }
                }
            }
            None
        };
        self.mods = ModMasks {
            alt: found(&[ks::XK_ALT_L, ks::XK_ALT_R, ks::XK_META_L])
                .unwrap_or(u16::from(ModMask::M1)),
            super_: found(&[ks::XK_SUPER_L, ks::XK_SUPER_R]).unwrap_or(u16::from(ModMask::M4)),
            num_lock: found(&[ks::XK_NUM_LOCK]).unwrap_or(u16::from(ModMask::M2)),
            level3: found(&[ks::XK_ISO_LEVEL3_SHIFT, ks::XK_MODE_SWITCH])
                .unwrap_or(u16::from(ModMask::M5)),
        };
        Ok(())
    }

    pub fn keysym(&self, code: u8, col: usize) -> u32 {
        self.keymap.keysym(code, col)
    }

    /// Keycodes que produzem `sym` sem Shift (coluna 0) ou com Shift (coluna 1).
    pub fn keycodes_for(&self, sym: u32) -> Vec<(u8, bool)> {
        let mut out = Vec::new();
        let max = self.keymap.min as usize + self.keymap.syms.len() / self.keymap.per;
        for code in self.keymap.min as usize..max.min(256) {
            let code = code as u8;
            if self.keysym(code, 0) == sym {
                out.push((code, false));
            } else if self.keysym(code, 1) == sym {
                out.push((code, true));
            }
        }
        out
    }

    /// Keysym "produzido" por uma tecla considerando Shift, Caps Lock e AltGr
    /// (colunas do mapa core: 0/1 = nível 1/2; 4/5 = AltGr).
    pub fn text_keysym(&self, code: u8, state: u16) -> u32 {
        let shift = state & u16::from(KeyButMask::SHIFT) != 0;
        let caps = state & u16::from(KeyButMask::LOCK) != 0;
        let (c0, c1) = if state & self.mods.level3 != 0 && self.keymap.per > 4 {
            (4, 5)
        } else {
            (0, 1)
        };
        let lower = self.keysym(code, c0);
        let upper = match self.keysym(code, c1) {
            0 => lower,
            s => s,
        };
        let is_letter = ks::keysym_to_char(lower).is_some_and(|c| c.is_alphabetic());
        let use_upper = if is_letter { shift ^ caps } else { shift };
        if use_upper { upper } else { lower }
    }

    /// Monitores ativos (RandR 1.5); sem RandR, a tela inteira.
    pub fn monitors(&self) -> Vec<MonRect> {
        let list = self
            .conn
            .randr_get_monitors(self.root, true)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| {
                r.monitors
                    .iter()
                    .filter(|m| m.width > 0 && m.height > 0)
                    .map(|m| MonRect {
                        x: m.x as i32,
                        y: m.y as i32,
                        w: m.width as u32,
                        h: m.height as u32,
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if list.is_empty() {
            let (w, h) = self.screen_size();
            vec![MonRect { x: 0, y: 0, w, h }]
        } else {
            list
        }
    }

    pub fn pointer(&self) -> (i32, i32) {
        self.conn
            .query_pointer(self.root)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| (r.root_x as i32, r.root_y as i32))
            .unwrap_or((0, 0))
    }

    /// Monitor sob o ponteiro e a posição do ponteiro.
    pub fn monitor_under_pointer(&self) -> (MonRect, (i32, i32)) {
        let p = self.pointer();
        let mons = self.monitors();
        let m = mons
            .iter()
            .copied()
            .find(|m| m.contains(p.0, p.1))
            .unwrap_or(mons[0]);
        (m, p)
    }

    /// Captura um retângulo da janela raiz (Xorg). No Wayland a raiz do
    /// XWayland só contém janelas X11; use o portal (ver `portal.rs`).
    pub fn capture_root(&self, r: MonRect) -> XResult<Image> {
        let (sw, sh) = self.screen_size();
        let x0 = r.x.clamp(0, sw as i32);
        let y0 = r.y.clamp(0, sh as i32);
        let w = r.w.min(sw - x0 as u32);
        let h = r.h.min(sh - y0 as u32);
        if w == 0 || h == 0 {
            return Err("retângulo de captura vazio".into());
        }
        // Faixas para que cada resposta fique bem abaixo de 16 MiB.
        let rows_per = ((8 << 20) / (w as usize * 4)).max(1) as u32;
        let mut bgra = Vec::with_capacity(w as usize * h as usize * 4);
        let mut y = 0;
        while y < h {
            let n = rows_per.min(h - y);
            let reply = self
                .conn
                .get_image(
                    ImageFormat::Z_PIXMAP,
                    self.root,
                    x0 as i16,
                    (y0 + y as i32) as i16,
                    w as u16,
                    n as u16,
                    !0,
                )
                .map_err(err)?
                .reply()
                .map_err(err)?;
            bgra.extend(self.layout.server_to_bgra(&reply.data, w, n)?);
            y += n;
        }
        Ok(Image {
            width: w,
            height: h,
            bgra,
        })
    }

    /// Envia um quadro BGRA (`width` x `height`) para a janela.
    pub fn put_bgra(
        &self,
        win: Window,
        gc: Gcontext,
        width: u32,
        height: u32,
        bgra: &[u8],
    ) -> XResult<()> {
        let data = self.layout.bgra_to_server(bgra, width)?;
        let stride = self.layout.stride(width);
        if stride == 0 || height == 0 {
            return Ok(());
        }
        // Cabeçalho do PutImage = 24 bytes; deixa folga.
        let max = self.conn.maximum_request_bytes().saturating_sub(64);
        let rows_per = (max / stride).clamp(1, u16::MAX as usize) as u32;
        let mut y = 0u32;
        while y < height {
            let n = rows_per.min(height - y);
            let s = y as usize * stride;
            let e = s + n as usize * stride;
            self.conn
                .put_image(
                    ImageFormat::Z_PIXMAP,
                    win,
                    gc,
                    width as u16,
                    n as u16,
                    0,
                    y as i16,
                    0,
                    self.root_depth,
                    &data[s..e.min(data.len())],
                )
                .map_err(err)?;
            y += n;
        }
        Ok(())
    }

    /// Cursor do tema (Xcursor) ou da fonte "cursor" como reserva.
    pub fn cursor(&mut self, name: &'static str) -> Cursor {
        if let Some(c) = self.cursors.get(name) {
            return *c;
        }
        let c = x11rb::resource_manager::new_from_default(&self.conn)
            .ok()
            .and_then(|db| {
                x11rb::cursor::Handle::new(&self.conn, self.screen_num, &db)
                    .ok()?
                    .reply()
                    .ok()
            })
            .and_then(|h| h.load_cursor(&self.conn, name).ok())
            .unwrap_or(x11rb::NONE);
        self.cursors.insert(name, c);
        c
    }

    /// Cursor invisível (1x1 transparente) para o modo caneta.
    pub fn blank_cursor(&mut self) -> Cursor {
        if let Some(c) = self.blank_cursor {
            return c;
        }
        let make = || -> Result<Cursor, Box<dyn std::error::Error>> {
            let pix = self.conn.generate_id()?;
            self.conn.create_pixmap(1, pix, self.root, 1, 1)?;
            let cur = self.conn.generate_id()?;
            self.conn
                .create_cursor(cur, pix, pix, 0, 0, 0, 0, 0, 0, 0, 0)?;
            self.conn.free_pixmap(pix)?;
            Ok(cur)
        };
        let c = make().unwrap_or(x11rb::NONE);
        self.blank_cursor = Some(c);
        c
    }

    pub fn bell(&self) {
        let _ = self.conn.bell(0);
        let _ = self.conn.flush();
    }
}
