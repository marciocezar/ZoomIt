#!/bin/sh
# Compila, assina e instala o RustZoom em /Applications, removendo a versão
# anterior antes.
#
# Uso:
#   sh scripts/release/install-macos.sh [versão] [--reset]
#
#   --reset   zera também a permissão de Gravação de Tela (pede de novo)
#
# Assinatura: se SIGN_IDENTITY não estiver definido, usa o primeiro
# certificado "Apple Development"/"Developer ID Application" do Keychain.
# Com uma identidade estável, a permissão de Gravação de Tela continua valendo
# entre versões (o macOS reconhece o app pelo identificador + equipe, não pelo
# hash do binário). Sem certificado, cai para ad hoc e a permissão é zerada a
# cada instalação, porque o hash muda e a permissão antiga não vale mais.
set -eu
[ "$(uname -s)" = Darwin ] || { echo 'install-macos exige macOS.'; exit 1; }
cd "$(dirname "$0")/../.."

VERSION=0.1.0
RESET=0
for a in "$@"; do
  case "$a" in
    --reset) RESET=1 ;;
    -h|--help) sed -n '2,16p' "$0"; exit 0 ;;
    *) VERSION=$a ;;
  esac
done

if [ -z "${SIGN_IDENTITY:-}" ]; then
  SIGN_IDENTITY=$(security find-identity -v -p codesigning 2>/dev/null \
    | grep -E '"(Apple Development|Developer ID Application):' \
    | head -1 | awk '{print $2}')
fi
if [ -z "$SIGN_IDENTITY" ]; then
  echo '! nenhum certificado de assinatura encontrado: usando ad hoc.'
  echo '  A permissão de Gravação de Tela terá de ser concedida de novo a cada instalação.'
  SIGN_IDENTITY=-
  RESET=1
fi
export SIGN_IDENTITY

if [ "$RESET" = 1 ]; then
  sh scripts/release/uninstall-macos.sh
else
  # Só troca o app; mantém a permissão concedida à identidade estável.
  pkill -x rustzoom 2>/dev/null && sleep 1 || true
  rm -rf /Applications/RustZoom.app
fi

NO_DMG=1 sh scripts/release/package-macos.sh "$VERSION"

echo '> instalando em /Applications'
ditto dist/RustZoom.app /Applications/RustZoom.app
codesign -dr - /Applications/RustZoom.app 2>&1 | sed -n 's/^designated => /  requisito: /p'
open /Applications/RustZoom.app

cat <<'EOF'

RustZoom instalado e aberto (ícone na barra de menus).
Primeira vez: use o zoom (Ctrl+1); o macOS pede a permissão de Gravação de
Tela. Ligue "RustZoom" em Ajustes › Privacidade e Segurança › Gravação de Tela
e depois saia e reabra o RustZoom pelo menu da barra (a permissão só vale para
um processo novo).
EOF
