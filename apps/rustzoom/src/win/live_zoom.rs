//! Live Zoom com a **Magnification API** do Windows (`Magnification.dll`).
//!
//! `MagSetFullscreenTransform(nível, x, y)` pede ao DWM (compositor do
//! Windows, acelerado por GPU) para ampliar a área de trabalho inteira. Como
//! a ampliação é feita pelo compositor:
//! - o conteúdo continua **ao vivo** (vídeos, digitação, animações);
//! - não existe janela nossa sobre a tela, logo **não há captura recursiva**
//!   (efeito espelho) — o problema clássico de "lupas" feitas com captura +
//!   janela por cima;
//! - o custo de CPU do RustZoom é apenas acompanhar o cursor num timer
//!   (padrão 16 ms) e só enquanto o Live Zoom estiver ativo.
//!
//! O deslocamento usa a mesma fórmula do zoom estático (`ZoomView`), então
//! "desenhar sobre o Live Zoom" (Ctrl+2) abre uma sessão estática idêntica.

use rustzoom_core::geometry::Point;
use rustzoom_core::zoom::ZoomView;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Magnification::{
    MagInitialize, MagSetFullscreenTransform, MagUninitialize,
};

pub struct LiveZoom {
    pub level: f32,
    target: f32,
    last: Option<(i32, i32, u32)>,
    pub monitor: RECT,
}

static mut MAG_READY: bool = false;

fn ensure_init() -> bool {
    unsafe {
        if !MAG_READY {
            MAG_READY = MagInitialize().as_bool();
        }
        MAG_READY
    }
}

/// Libera a Magnification API ao encerrar o aplicativo.
pub fn shutdown() {
    unsafe {
        if MAG_READY {
            let _ = MagSetFullscreenTransform(1.0, 0, 0);
            let _ = MagUninitialize();
            MAG_READY = false;
        }
    }
}

impl LiveZoom {
    pub fn start(level: f32, monitor: RECT) -> Result<LiveZoom, String> {
        if !ensure_init() {
            return Err("MagInitialize falhou (Magnification API indisponível)".into());
        }
        Ok(LiveZoom {
            level: 1.0,
            target: level.clamp(1.0, 32.0),
            last: None,
            monitor,
        })
    }

    pub fn zoom_by(&mut self, factor: f32) {
        self.target = (self.target * factor).clamp(1.0, 32.0);
    }

    /// Visão equivalente ao estado atual (para o modo desenho).
    pub fn view_for(&self, cursor_screen: (i32, i32)) -> ZoomView {
        let (w, h) = (
            (self.monitor.right - self.monitor.left) as f32,
            (self.monitor.bottom - self.monitor.top) as f32,
        );
        ZoomView::new(
            w,
            h,
            self.level,
            Point::new(
                (cursor_screen.0 - self.monitor.left) as f32,
                (cursor_screen.1 - self.monitor.top) as f32,
            ),
        )
    }

    /// Atualiza a transformação; chamado pelo timer. Retorna `false` se falhou.
    pub fn tick(&mut self, cursor: (i32, i32)) -> bool {
        // Aproxima o nível alvo suavemente (~150 ms).
        if (self.level - self.target).abs() > 0.001 {
            self.level += (self.target - self.level) * 0.35;
            if (self.level - self.target).abs() < 0.01 {
                self.level = self.target;
            }
        }
        let src = self.view_for(cursor).source_rect();
        let x = self.monitor.left + src.x.round() as i32;
        let y = self.monitor.top + src.y.round() as i32;
        let key = (x, y, self.level.to_bits());
        if self.last == Some(key) {
            return true; // nada mudou: nenhuma chamada ao sistema
        }
        self.last = Some(key);
        unsafe { MagSetFullscreenTransform(self.level, x, y).as_bool() }
    }

    pub fn stop(&mut self) {
        unsafe {
            let _ = MagSetFullscreenTransform(1.0, 0, 0);
        }
    }
}
