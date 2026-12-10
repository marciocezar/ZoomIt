//! Script de build: no Windows, embute no executável o ícone, o manifest
//! (DPI per-monitor v2, Common Controls v6, sem elevação) e as informações de
//! versão. Em outras plataformas não faz nada.
fn main() {
    println!("cargo:rerun-if-changed=resources/rustzoom.rc");
    println!("cargo:rerun-if-changed=resources/rustzoom.manifest");
    println!("cargo:rerun-if-changed=../../assets/icons/rustzoom.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("resources/rustzoom.rc", embed_resource::NONE)
            .manifest_required()
            .expect("falha ao compilar recursos Windows (rc.exe do Windows SDK é necessário)");
    }
}
