//! Catálogo de ações globais e o estado real de implementação de cada uma
//! por plataforma. Menus e documentação usam esta tabela para **não exibir como
//! funcional** o que ainda não existe.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Zoom,
    Draw,
    Timer,
    LiveZoom,
    Record,
    RecordRegion,
    Snip,
    SnipSave,
    DemoType,
    Panorama,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    MacOs,
    Linux,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    Implemented,
    /// Ainda não implementado nesta plataforma (aparece desabilitado nos menus).
    Planned,
}

impl Action {
    pub const ALL: [Action; 10] = [
        Action::Zoom,
        Action::Draw,
        Action::Timer,
        Action::LiveZoom,
        Action::Record,
        Action::RecordRegion,
        Action::Snip,
        Action::SnipSave,
        Action::DemoType,
        Action::Panorama,
    ];

    /// Identificador estável (usado como id de hotkey e no TOML).
    pub fn id(self) -> u32 {
        Action::ALL.iter().position(|a| *a == self).unwrap() as u32 + 1
    }

    pub fn from_id(id: u32) -> Option<Action> {
        Action::ALL.get((id as usize).checked_sub(1)?).copied()
    }

    pub fn label_pt(self) -> &'static str {
        match self {
            Action::Zoom => "Zoom",
            Action::Draw => "Desenhar",
            Action::Timer => "Temporizador",
            Action::LiveZoom => "Live Zoom",
            Action::Record => "Gravar tela",
            Action::RecordRegion => "Gravar região",
            Action::Snip => "Recortar região (copiar)",
            Action::SnipSave => "Recortar região (salvar PNG)",
            Action::DemoType => "DemoType",
            Action::Panorama => "Captura panorâmica",
        }
    }

    pub fn availability(self, p: Platform) -> Availability {
        use Availability::*;
        match (self, p) {
            (Action::DemoType | Action::Panorama, _) => Planned,
            (Action::Zoom | Action::Draw | Action::Timer | Action::Snip | Action::SnipSave, _) => {
                Implemented
            }
            (Action::LiveZoom | Action::Record | Action::RecordRegion, Platform::Windows) => {
                Implemented
            }
            // macOS: Live Zoom via ScreenCaptureKit (SCStream) + janela que ignora o mouse.
            (Action::LiveZoom, Platform::MacOs) => Implemented,
            (Action::Record | Action::RecordRegion, Platform::MacOs) => Planned,
            // Linux: gravação via ffmpeg (x11grab, somente sessões X11). O Live
            // Zoom exige um ampliador no compositor e fica planejado.
            (Action::Record | Action::RecordRegion, Platform::Linux) => Implemented,
            (Action::LiveZoom, Platform::Linux) => Planned,
        }
    }

    pub fn current_platform() -> Platform {
        if cfg!(target_os = "macos") {
            Platform::MacOs
        } else if cfg!(target_os = "linux") {
            Platform::Linux
        } else {
            Platform::Windows
        }
    }

    pub fn is_available(self) -> bool {
        self.availability(Self::current_platform()) == Availability::Implemented
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids_roundtrip() {
        for a in Action::ALL {
            assert_eq!(Action::from_id(a.id()), Some(a));
        }
        assert_eq!(Action::from_id(0), None);
        assert_eq!(Action::from_id(99), None);
    }
    #[test]
    fn planned_features_are_not_available() {
        assert_eq!(
            Action::DemoType.availability(Platform::Windows),
            Availability::Planned
        );
        assert_eq!(
            Action::Record.availability(Platform::MacOs),
            Availability::Planned
        );
        assert_eq!(
            Action::LiveZoom.availability(Platform::Linux),
            Availability::Planned
        );
    }

    #[test]
    fn linux_core_features_are_available() {
        for a in [
            Action::Zoom,
            Action::Draw,
            Action::Timer,
            Action::Snip,
            Action::SnipSave,
            Action::Record,
            Action::RecordRegion,
        ] {
            assert_eq!(a.availability(Platform::Linux), Availability::Implemented);
        }
    }
}
