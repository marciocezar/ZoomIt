#!/bin/sh
# Teste E2E do backend Linux num servidor X virtual (Xvfb), sem tocar na
# sessão gráfica do usuário. Usa xdotool para teclado/mouse e ImageMagick
# para conferir as CORES do que aparece na tela e do que é salvo/copiado.
#
# Uso:  sh scripts/test/linux-smoke.sh [caminho/do/rustzoom]
# Requer: Xvfb xdotool xclip imagemagick dbus (dbus-run-session)
#
# Cores esperadas = paleta do núcleo: R = vermelho #E61E1E, G = verde #14AA28.
# Uma troca de canais (o bug ARGB×BGRA do macOS) apareceria como #1E1EE6 e o
# fundo #3366CC como #CC6633.
set -eu

BIN=$(cd "$(dirname "${1:-target/debug/rustzoom}")" && pwd)/$(basename "${1:-target/debug/rustzoom}")
WORK=$(mktemp -d)
DISP=:${SMOKE_DISPLAY:-97}
PASS=0
FAIL=0

ok()   { PASS=$((PASS + 1)); echo "  ok   $1"; }
bad()  { FAIL=$((FAIL + 1)); echo "  FALHA $1"; }
check() { if eval "$2"; then ok "$1"; else bad "$1"; fi; }

# Cor (#RRGGBB) de um pixel de um arquivo de imagem.
pixel() { convert "$1" -crop "1x1+$2+$3" -depth 8 txt:- | grep -o '#[0-9A-F]\{6\}' | head -1; }
shot()  { import -display "$DISP" -window root "$1"; }

cleanup() {
    [ -n "${APP:-}" ] && kill "$APP" 2>/dev/null || true
    [ -n "${BGWIN:-}" ] && kill "$BGWIN" 2>/dev/null || true
    [ -n "${XVFB:-}" ] && kill "$XVFB" 2>/dev/null || true
}
trap cleanup EXIT INT TERM

for t in Xvfb xdotool xclip convert import display identify dbus-run-session; do
    command -v "$t" >/dev/null || { echo "falta a ferramenta: $t"; exit 2; }
done

Xvfb "$DISP" -screen 0 1280x720x24 -nolisten tcp >/dev/null 2>&1 &
XVFB=$!
sleep 1
export DISPLAY="$DISP"
# Ambiente isolado: configuração, capturas e socket dentro de $WORK.
export HOME="$WORK/home" XDG_CONFIG_HOME="$WORK/home/.config" XDG_RUNTIME_DIR="$WORK/run"
unset WAYLAND_DISPLAY XDG_SESSION_TYPE || true
mkdir -p "$HOME" "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
# Fundo conhecido: azul #3366CC com um quadrado amarelo 40x40 no centro
# numa janela comum em 0,0 (no Xvfb o xsetroot/`display -window root` não
# mantêm o fundo da raiz).
BG='#3366CC'
YELLOW='#FFD700'
convert -size 1280x720 "xc:$BG" -fill "$YELLOW" -draw 'rectangle 620,340 659,379' "$WORK/bg.png"
display -immutable -borderwidth 0 -geometry +0+0 "$WORK/bg.png" &
BGWIN=$!
sleep 1.5
RED='#E61E1E'
GREEN='#14AA28'

echo "== 1. formato de pixel (PutImage -> GetImage)"
if "$BIN" --selftest-pixels; then ok "selftest de pixels"; else bad "selftest de pixels"; fi

echo "== 2. inicia o app (bandeja ausente no Xvfb é esperado)"
dbus-run-session -- "$BIN" >"$WORK/stdout.txt" 2>&1 &
APP=$!
sleep 2
check "processo em execução" "kill -0 $APP"
check "socket de controle criado" "[ -S '$XDG_RUNTIME_DIR/rustzoom.sock' ]"
check "segunda instância recusada" "! '$BIN' >/dev/null 2>&1"
check "settings.toml criado em ~/.config/RustZoom" "[ -f '$XDG_CONFIG_HOME/RustZoom/settings.toml' ]"

