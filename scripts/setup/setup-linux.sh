#!/bin/sh
# Prepara o Linux para compilar o XoomIt.
#
# Uso: sh scripts/setup/setup-linux.sh [--deps]
#   (sem opções)  só altera a toolchain Rust do usuário; mostra o comando dos pacotes do sistema
#   --deps        instala também os pacotes do sistema (apt, dnf ou pacman; usa sudo)
set -eu
[ "$(uname -s)" = Linux ] || { echo 'Este script exige Linux.'; exit 1; }

DEPS=
for a in "$@"; do
  case "$a" in
    --deps) DEPS=1 ;;
    -h|--help) sed -n '2,6p' "$0"; exit 0 ;;
    *) echo "opção desconhecida: $a (use --deps)"; exit 2 ;;
  esac
done
has() { command -v "$1" >/dev/null 2>&1; }

# Linker C, uso (ffmpeg, fontconfig, xdg-utils) e E2E headless (make smoke-linux).
if has apt-get; then
  UPDATE='apt-get update'
  INSTALL='apt-get install -y build-essential ffmpeg fontconfig xdg-utils xvfb xdotool xclip imagemagick dbus'
elif has dnf; then
  UPDATE=
  # O ffmpeg com libx264 vem do RPM Fusion, que este script não habilita.
  INSTALL='dnf install -y gcc fontconfig xdg-utils xorg-x11-server-Xvfb xdotool xclip ImageMagick dbus-daemon'
elif has pacman; then
  UPDATE=
  INSTALL='pacman -S --needed --noconfirm base-devel ffmpeg fontconfig xdg-utils xorg-server-xvfb xdotool xclip imagemagick dbus'
else
  UPDATE=
  INSTALL=
fi
SUDO=
[ "$(id -u)" -eq 0 ] || SUDO='sudo '

if [ -n "$DEPS" ]; then
  [ -n "$INSTALL" ] || { echo 'Gerenciador de pacotes não suportado (apt, dnf ou pacman). Veja docs/development/Setup_Linux.md'; exit 1; }
  if [ -n "$UPDATE" ]; then
    echo "> $SUDO$UPDATE"
    $SUDO$UPDATE
  fi
  echo "> $SUDO$INSTALL"
  $SUDO$INSTALL
elif [ -n "$INSTALL" ]; then
  echo 'Pacotes do sistema (instale com "make setup-linux DEPS=1" ou manualmente):'
  echo "  $SUDO$INSTALL"
fi
if has dnf && ! has ffmpeg; then
  echo 'Gravação no Fedora: habilite o RPM Fusion e instale o ffmpeg (https://rpmfusion.org).'
fi

if ! has cc; then
  echo 'Linker C (cc) ausente. Rode: make setup-linux DEPS=1'
  exit 1
fi
if ! has rustup; then
  echo 'rustup não encontrado. Instale pelo site oficial: https://rustup.rs'
  exit 1
fi
echo '> rustup component add rustfmt clippy'
rustup component add rustfmt clippy
echo
echo 'Pronto. Rode "make doctor" para conferir o ambiente.'
