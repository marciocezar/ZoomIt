#!/bin/sh
# Valida o backend Linux num container Debian (qualquer host com Docker,
# inclusive um Mac): clippy -D warnings, testes, build e o teste E2E em Xvfb
# (scripts/test/linux-smoke.sh).
#
# Uso:  sh scripts/test/linux-docker.sh [imagem]      (padrão: rust:1-bookworm)
#
# O código é montado em /src; registry e target ficam em volumes Docker
# (xoomit-cargo, xoomit-target) para não misturar binários Linux com os do host.
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
IMAGE=${1:-rust:1-bookworm}
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)
command -v docker >/dev/null || { echo "docker não encontrado"; exit 2; }

docker run --rm \
    -v "$ROOT":/src \
    -v xoomit-cargo:/usr/local/cargo/registry \
    -v xoomit-target:/target \
    -e CARGO_TARGET_DIR=/target \
    -e CARGO_TERM_COLOR=never \
    -e VERSION="$VERSION" \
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
        cargo build --locked -p xoomit
        echo "== E2E (Xvfb)"
        sh scripts/test/linux-smoke.sh /target/debug/xoomit
        echo "== pacotes (tar.gz + .deb) e instalação por usuário"
        sh scripts/release/package-linux.sh $VERSION
        H=$(mktemp -d)
        PKG=dist/XoomIt-$VERSION-linux-$(uname -m)
        HOME=$H sh "$PKG/install.sh" --no-start --autostart
        test -x "$H/.local/bin/xoomit"
        test -f "$H/.local/share/applications/xoomit.desktop"
        test -f "$H/.local/share/icons/hicolor/64x64/apps/xoomit.png"
        grep -q "^Exec=$H/.local/bin/xoomit" "$H/.config/autostart/xoomit.desktop"
        HOME=$H "$H/.local/bin/xoomit" --version
        HOME=$H sh "$PKG/uninstall.sh" --purge
        test ! -e "$H/.local/bin/xoomit" && test ! -e "$H/.config/autostart/xoomit.desktop"
        echo "instalação/remoção por usuário: OK"
        dpkg -i dist/xoomit_${VERSION}_$(dpkg --print-architecture).deb >/dev/null
        xoomit --version && dpkg -L xoomit | grep -E "bin/xoomit|applications|64x64"
        echo "pacote .deb: OK"
    '
