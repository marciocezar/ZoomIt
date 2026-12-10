#!/bin/sh
# Valida o XML de diagrams/drawio/*.drawio e exporta para diagrams/png/ (draw.io Desktop).
set -eu
cd "$(dirname "$0")/../.."
DRAWIO=${DRAWIO:-}
for c in "$DRAWIO" /Applications/draw.io.app/Contents/MacOS/draw.io "$(command -v drawio 2>/dev/null || true)"; do
  if [ -n "$c" ] && [ -x "$c" ]; then DRAWIO=$c; break; fi
done
[ -n "$DRAWIO" ] && [ -x "$DRAWIO" ] || { echo 'draw.io Desktop não encontrado (defina DRAWIO=...)'; exit 1; }
mkdir -p diagrams/png
n=0
for f in diagrams/drawio/*.drawio; do
  if command -v xmllint >/dev/null 2>&1; then xmllint --noout "$f"; fi
  out="diagrams/png/$(basename "$f" .drawio).png"
  "$DRAWIO" --export --format png --scale 1.5 --border 16 --output "$out" "$f"
  [ -s "$out" ] || { echo "Falha ao exportar $f"; exit 1; }
  n=$((n + 1))
done
echo "$n diagramas validados e exportados."
