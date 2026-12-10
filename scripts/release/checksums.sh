#!/bin/sh
# Gera dist/SHA256SUMS.txt (verificável com: cd dist && shasum -a 256 -c SHA256SUMS.txt)
set -e
cd "$(dirname "$0")/../.."
[ -d dist ] || { echo 'dist/ não existe: rode make package-macos/package-linux antes.'; exit 1; }
cd dist
set -- $(ls *.zip *.dmg *.tar.gz *.deb 2>/dev/null || true)
[ $# -gt 0 ] || { echo 'Nenhum pacote (.zip/.dmg/.tar.gz/.deb) em dist/.'; exit 1; }
if command -v shasum >/dev/null 2>&1; then
  shasum -a 256 "$@" > SHA256SUMS.txt
else
  sha256sum "$@" > SHA256SUMS.txt
fi
cat SHA256SUMS.txt
