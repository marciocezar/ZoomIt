#!/bin/sh
# Remove a instalação por usuário do RustZoom. --purge apaga também
# ~/.config/RustZoom (settings.toml e log).
#
# Uso: sh scripts/release/uninstall-linux.sh [--purge]
set -eu
[ "$(uname -s)" = Linux ] || { echo 'uninstall-linux exige Linux.'; exit 1; }
exec sh "$(dirname "$0")/../../installers/linux/uninstall.sh" "$@"
