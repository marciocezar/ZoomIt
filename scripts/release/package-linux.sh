#!/bin/sh
# Gera os pacotes Linux em dist/:
#   XoomIt-<versão>-linux-<arch>/          pasta do pacote (binário, .desktop, ícones, install.sh)
#   XoomIt-<versão>-linux-<arch>.tar.gz    instalação por usuário: tar xzf ... && sh install.sh
#   xoomit_<versão>_<debarch>.deb          se dpkg-deb existir (Debian/Ubuntu)
#
# Uso: sh scripts/release/package-linux.sh [versão]
#   NO_DEB=1    não gera o .deb
#   NO_BUILD=1  usa o binário já compilado em target/release
set -eu
VERSION=${1:-0.1.0}
[ "$(uname -s)" = Linux ] || { echo 'package-linux exige um host Linux (ou: make test-linux-docker).'; exit 1; }
cd "$(dirname "$0")/../.."
ROOT=$(pwd)
ARCH=$(uname -m)
TARGET_DIR=${CARGO_TARGET_DIR:-$ROOT/target}

if [ -z "${NO_BUILD:-}" ]; then
  echo "> cargo build --release -p xoomit"
  cargo build --release --locked -p xoomit
fi
BINARY="$TARGET_DIR/release/xoomit"
[ -x "$BINARY" ] || { echo "binário não encontrado: $BINARY"; exit 1; }

NAME="XoomIt-$VERSION-linux-$ARCH"
STAGE="$ROOT/dist/$NAME"
rm -rf "$STAGE"
mkdir -p "$STAGE/icons"
install -m 755 "$BINARY" "$STAGE/xoomit"
install -m 644 installers/linux/xoomit.desktop "$STAGE/xoomit.desktop"
install -m 755 installers/linux/install.sh "$STAGE/install.sh"
install -m 755 installers/linux/uninstall.sh "$STAGE/uninstall.sh"
for s in 16 32 64 128 256 512; do
  install -m 644 "assets/icons/xoomit_$s.png" "$STAGE/icons/xoomit_$s.png"
done
install -m 644 LICENSE "$STAGE/LICENSE"
cat > "$STAGE/LEIA-ME.txt" <<EOF
XoomIt $VERSION para Linux ($ARCH)

Instalar (por usuário, sem sudo):   sh install.sh [--autostart]
Remover:                            sh uninstall.sh [--purge]

Requisitos: sessão X11 ou Wayland com XWayland. Opcionais: ffmpeg (gravação),
xclip ou wl-clipboard (recuo do clipboard), extensão AppIndicator no GNOME (bandeja).
No Wayland, associe "xoomit --action zoom|draw|snip|timer" aos atalhos do ambiente.
Ajuda: xoomit --help
EOF

tar -C "$ROOT/dist" -czf "$ROOT/dist/$NAME.tar.gz" "$NAME"
echo "pacote: dist/$NAME.tar.gz"

if [ -z "${NO_DEB:-}" ] && command -v dpkg-deb >/dev/null 2>&1; then
  DEBARCH=$(dpkg --print-architecture)
  DEB="$ROOT/dist/deb-$DEBARCH"
  rm -rf "$DEB"
  mkdir -p "$DEB/DEBIAN" "$DEB/usr/bin" "$DEB/usr/share/applications" "$DEB/usr/share/doc/xoomit"
  install -m 755 "$BINARY" "$DEB/usr/bin/xoomit"
  install -m 644 installers/linux/xoomit.desktop "$DEB/usr/share/applications/xoomit.desktop"
  install -m 644 LICENSE "$DEB/usr/share/doc/xoomit/copyright"
  for s in 16 32 64 128 256 512; do
    mkdir -p "$DEB/usr/share/icons/hicolor/${s}x${s}/apps"
    install -m 644 "assets/icons/xoomit_$s.png" "$DEB/usr/share/icons/hicolor/${s}x${s}/apps/xoomit.png"
  done
  SIZE=$(du -sk "$DEB/usr" | cut -f1)
  cat > "$DEB/DEBIAN/control" <<EOF
Package: xoomit
Version: $VERSION
Section: utils
Priority: optional
Architecture: $DEBARCH
Installed-Size: $SIZE
Maintainer: XoomIt contributors <noreply@localhost>
Recommends: fontconfig, xdg-utils
Suggests: ffmpeg, xclip | wl-clipboard, libcanberra-gtk3-module
Description: zoom, anotação, captura e temporizador para apresentações
 Aplicativo de bandeja inspirado nas funcionalidades do Sysinternals ZoomIt,
 escrito em Rust. Funciona em X11 e no Wayland via XWayland.
EOF
  dpkg-deb --root-owner-group --build "$DEB" "$ROOT/dist/xoomit_${VERSION}_$DEBARCH.deb" >/dev/null
  rm -rf "$DEB"
  echo "pacote: dist/xoomit_${VERSION}_$DEBARCH.deb"
fi
