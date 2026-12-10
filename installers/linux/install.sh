#!/bin/sh
# Instala o RustZoom para o usuário atual (sem sudo), a partir da pasta do
# pacote (rustzoom, rustzoom.desktop, icons/):
#
#   ~/.local/bin/rustzoom
#   ~/.local/share/applications/rustzoom.desktop
#   ~/.local/share/icons/hicolor/<N>x<N>/apps/rustzoom.png
#   ~/.config/autostart/rustzoom.desktop        (com --autostart)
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
[ -x "$SRC/rustzoom" ] || { echo "rustzoom não encontrado em $SRC"; exit 1; }

DATA=${XDG_DATA_HOME:-$HOME/.local/share}
CONF=${XDG_CONFIG_HOME:-$HOME/.config}
BIN=$HOME/.local/bin

# Encerra a instância em execução (se houver) antes de trocar o binário.
if command -v rustzoom >/dev/null 2>&1; then rustzoom --action quit >/dev/null 2>&1 || true; fi
"$SRC/rustzoom" --action quit >/dev/null 2>&1 || true
sleep 1

mkdir -p "$BIN" "$DATA/applications"
install -m 755 "$SRC/rustzoom" "$BIN/rustzoom"
sed "s|^Exec=rustzoom|Exec=$BIN/rustzoom|" "$SRC/rustzoom.desktop" > "$DATA/applications/rustzoom.desktop"
for s in 16 32 64 128 256 512; do
  if [ -f "$SRC/icons/rustzoom_$s.png" ]; then
    mkdir -p "$DATA/icons/hicolor/${s}x${s}/apps"
    install -m 644 "$SRC/icons/rustzoom_$s.png" "$DATA/icons/hicolor/${s}x${s}/apps/rustzoom.png"
  fi
done
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$DATA/applications" >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "$DATA/icons/hicolor" >/dev/null 2>&1 || true

if [ "$AUTOSTART" = 1 ]; then
  mkdir -p "$CONF/autostart"
  cp "$DATA/applications/rustzoom.desktop" "$CONF/autostart/rustzoom.desktop"
  echo "início automático: $CONF/autostart/rustzoom.desktop"
fi

echo "RustZoom instalado em $BIN/rustzoom"
case ":$PATH:" in
  *":$BIN:"*) ;;
  *) echo "! $BIN não está no PATH: adicione-o para usar 'rustzoom --action ...'." ;;
esac
if [ "${XDG_SESSION_TYPE:-}" = wayland ] || [ -n "${WAYLAND_DISPLAY:-}" ]; then
  echo "Sessão Wayland: configure nos atalhos do ambiente gráfico, por exemplo"
  echo "  Ctrl+1 -> $BIN/rustzoom --action zoom    Ctrl+2 -> ... --action draw"
  echo "  Ctrl+6 -> ... --action snip              Ctrl+3 -> ... --action timer"
fi
if [ "$START" = 1 ] && { [ -n "${DISPLAY:-}" ] || [ -n "${WAYLAND_DISPLAY:-}" ]; }; then
  nohup "$BIN/rustzoom" >/dev/null 2>&1 &
  echo "RustZoom iniciado (ícone na bandeja; Ctrl+1 para ampliar)."
fi