echo "== 3. Ctrl+2 (atalho global X11): desenhar em vermelho e salvar"
xdotool key ctrl+2
sleep 1
xdotool mousemove 100 100 mousedown 1
for x in 150 200 250 300 350 400; do xdotool mousemove "$x" 100; done
xdotool mouseup 1
sleep 0.5
shot "$WORK/draw.png"
check "traço vermelho na tela ($(pixel "$WORK/draw.png" 250 100))" "[ '$(pixel "$WORK/draw.png" 250 100)' = '$RED' ]"
check "fundo preservado, sem troca R/B ($(pixel "$WORK/draw.png" 800 500))" "[ '$(pixel "$WORK/draw.png" 800 500)' = '$BG' ]"
xdotool key g
xdotool mousemove 100 200 mousedown 1 mousemove 200 200 mousemove 300 200 mouseup 1
sleep 0.3
shot "$WORK/draw2.png"
check "traço verde (tecla G) ($(pixel "$WORK/draw2.png" 200 200))" "[ '$(pixel "$WORK/draw2.png" 200 200)' = '$GREEN' ]"
xdotool key ctrl+s
sleep 1
SAVED=$(ls "$HOME"/Pictures/RustZoom/*.png 2>/dev/null | head -1 || true)
check "Ctrl+S salvou PNG" "[ -n '$SAVED' ]"
if [ -n "$SAVED" ]; then
    check "PNG salvo: vermelho ($(pixel "$SAVED" 250 100))" "[ '$(pixel "$SAVED" 250 100)' = '$RED' ]"
    check "PNG salvo: fundo ($(pixel "$SAVED" 800 500))" "[ '$(pixel "$SAVED" 800 500)' = '$BG' ]"
fi
xdotool key ctrl+z
sleep 0.3
shot "$WORK/undo.png"
check "Ctrl+Z desfez o traço verde" "[ '$(pixel "$WORK/undo.png" 200 200)' = '$BG' ]"
xdotool key Escape
sleep 0.5
shot "$WORK/after.png"
check "Esc fechou o overlay" "[ '$(pixel "$WORK/after.png" 250 100)' = '$BG' ]"

echo "== 4. rustzoom --action snip: recorte para o clipboard"
"$BIN" --action snip
sleep 1
xdotool mousemove 50 50 mousedown 1 mousemove 150 100 mousemove 250 150 mouseup 1
sleep 1
check "clipboard oferece image/png" "xclip -selection clipboard -t TARGETS -o 2>/dev/null | grep -q image/png"
xclip -selection clipboard -t image/png -o >"$WORK/clip.png" 2>/dev/null || true
if [ -s "$WORK/clip.png" ]; then
    check "recorte com 200x100 ($(identify -format '%wx%h' "$WORK/clip.png"))" "[ '$(identify -format '%wx%h' "$WORK/clip.png")' = '200x100' ]"
    check "cor do recorte = fundo ($(pixel "$WORK/clip.png" 10 10))" "[ '$(pixel "$WORK/clip.png" 10 10)' = '$BG' ]"
else
    bad "clipboard vazio"
fi

echo "== 5. Ctrl+1 zoom + roda; Ctrl+3 temporizador"
shot "$WORK/before-zoom.png"
check "antes do zoom: (680,360) é fundo" "[ '$(pixel "$WORK/before-zoom.png" 680 360)' = '$BG' ]"
xdotool mousemove 640 360 key ctrl+1
sleep 1
xdotool click 4
sleep 0.7
shot "$WORK/zoom.png"
check "zoom ampliou o quadrado amarelo: (680,360) = $(pixel "$WORK/zoom.png" 680 360)" "[ '$(pixel "$WORK/zoom.png" 680 360)' = '$YELLOW' ]"
check "zoom: borda continua azul ($(pixel "$WORK/zoom.png" 100 100))" "[ '$(pixel "$WORK/zoom.png" 100 100)' = '$BG' ]"
xdotool key ctrl+1
sleep 0.5
xdotool key ctrl+3
sleep 1
shot "$WORK/timer.png"
check "temporizador desenhou algo diferente do fundo" "[ '$(convert "$WORK/timer.png" -format '%k' info:)' -gt 1 ]"
xdotool key Escape
sleep 0.5

if command -v ffmpeg >/dev/null && command -v ffprobe >/dev/null; then
    echo "== 5b. gravação: Ctrl+5 (tela) e Ctrl+Shift+5 (região) com ffmpeg x11grab"
    xdotool key ctrl+5
    sleep 3
    xdotool key ctrl+5
    sleep 4
    REC=$(ls "$HOME"/Videos/RustZoom/*.mp4 2>/dev/null | head -1 || true)
    check "MP4 da tela gravado" "[ -n '$REC' ]"
    if [ -n "$REC" ]; then
        DIM=$(ffprobe -v error -select_streams v:0 -show_entries stream=codec_name,width,height -of csv=p=0 "$REC")
        check "MP4 h264 1280x720 ($DIM)" "[ '$DIM' = 'h264,1280,720' ]"
    fi
    xdotool key ctrl+shift+5
    sleep 1
    xdotool mousemove 101 101 mousedown 1 mousemove 300 200 mousemove 501 301 mouseup 1
    sleep 3
    xdotool key ctrl+shift+5
    sleep 4
    REC2=$(ls -t "$HOME"/Videos/RustZoom/*.mp4 2>/dev/null | head -1 || true)
    if [ -n "$REC2" ] && [ "$REC2" != "$REC" ]; then
        DIM=$(ffprobe -v error -select_streams v:0 -show_entries stream=width,height -of csv=p=0 "$REC2")
        check "MP4 da região 400x200, dimensões pares ($DIM)" "[ '$DIM' = '400,200' ]"
    else
        bad "MP4 da região não gravado"
    fi
else
    echo "== 5b. gravação: ffmpeg/ffprobe ausentes, pulando"
fi

echo "== 6. encerramento por --action quit"
"$BIN" --action quit
sleep 1
check "processo encerrado" "! kill -0 $APP 2>/dev/null"
check "socket removido" "[ ! -e '$XDG_RUNTIME_DIR/rustzoom.sock' ]"
LOG="$XDG_CONFIG_HOME/RustZoom/rustzoom.log"
check "log sem ERROR" "! grep -q 'ERROR' '$LOG'"
check "log sem erro X11 assíncrono" "! grep -q 'erro assíncrono' '$LOG'"

echo
echo "log: $LOG"
sed 's/^/  | /' "$LOG" | tail -20
echo "resultado: $PASS ok, $FAIL falhas (artefatos em $WORK)"
[ "$FAIL" -eq 0 ]
