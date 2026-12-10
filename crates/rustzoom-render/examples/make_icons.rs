//! Gera os ícones do aplicativo em `assets/icons/` a partir do desenho vetorial
//! de `rustzoom_render::icon`.
//!
//! Uso: `cargo run -p rustzoom-render --example make_icons`
use rustzoom_render::icon::{IconVariant, build_ico, icon_png};
use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("rustzoom.ico"),
        build_ico(&[16, 20, 24, 32, 40, 48, 64, 256]),
    )
    .unwrap();
    for s in [16, 32, 64, 128, 256, 512, 1024] {
        std::fs::write(
            dir.join(format!("rustzoom_{s}.png")),
            icon_png(s, IconVariant::Normal),
        )
        .unwrap();
    }
    std::fs::write(
        dir.join("rustzoom_recording_64.png"),
        icon_png(64, IconVariant::Recording),
    )
    .unwrap();
    std::fs::write(
        dir.join("rustzoom_template_44.png"),
        icon_png(44, IconVariant::Template),
    )
    .unwrap();
    println!("ícones gerados em {}", dir.display());
}
