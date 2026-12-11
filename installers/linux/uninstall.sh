#!/bin/sh
# Remove a instalação por usuário do XoomIt (ver install.sh).
#
# Uso: sh uninstall.sh [--purge]
#   --purge  apaga também ~/.config/XoomIt (settings.toml e log).
#            Capturas e gravações (Imagens/Vídeos/XoomIt) nunca são apagadas.
set -eu
PURGE=0
for a in "$@"; do
  case "$a" in
    --purge) PURGE=1 ;;
    -h|--help) sed -n '2,7p' "$0"; exit 0 ;;
    *) echo "opção desconhecida: $a"; exit 2 ;;
  esac
done
DATA=${XDG_DATA_HOME:-$HOME/.local/share}
CONF=${XDG_CONFIG_HOME:-$HOME/.config}
BIN=$HOME/.local/bin

[ -x "$BIN/xoomit" ] && "$BIN/xoomit" --action quit >/dev/null 2>&1 || true
pkill -x xoomit 2>/dev/null || true

rm -f "$BIN/xoomit" "$DATA/applications/xoomit.desktop" "$CONF/autostart/xoomit.desktop"
for s in 16 32 64 128 256 512; do
  rm -f "$DATA/icons/hicolor/${s}x${s}/apps/xoomit.png"
done
rm -f "${XDG_RUNTIME_DIR:-/tmp}/xoomit.sock"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$DATA/applications" >/dev/null 2>&1 || true

if [ "$PURGE" = 1 ]; then
  rm -rf "$CONF/XoomIt"
  echo "configuração removida ($CONF/XoomIt)"
fi
echo "XoomIt removido."
