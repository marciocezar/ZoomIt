#!/bin/sh
# Prepara o Mac (Apple Silicon) para compilar o RustZoom.
# Só altera a toolchain Rust do usuário; não instala Xcode/Homebrew sozinho.
set -e
[ "$(uname -s)" = Darwin ] || { echo 'Este script exige macOS.'; exit 1; }

if ! xcode-select -p >/dev/null 2>&1; then
  echo 'Xcode Command Line Tools ausente. Instale com (abre um diálogo do sistema):'
  echo '  xcode-select --install'
  exit 1
fi
if ! command -v rustup >/dev/null 2>&1; then
  echo 'rustup não encontrado. Instale pelo site oficial: https://rustup.rs'
  exit 1
fi
echo '> rustup component add rustfmt clippy'
rustup component add rustfmt clippy
echo '> rustup target add aarch64-apple-darwin'
rustup target add aarch64-apple-darwin
echo
echo 'Pronto. Rode "make doctor" para conferir o ambiente.'
