//! Gera os ícones do aplicativo em `assets/icons/` a partir do desenho vetorial
//! de `xoomit_render::icon`.
//!
//! Uso: `cargo run -p xoomit-render --example make_icons`
use xoomit_render::icon::{IconVariant, build_ico, icon_png};
use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("xoomit.ico"),
        build_ico(&[16, 20, 24, 32, 40, 48, 64, 256]),
    )
    .unwrap();
    for s in [16, 32, 64, 128, 256, 512, 1024] {
        std::fs::write(
            dir.join(format!("xoomit_{s}.png")),
            icon_png(s, IconVariant::Normal),
        )
        .unwrap();
    }
    std::fs::write(
        dir.join("xoomit_recording_64.png"),
        icon_png(64, IconVariant::Recording),
    )
    .unwrap();
    std::fs::write(
        dir.join("xoomit_template_44.png"),
        icon_png(44, IconVariant::Template),
    )
    .unwrap();
    println!("ícones gerados em {}", dir.display());
}
