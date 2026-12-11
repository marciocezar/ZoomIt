#!/bin/sh
# Gera os pacotes Linux (tar.gz + .deb) dentro de um container Debian 12, a
# partir de qualquer host com Docker (Mac, Windows). Saída em dist/, igual a
# scripts/release/package-linux.sh.
#
# Uso: sh scripts/release/package-linux-docker.sh [versão] [plataforma]
#   plataforma: linux/amd64 (padrão, x86_64) ou linux/arm64 (aarch64)
# Num Mac Apple Silicon, linux/amd64 roda emulado (mais lento).
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
VERSION=${1:-$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)}
PLATFORM=${2:-linux/amd64}
ARCH=${PLATFORM#linux/}
command -v docker >/dev/null || { echo "docker não encontrado"; exit 2; }
docker info >/dev/null 2>&1 || { echo "o Docker não está rodando"; exit 2; }

echo "> pacotes Linux $VERSION ($PLATFORM) em container"
docker run --rm --platform "$PLATFORM" \
    -v "$ROOT":/src \
    -v xoomit-cargo:/usr/local/cargo/registry \
    -v "xoomit-target-$ARCH":/target \
    -e CARGO_TARGET_DIR=/target \
    -e CARGO_TERM_COLOR=never \
    -w /src rust:1-bookworm sh scripts/release/package-linux.sh "$VERSION"
