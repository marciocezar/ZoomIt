#!/bin/sh
# Gera dist/SHA256SUMS.txt (verificável com: cd dist && shasum -a 256 -c SHA256SUMS.txt)
set -e
cd "$(dirname "$0")/../.."
[ -d dist ] || { echo 'dist/ não existe: rode make package-macos antes.'; exit 1; }
cd dist
set -- $(ls *.zip *.dmg 2>/dev/null || true)
[ $# -gt 0 ] || { echo 'Nenhum pacote (.zip/.dmg) em dist/.'; exit 1; }
shasum -a 256 "$@" > SHA256SUMS.txt
cat SHA256SUMS.txt
