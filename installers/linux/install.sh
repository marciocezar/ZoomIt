#!/bin/sh
# Instala o XoomIt para o usuário atual (sem sudo), a partir da pasta do
# pacote (xoomit, xoomit.desktop, icons/):
#
#   ~/.local/bin/xoomit
#   ~/.local/share/applications/xoomit.desktop
#   ~/.local/share/icons/hicolor/<N>x<N>/apps/xoomit.png
#   ~/.config/autostart/xoomit.desktop        (com --autostart)
#
# Uso: sh install.sh [--autostart] [--no-start]
set -eu
SRC=$(cd "$(dirname "$0")" && pwd)
AUTOSTART=0
START=1
for a in "$@"; do
  case "$a" in
    --autostart) AUTOSTART=1 ;;
    --no-start) START=0 ;;
    -h|--help) sed -n '2,11p' "$0"; exit 0 ;;
    *) echo "opção desconhecida: $a"; exit 2 ;;
  esac
done
[ -x "$SRC/xoomit" ] || { echo "xoomit não encontrado em $SRC"; exit 1; }

DATA=${XDG_DATA_HOME:-$HOME/.local/share}
CONF=${XDG_CONFIG_HOME:-$HOME/.config}
BIN=$HOME/.local/bin

# Encerra a instância em execução (se houver) antes de trocar o binário.
if command -v xoomit >/dev/null 2>&1; then xoomit --action quit >/dev/null 2>&1 || true; fi
"$SRC/xoomit" --action quit >/dev/null 2>&1 || true
sleep 1

mkdir -p "$BIN" "$DATA/applications"
install -m 755 "$SRC/xoomit" "$BIN/xoomit"
sed "s|^Exec=xoomit|Exec=$BIN/xoomit|" "$SRC/xoomit.desktop" > "$DATA/applications/xoomit.desktop"
for s in 16 32 64 128 256 512; do
  if [ -f "$SRC/icons/xoomit_$s.png" ]; then
    mkdir -p "$DATA/icons/hicolor/${s}x${s}/apps"
    install -m 644 "$SRC/icons/xoomit_$s.png" "$DATA/icons/hicolor/${s}x${s}/apps/xoomit.png"
  fi
done
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$DATA/applications" >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "$DATA/icons/hicolor" >/dev/null 2>&1 || true

if [ "$AUTOSTART" = 1 ]; then
  mkdir -p "$CONF/autostart"
  cp "$DATA/applications/xoomit.desktop" "$CONF/autostart/xoomit.desktop"
  echo "início automático: $CONF/autostart/xoomit.desktop"
fi

echo "XoomIt instalado em $BIN/xoomit"
case ":$PATH:" in
  *":$BIN:"*) ;;
  *) echo "! $BIN não está no PATH: adicione-o para usar 'xoomit --action ...'." ;;
esac
if [ "${XDG_SESSION_TYPE:-}" = wayland ] || [ -n "${WAYLAND_DISPLAY:-}" ]; then
  echo "Sessão Wayland: configure nos atalhos do ambiente gráfico, por exemplo"
  echo "  Ctrl+1 -> $BIN/xoomit --action zoom    Ctrl+2 -> ... --action draw"
  echo "  Ctrl+6 -> ... --action snip              Ctrl+3 -> ... --action timer"
fi
if [ "$START" = 1 ] && { [ -n "${DISPLAY:-}" ] || [ -n "${WAYLAND_DISPLAY:-}" ]; }; then
  nohup "$BIN/xoomit" >/dev/null 2>&1 &
  echo "XoomIt iniciado (ícone na bandeja; Ctrl+1 para ampliar)."
fi
