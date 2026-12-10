//! Ícone na bandeja via **StatusNotifierItem** (D-Bus), com `ksni`.
//!
//! Funciona no KDE Plasma, XFCE, Cinnamon, MATE, LXQt, Budgie, Sway/waybar,
//! Hyprland e no GNOME com a extensão "AppIndicator and KStatusNotifierItem
//! Support" (padrão no Ubuntu). Sem um host SNI o RustZoom continua
//! funcionando pelos atalhos e por `rustzoom --action`.
//!
//! O `ksni` roda num thread próprio; os cliques viram mensagens para o laço
//! principal (`Waker`).

use super::{Msg, Waker};
use ksni::menu::{CheckmarkItem, StandardItem};
use ksni::{Icon, MenuItem, ToolTip, Tray};
use rustzoom_core::actions::Action;
use rustzoom_render::icon::{IconVariant, icon_bgra_straight};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    ShowTimer,
    OpenCaptures,
    Prefs,
    Reload,
    ToggleAutostart,
    Diagnostics,
    About,
    Quit,
}

pub struct RzTray {
    pub waker: Waker,
    /// (ação, atalho exibido)
    pub actions: Vec<(Action, String)>,
    pub recording: bool,
    pub autostart: bool,
}

/// BGRA "straight" → ARGB32 em ordem de rede (o formato do SNI).
fn argb_icon(size: u32, v: IconVariant) -> Icon {
    let bgra = icon_bgra_straight(size, v);
    let mut data = Vec::with_capacity(bgra.len());
    for px in bgra.chunks_exact(4) {
        data.extend_from_slice(&[px[3], px[2], px[1], px[0]]);
    }
    Icon {
        width: size as i32,
        height: size as i32,
        data,
    }
}

impl RzTray {
    fn item(&self, label: String, enabled: bool, msg: Msg) -> MenuItem<Self> {
        StandardItem {
            label,
            enabled,
            activate: Box::new(move |t: &mut Self| t.waker.send(msg.clone())),
            ..Default::default()
        }
        .into()
    }
}

impl Tray for RzTray {
    fn id(&self) -> String {
        "rustzoom".into()
    }

    fn title(&self) -> String {
        "RustZoom".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let v = if self.recording {
            IconVariant::Recording
        } else {
            IconVariant::Normal
        };
        [16, 22, 24, 32, 48, 64]
            .into_iter()
            .map(|s| argb_icon(s, v))
            .collect()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: if self.recording {
                "RustZoom — gravando (repita o atalho para parar)".into()
            } else {
                format!("RustZoom {}", rustzoom_core::VERSION)
            },
            ..Default::default()
        }
    }

    // Clique esquerdo: zoom (como um duplo clique no ícone do ZoomIt).
    fn activate(&mut self, _x: i32, _y: i32) {
        self.waker.send(Msg::Action(Action::Zoom));
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut m = Vec::new();
        for (a, key) in &self.actions {
            let mut label = a.label_pt().replace('_', "__");
            if !a.is_available() {
                label.push_str(" (planejado)");
            } else if self.recording && matches!(a, Action::Record | Action::RecordRegion) {
                label = "Parar gravação".into();
            }
            if !key.is_empty() {
                label = format!("{label}\t{key}");
            }
            m.push(self.item(label, a.is_available(), Msg::Action(*a)));
        }
        m.push(MenuItem::Separator);
        m.push(self.item(
            "Mostrar temporizador".into(),
            true,
            Msg::Cmd(Cmd::ShowTimer),
        ));
        m.push(self.item(
            "Abrir pasta de capturas".into(),
            true,
            Msg::Cmd(Cmd::OpenCaptures),
        ));
        m.push(self.item(
            "Preferências… (settings.toml)".into(),
            true,
            Msg::Cmd(Cmd::Prefs),
        ));
        m.push(self.item(
            "Recarregar preferências".into(),
            true,
            Msg::Cmd(Cmd::Reload),
        ));
        m.push(
            CheckmarkItem {
                label: "Iniciar com a sessão".into(),
                checked: self.autostart,
                activate: Box::new(|t: &mut Self| t.waker.send(Msg::Cmd(Cmd::ToggleAutostart))),
                ..Default::default()
            }
            .into(),
        );
        m.push(self.item("Diagnóstico…".into(), true, Msg::Cmd(Cmd::Diagnostics)));
        m.push(self.item("Sobre o RustZoom".into(), true, Msg::Cmd(Cmd::About)));
        m.push(MenuItem::Separator);
        m.push(self.item("Encerrar RustZoom".into(), true, Msg::Cmd(Cmd::Quit)));
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_is_argb_network_order() {
        let i = argb_icon(16, IconVariant::Normal);
        assert_eq!(i.data.len(), 16 * 16 * 4);
        // Canto do ícone arredondado é transparente: A = 0 no 1.º byte.
        assert_eq!(i.data[0], 0);
        // Algum pixel opaco tem A = 255 no 1.º byte.
        assert!(i.data.chunks_exact(4).any(|p| p[0] == 255));
    }
}
