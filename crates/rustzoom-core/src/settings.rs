//! Preferências do usuário, persistidas em TOML.
//!
//! Local do arquivo:
//!
//! | Sistema | Caminho                                                      |
//! |---------|--------------------------------------------------------------|
//! | Windows | `%APPDATA%\RustZoom\settings.toml`                           |
//! | macOS   | `~/Library/Application Support/RustZoom/settings.toml`       |
//! | outros  | `$XDG_CONFIG_HOME/rustzoom/settings.toml` ou `~/.config/...` |
//!
//! Todos os campos têm valor padrão (`#[serde(default)]`), então um arquivo
//! parcial — ou de uma versão mais antiga — continua válido.

use crate::actions::Action;
use crate::color::{PALETTE, parse_color};
use crate::hotkey::Hotkey;
use crate::session::SessionConfig;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub hotkeys: HotkeySettings,
    pub zoom: ZoomSettings,
    pub draw: DrawSettings,
    pub capture: CaptureSettings,
    pub recording: RecordingSettings,
    pub timer: TimerSettings,
    pub general: GeneralSettings,
}

/// Atalhos globais. String vazia = desativado.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeySettings {
    pub zoom: String,
    pub draw: String,
    pub timer: String,
    pub live_zoom: String,
    pub record: String,
    pub record_region: String,
    pub snip: String,
    pub snip_save: String,
}

impl Default for HotkeySettings {
    fn default() -> Self {
        Self {
            zoom: "Ctrl+1".into(),
            draw: "Ctrl+2".into(),
            timer: "Ctrl+3".into(),
            live_zoom: "Ctrl+4".into(),
            record: "Ctrl+5".into(),
            record_region: "Ctrl+Shift+5".into(),
            snip: "Ctrl+6".into(),
            snip_save: "Ctrl+Shift+6".into(),
        }
    }
}

impl HotkeySettings {
    pub fn get(&self, a: Action) -> Option<&str> {
        Some(match a {
            Action::Zoom => &self.zoom,
            Action::Draw => &self.draw,
            Action::Timer => &self.timer,
            Action::LiveZoom => &self.live_zoom,
            Action::Record => &self.record,
            Action::RecordRegion => &self.record_region,
            Action::Snip => &self.snip,
            Action::SnipSave => &self.snip_save,
            Action::DemoType | Action::Panorama => return None,
        })
    }

    pub fn set(&mut self, a: Action, v: String) {
        let slot = match a {
            Action::Zoom => &mut self.zoom,
            Action::Draw => &mut self.draw,
            Action::Timer => &mut self.timer,
            Action::LiveZoom => &mut self.live_zoom,
            Action::Record => &mut self.record,
            Action::RecordRegion => &mut self.record_region,
            Action::Snip => &mut self.snip,
            Action::SnipSave => &mut self.snip_save,
            Action::DemoType | Action::Panorama => return,
        };
        *slot = v;
    }

