#!/bin/sh
# Diagnóstico do ambiente Linux para compilar e usar o RustZoom.
# Não altera nada no sistema.
cd "$(dirname "$0")/../.."
ok()   { echo "  [ok]   $1"; }
warn() { echo "  [aviso] $1"; }
bad()  { echo "  [falta] $1"; FAIL=1; }
FAIL=0
has() { command -v "$1" >/dev/null 2>&1; }

echo "Sistema: $(uname -srm)"
[ -r /etc/os-release ] && . /etc/os-release && echo "Distribuição: ${PRETTY_NAME:-?}"

echo "Compilação"
if has cargo; then ok "cargo $(cargo --version | cut -d' ' -f2)"; else bad "Rust (https://rustup.rs)"; fi
if has cc; then ok "linker C (cc)"; else bad "linker C: sudo apt install build-essential (ou gcc)"; fi

echo "Sessão gráfica"
echo "  XDG_SESSION_TYPE=${XDG_SESSION_TYPE:-?} DISPLAY=${DISPLAY:-} WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-}"
if [ -n "${DISPLAY:-}" ]; then ok "X11/XWayland disponível (DISPLAY)"; else bad "DISPLAY vazio: o RustZoom precisa de X11 ou XWayland"; fi
if [ -n "${WAYLAND_DISPLAY:-}" ] || [ "${XDG_SESSION_TYPE:-}" = wayland ]; then
  warn "Wayland: atalhos via 'rustzoom --action ...' nos atalhos do ambiente; captura pelo portal; sem gravação"
fi

echo "Integração (opcional)"
if has busctl && busctl --user list 2>/dev/null | grep -q org.kde.StatusNotifierWatcher; then
  ok "host de bandeja (StatusNotifierWatcher)"
else
  warn "sem host de bandeja detectado (GNOME: extensão AppIndicator)"
fi
if has ffmpeg; then ok "ffmpeg (gravação)"; else warn "ffmpeg ausente: gravação indisponível"; fi
if has fc-match; then ok "fontconfig (fonte do texto: $(fc-match -f '%{family}' 'DejaVu Sans'))"; else warn "fc-match ausente: usa fontes de caminhos fixos"; fi
if has xdg-open; then ok "xdg-open"; else warn "xdg-open ausente: menu 'Abrir pasta' não funciona"; fi
if has xclip || has wl-copy; then ok "xclip/wl-copy (recuo do clipboard)"; else warn "xclip/wl-copy ausentes (o clipboard usa arboard; ok na maioria dos casos)"; fi

echo "Teste E2E headless: sudo apt install xvfb xdotool xclip imagemagick x11-xserver-utils dbus"
exit $FAIL
