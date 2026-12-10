//! Atalhos globais no X11 com `XGrabKey` na janela raiz.
//!
//! Cada atalho é registrado quatro vezes (com e sem Caps Lock / Num Lock),
//! senão ele deixaria de funcionar com o Num Lock ligado. Se outro programa já
//! tiver o atalho, o servidor responde `BadAccess` e o conflito é informado.
//!
//! **Wayland:** o XWayland só entrega essas teclas quando uma janela X11 está
//! em foco. Para atalhos realmente globais, associe nos atalhos do ambiente
//! gráfico o comando `rustzoom --action zoom` (etc.), que fala com a instância
//! em execução por um socket local (ver `ipc.rs`).

use super::keysym;
use super::x11::X;
use rustzoom_core::actions::Action;
use rustzoom_core::hotkey::Hotkey;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode, KeyButMask, ModMask};

struct Bound {
    action: Action,
    mods: u16,
    codes: Vec<u8>,
}

#[derive(Default)]
pub struct Hotkeys {
    bound: Vec<Bound>,
}

/// Modificadores relevantes para comparar um evento com um atalho.
fn relevant(x: &X) -> u16 {
    u16::from(KeyButMask::SHIFT) | u16::from(KeyButMask::CONTROL) | x.mods.alt | x.mods.super_
}

fn wanted_mods(x: &X, h: &Hotkey) -> u16 {
    let mut m = 0;
    if h.ctrl {
        m |= u16::from(ModMask::CONTROL);
    }
    if h.shift {
        m |= u16::from(ModMask::SHIFT);
    }
    if h.alt {
        m |= x.mods.alt;
    }
    if h.meta {
        m |= x.mods.super_;
    }
    m
}

fn lock_variants(x: &X) -> [u16; 4] {
    let lock = u16::from(ModMask::LOCK);
    [0, lock, x.mods.num_lock, lock | x.mods.num_lock]
}

impl Hotkeys {
    /// Registra a lista; devolve os problemas (conflitos, teclas inexistentes).
    pub fn register_all(x: &X, list: &[(Action, Hotkey)]) -> (Hotkeys, Vec<String>) {
        let mut out = Hotkeys::default();
        let mut problems = Vec::new();
        let extras = lock_variants(x);
        for (action, hk) in list {
            if !action.is_available() {
                continue;
            }
            let sym = keysym::hotkey_keysym(hk.key);
            let mods = wanted_mods(x, hk);
            // Prefere teclas que produzem o símbolo sem Shift (ex.: "1" na fileira de números).
            let all = x.keycodes_for(sym);
            let plain: Vec<u8> = all.iter().filter(|(_, s)| !s).map(|(c, _)| *c).collect();
            let codes = if plain.is_empty() {
                all.into_iter().map(|(c, _)| c).collect()
            } else {
                plain
            };
            if codes.is_empty() {
                problems.push(format!(
                    "{}: a tecla de {hk} não existe no layout atual",
                    action.label_pt()
                ));
                continue;
            }
            let mut ok_codes = Vec::new();
            for &code in &codes {
                let mut conflict = false;
                for e in extras {
                    let r = x
                        .conn
                        .grab_key(
                            true,
                            x.root,
                            ModMask::from(mods | e),
                            code,
                            GrabMode::ASYNC,
                            GrabMode::ASYNC,
                        )
                        .map_err(|e| e.to_string())
                        .and_then(|c| c.check().map_err(|e| e.to_string()));
                    conflict |= r.is_err();
                }
                if conflict {
                    for e in extras {
                        let _ = x.conn.ungrab_key(code, x.root, ModMask::from(mods | e));
                    }
                } else {
                    ok_codes.push(code);
                }
            }
            if ok_codes.is_empty() {
                problems.push(format!(
                    "{}: {hk} já está em uso por outro programa",
                    action.label_pt()
                ));
            } else {
                out.bound.push(Bound {
                    action: *action,
                    mods,
                    codes: ok_codes,
                });
            }
        }
        let _ = x.conn.flush();
        (out, problems)
    }

    pub fn unregister_all(&mut self, x: &X) {
        let extras = lock_variants(x);
        for b in self.bound.drain(..) {
            for code in b.codes {
                for e in extras {
                    let _ = x.conn.ungrab_key(code, x.root, ModMask::from(b.mods | e));
                }
            }
        }
        let _ = x.conn.flush();
    }

    /// Quantidade de atalhos efetivamente registrados.
    pub fn count(&self) -> usize {
        self.bound.len()
    }

    /// Ação correspondente a um `KeyPress` (na raiz ou no overlay).
    pub fn match_key(&self, x: &X, code: u8, state: u16) -> Option<Action> {
        let st = state & relevant(x);
        self.bound
            .iter()
            .find(|b| b.mods == st && b.codes.contains(&code))
            .map(|b| b.action)
    }
}
