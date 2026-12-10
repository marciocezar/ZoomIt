#!/bin/sh
# Valida o backend Linux num container Debian (qualquer host com Docker,
# inclusive um Mac): clippy -D warnings, testes, build e o teste E2E em Xvfb
# (scripts/test/linux-smoke.sh).
#
# Uso:  sh scripts/test/linux-docker.sh [imagem]      (padrão: rust:1-bookworm)
#
# O código é montado em /src; registry e target ficam em volumes Docker
# (rustzoom-cargo, rustzoom-target) para não misturar binários Linux com os do host.
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
IMAGE=${1:-rust:1-bookworm}
command -v docker >/dev/null || { echo "docker não encontrado"; exit 2; }

docker run --rm \
    -v "$ROOT":/src \
    -v rustzoom-cargo:/usr/local/cargo/registry \
    -v rustzoom-target:/target \
    -e CARGO_TARGET_DIR=/target \
    -e CARGO_TERM_COLOR=never \
    -w /src "$IMAGE" sh -euc '
        echo "== dependências de teste (apt)"
        apt-get update -qq
        DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
            xvfb xauth xdotool xclip imagemagick x11-xserver-utils dbus fonts-dejavu-core ffmpeg >/dev/null
        rustup component add clippy rustfmt >/dev/null 2>&1 || true
        echo "== $(uname -sm), $(rustc --version)"
        echo "== clippy"
        cargo clippy --locked --workspace --all-targets -- -D warnings
        echo "== testes"
        cargo test --locked --workspace
        echo "== build"
        cargo build --locked -p rustzoom
        echo "== E2E (Xvfb)"
        sh scripts/test/linux-smoke.sh /target/debug/rustzoom
        echo "== pacotes (tar.gz + .deb) e instalação por usuário"
        sh scripts/release/package-linux.sh 0.1.0
        H=$(mktemp -d)
        PKG=dist/RustZoom-0.1.0-linux-$(uname -m)
        HOME=$H sh "$PKG/install.sh" --no-start --autostart
        test -x "$H/.local/bin/rustzoom"
        test -f "$H/.local/share/applications/rustzoom.desktop"
        test -f "$H/.local/share/icons/hicolor/64x64/apps/rustzoom.png"
        grep -q "^Exec=$H/.local/bin/rustzoom" "$H/.config/autostart/rustzoom.desktop"
        HOME=$H "$H/.local/bin/rustzoom" --version
        HOME=$H sh "$PKG/uninstall.sh" --purge
        test ! -e "$H/.local/bin/rustzoom" && test ! -e "$H/.config/autostart/rustzoom.desktop"
        echo "instalação/remoção por usuário: OK"
        dpkg -i dist/rustzoom_0.1.0_$(dpkg --print-architecture).deb >/dev/null
        rustzoom --version && dpkg -L rustzoom | grep -E "bin/rustzoom|applications|64x64"
        echo "pacote .deb: OK"
    '
