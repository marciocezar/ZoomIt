#!/bin/sh
# Diagnóstico do host macOS para o RustZoom (somente leitura).
# Sai com código 1 se faltar algo obrigatório.
missing=0

show() { # nome valor obrigatorio(0/1)
  if [ -z "$2" ]; then
    if [ "$3" = 1 ]; then printf '  %-26s FALTA (obrigatório)\n' "$1"; missing=$((missing + 1));
    else printf '  %-26s ausente (opcional)\n' "$1"; fi
  else
    printf '  %-26s %s\n' "$1" "$2"
  fi
}
first() { "$@" 2>&1 | head -n 1; }
has() { command -v "$1" >/dev/null 2>&1; }

echo 'RustZoom - diagnóstico do host macOS'
[ "$(uname -s)" = Darwin ] || { echo 'Este script exige macOS.'; exit 1; }
show 'macOS' "$(sw_vers -productVersion) ($(sw_vers -buildVersion))" 1
arch=$(uname -m)
show 'Arquitetura' "$arch" 1
[ "$arch" = arm64 ] || echo '  aviso: o alvo principal é Apple Silicon (arm64).'

echo 'Xcode Command Line Tools'
show 'xcode-select' "$(xcode-select -p 2>/dev/null)" 1
show 'clang' "$(has clang && first clang --version)" 1
show 'codesign' "$(command -v codesign)" 1
show 'iconutil' "$(command -v iconutil)" 1
show 'hdiutil (DMG)' "$(command -v hdiutil)"
show 'notarytool' "$(xcrun --find notarytool 2>/dev/null)"

echo 'Rust'
show 'rustc' "$(has rustc && first rustc --version)" 1
show 'cargo' "$(has cargo && first cargo --version)" 1
show 'targets' "$(has rustup && rustup target list --installed | tr '\n' ' ')"
show 'clippy' "$(has cargo && first cargo clippy --version)"

echo 'Outros'
show 'Homebrew' "$(has brew && first brew --version)"
show 'git' "$(has git && first git --version)"
show 'python3' "$(has python3 && first python3 --version)"
d=/Applications/draw.io.app/Contents/MacOS/draw.io
[ -x "$d" ] && show 'draw.io Desktop' "$d" || show 'draw.io Desktop' ''

echo
if [ "$missing" -gt 0 ]; then
  echo "$missing item(ns) obrigatório(s) ausente(s). Veja docs/development/Setup_macOS.md"
  exit 1
fi
echo 'Ambiente pronto para compilar o RustZoom.'