    /// Atalhos válidos para registrar e problemas encontrados
    /// (sintaxe inválida ou o mesmo atalho usado duas vezes).
    pub fn resolve(&self) -> (Vec<(Action, Hotkey)>, Vec<String>) {
        let mut ok: Vec<(Action, Hotkey)> = Vec::new();
        let mut problems = Vec::new();
        for a in Action::ALL {
            let Some(text) = self.get(a) else { continue };
            if text.trim().is_empty() || text.trim().eq_ignore_ascii_case("none") {
                continue;
            }
            match Hotkey::parse(text) {
                Ok(h) => {
                    if let Some((other, _)) = ok.iter().find(|(_, k)| *k == h) {
                        problems.push(format!(
                            "{}: atalho '{}' já usado por {}",
                            a.label_pt(),
                            text,
                            other.label_pt()
                        ));
                    } else {
                        ok.push((a, h));
                    }
                }
                Err(e) => problems.push(format!("{}: '{}' inválido ({e})", a.label_pt(), text)),
            }
        }
        (ok, problems)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZoomSettings {
    /// Nível inicial do zoom estático.
    pub initial_level: f32,
    /// Fator multiplicativo por passo da roda do mouse.
    pub step: f32,
    /// Animar a entrada e as mudanças de zoom.
    pub animate: bool,
    pub animation_ms: u32,
    /// Nível inicial do Live Zoom.
    pub live_initial_level: f32,
    /// Intervalo de atualização do Live Zoom (ms) — quanto maior, menor o uso de CPU.
    pub live_refresh_ms: u32,
}

impl Default for ZoomSettings {
    fn default() -> Self {
        Self {
            initial_level: 2.0,
            step: 1.25,
            animate: true,
            animation_ms: 160,
            live_initial_level: 2.0,
            live_refresh_ms: 16,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DrawSettings {
    /// Nome da paleta (`red`, `green`...) ou `#RRGGBB`.
    pub color: String,
    pub width: f32,
    /// Família da fonte do texto (resolvida para um arquivo pelo backend).
    pub font_family: String,
    /// Caminho explícito de um arquivo .ttf/.otf (tem prioridade sobre a família).
    pub font_file: String,
    pub font_size: f32,
}

impl Default for DrawSettings {
    fn default() -> Self {
        Self {
            color: "red".into(),
            width: 5.0,
            font_family: if cfg!(target_os = "macos") {
                "Helvetica".into()
            } else if cfg!(target_os = "linux") {
                "DejaVu Sans".into()
            } else {
                "Segoe UI".into()
            },
            font_file: String::new(),
            font_size: 36.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CaptureSettings {
    /// Pasta das capturas. Vazio = `<Imagens>/RustZoom`.
    pub directory: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordingSettings {
    /// Pasta dos vídeos. Vazio = `<Vídeos>/RustZoom`.
    pub directory: String,
    pub fps: u32,
    pub capture_cursor: bool,
    /// Taxa de bits alvo do H.264 em kbit/s.
    pub bitrate_kbps: u32,
}

impl Default for RecordingSettings {
    fn default() -> Self {
        Self {
            directory: String::new(),
            fps: 30,
            capture_cursor: true,
            bitrate_kbps: 8000,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TimerSettings {
    pub minutes: u32,
    pub seconds: u32,
    pub play_sound: bool,
    /// Arquivo .wav opcional; vazio = som padrão do sistema.
    pub sound_file: String,
}

impl Default for TimerSettings {
    fn default() -> Self {
        Self {
            minutes: 10,
            seconds: 0,
            play_sound: true,
            sound_file: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralSettings {
    /// Iniciar junto com o sistema (Windows: chave Run do usuário; macOS: Login Item;
    /// Linux: `~/.config/autostart/rustzoom.desktop`).
    pub start_with_os: bool,
    /// Idioma da interface. Somente `pt-BR` está implementado nesta versão.
    pub language: String,
    /// Tema. Reservado: a interface usa o tema do sistema.
    pub theme: String,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            start_with_os: false,
            language: "pt-BR".into(),
            theme: "system".into(),
        }
    }
}

#[derive(Debug)]
pub enum SettingsError {
    Io(std::io::Error),
    Parse(toml::de::Error),
    Serialize(toml::ser::Error),
}

impl std::fmt::Display for SettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SettingsError::Io(e) => write!(f, "erro de E/S: {e}"),
            SettingsError::Parse(e) => write!(f, "TOML inválido: {e}"),
            SettingsError::Serialize(e) => write!(f, "falha ao gerar TOML: {e}"),
        }
    }
}

impl std::error::Error for SettingsError {}

impl Settings {
    pub fn from_toml(s: &str) -> Result<Settings, SettingsError> {
        let mut st: Settings = toml::from_str(s).map_err(SettingsError::Parse)?;
        st.sanitize();
        Ok(st)
    }

    pub fn to_toml(&self) -> Result<String, SettingsError> {
        toml::to_string_pretty(self).map_err(SettingsError::Serialize)
    }

    /// Carrega o arquivo; se não existir, devolve os padrões.
    pub fn load(path: &Path) -> Result<Settings, SettingsError> {
        match std::fs::read_to_string(path) {
            Ok(s) => Self::from_toml(&s),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(SettingsError::Io(e)),
        }
    }

    /// Salva de forma atômica (arquivo temporário + rename).
    pub fn save(&self, path: &Path) -> Result<(), SettingsError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(SettingsError::Io)?;
        }
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, self.to_toml()?).map_err(SettingsError::Io)?;
        std::fs::rename(&tmp, path).map_err(SettingsError::Io)
    }

    /// Corrige valores fora de faixa vindos de edição manual.
    pub fn sanitize(&mut self) {
        let z = &mut self.zoom;
        z.initial_level = finite_or(z.initial_level, 2.0).clamp(1.0, 32.0);
        z.live_initial_level = finite_or(z.live_initial_level, 2.0).clamp(1.0, 32.0);
        z.step = finite_or(z.step, 1.25).clamp(1.05, 3.0);
        z.animation_ms = z.animation_ms.min(2000);
        z.live_refresh_ms = z.live_refresh_ms.clamp(8, 200);
        self.draw.width = finite_or(self.draw.width, 5.0).clamp(1.0, 80.0);
        self.draw.font_size = finite_or(self.draw.font_size, 36.0).clamp(8.0, 300.0);
        if parse_color(&self.draw.color).is_none() {
            self.draw.color = "red".into();
        }
        self.recording.fps = self.recording.fps.clamp(1, 60);
        self.recording.bitrate_kbps = self.recording.bitrate_kbps.clamp(500, 100_000);
        self.timer.seconds = self.timer.seconds.min(59);
        self.timer.minutes = self.timer.minutes.min(99);
    }

    /// Parâmetros de sessão derivados das preferências.
    pub fn session_config(&self) -> SessionConfig {
        SessionConfig {
            initial_level: self.zoom.initial_level,
            zoom_step: self.zoom.step,
            animate: self.zoom.animate && self.zoom.animation_ms > 0,
            animation: Duration::from_millis(self.zoom.animation_ms as u64),
            color: parse_color(&self.draw.color).unwrap_or(PALETTE[0].color),
            width: self.draw.width,
            font_size: self.draw.font_size,
        }
    }

    pub fn timer_duration(&self) -> Duration {
        Duration::from_secs(self.timer.minutes as u64 * 60 + self.timer.seconds as u64)
    }
}

fn finite_or(v: f32, d: f32) -> f32 {
    if v.is_finite() { v } else { d }
}

/// Diretório de configuração por usuário (não exige privilégios de administrador).
pub fn config_dir() -> PathBuf {
    let home = || {
        std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    };
    if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join("AppData").join("Roaming"))
            .join("RustZoom")
    } else if cfg!(target_os = "macos") {
        home()
            .join("Library")
            .join("Application Support")
            .join("RustZoom")
    } else {
        // Linux e outros Unix: `$XDG_CONFIG_HOME/RustZoom` (padrão `~/.config/RustZoom`).
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home().join(".config"))
            .join("RustZoom")
    }
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.toml")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_roundtrip_through_toml() {
        let s = Settings::default();
        let text = s.to_toml().unwrap();
        assert!(text.contains("zoom = \"Ctrl+1\""));
        assert_eq!(Settings::from_toml(&text).unwrap(), s);
    }

    #[test]
    fn partial_file_uses_defaults() {
        let s = Settings::from_toml("[zoom]\ninitial_level = 3.0\n").unwrap();
        assert_eq!(s.zoom.initial_level, 3.0);
        assert_eq!(s.zoom.step, 1.25);
        assert_eq!(s.hotkeys.zoom, "Ctrl+1");
    }

    #[test]
    fn sanitize_clamps_bad_values() {
        let s = Settings::from_toml("[zoom]\ninitial_level = 500.0\nstep = 0.1\n[draw]\ncolor = \"purple\"\nwidth = -3\n[recording]\nfps = 0\n").unwrap();
        assert_eq!(s.zoom.initial_level, 32.0);
        assert_eq!(s.zoom.step, 1.05);
        assert_eq!(s.draw.color, "red");
        assert_eq!(s.draw.width, 1.0);
        assert_eq!(s.recording.fps, 1);
    }

    #[test]
    fn invalid_toml_is_error() {
        assert!(matches!(
            Settings::from_toml("[zoom\n"),
            Err(SettingsError::Parse(_))
        ));
    }

    #[test]
    fn hotkey_resolution_reports_conflicts_and_errors() {
        let h = HotkeySettings {
            draw: "Ctrl+1".into(),     // duplicado com zoom
            timer: "Ctrl+Nada".into(), // inválido
            snip: String::new(),       // desativado
            ..Default::default()
        };
        let (ok, problems) = h.resolve();
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(ok.iter().any(|(a, _)| *a == Action::Zoom));
        assert!(
            !ok.iter()
                .any(|(a, _)| *a == Action::Draw || *a == Action::Snip || *a == Action::Timer)
        );
        let (ok, problems) = HotkeySettings::default().resolve();
        assert!(problems.is_empty());
        assert_eq!(ok.len(), 8);
    }

    #[test]
    fn save_and_load_file() {
        let dir = std::env::temp_dir().join(format!("rustzoom-settings-{}", std::process::id()));
        let path = dir.join("settings.toml");
        let mut s = Settings::default();
        s.timer.minutes = 7;
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap().timer.minutes, 7);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), Settings::default());
    }

    #[test]
    fn session_config_mapping() {
        let mut s = Settings::default();
        s.zoom.animation_ms = 0;
        s.draw.color = "#00ff00".into();
        let c = s.session_config();
        assert!(!c.animate);
        assert_eq!(c.color, crate::color::Color::rgb(0, 255, 0));
        assert_eq!(s.timer_duration(), Duration::from_secs(600));
    }
}
