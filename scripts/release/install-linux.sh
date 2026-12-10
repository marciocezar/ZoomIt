#!/bin/sh
# Compila (release), monta o pacote e instala o RustZoom para o usuário atual
# em ~/.local (sem sudo), encerrando a versão anterior antes.
#
# Uso: sh scripts/release/install-linux.sh [versão] [--autostart]
set -eu
[ "$(uname -s)" = Linux ] || { echo 'install-linux exige Linux.'; exit 1; }
cd "$(dirname "$0")/../.."
VERSION=0.1.0
EXTRA=
for a in "$@"; do
  case "$a" in
    --autostart) EXTRA=--autostart ;;
    -h|--help) sed -n '2,5p' "$0"; exit 0 ;;
    *) VERSION=$a ;;
  esac
done
NO_DEB=1 sh scripts/release/package-linux.sh "$VERSION"
sh "dist/RustZoom-$VERSION-linux-$(uname -m)/install.sh" $EXTRA
