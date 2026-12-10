//! # rustzoom-core
//!
//! Núcleo **independente de plataforma** do RustZoom. Nada aqui chama APIs do
//! Windows ou do macOS: o código é 100% Rust portável e coberto por testes
//! unitários. Os backends de plataforma (em `apps/rustzoom`) convertem eventos
//! nativos em [`session::InputEvent`] e apresentam os pixels produzidos pelo
//! crate `rustzoom-render`.
//!
//! Módulos:
//! - [`geometry`]   — pontos e retângulos.
//! - [`color`]      — cores e paleta padrão.
//! - [`zoom`]       — matemática do zoom centrado no cursor e animação.
//! - [`annotation`] — modelo das anotações (traços, formas, texto) e undo.
//! - [`session`]    — máquina de estados de uma sessão de overlay (zoom, desenho, recorte).
//! - [`timer`]      — temporizador de apresentação (sem espera ativa).
//! - [`hotkey`]     — representação e parsing de atalhos ("Ctrl+1").
//! - [`settings`]   — preferências persistidas em TOML.
//! - [`actions`]    — catálogo de ações e seu estado de implementação.
//! - [`naming`]     — nomes automáticos de arquivos.
//! - [`log`]        — log local mínimo em arquivo.

pub mod actions;
pub mod annotation;
pub mod color;
pub mod geometry;
pub mod hotkey;
pub mod log;
pub mod naming;
pub mod session;
pub mod settings;
pub mod timer;
pub mod zoom;

/// Versão do aplicativo (vem do `Cargo.toml` do workspace).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Nome de exibição.
pub const APP_NAME: &str = "RustZoom";
/// Identificador da aplicação (bundle id no macOS, AppUserModelID no Windows).
pub const APP_ID: &str = "dev.rustzoom.RustZoom";
