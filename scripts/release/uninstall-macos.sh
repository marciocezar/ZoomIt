#!/bin/sh
# Remove o RustZoom do Mac e zera as permissões de privacidade (TCC) dele.
#
# Uso:
#   sh scripts/release/uninstall-macos.sh            # app + permissões
#   sh scripts/release/uninstall-macos.sh --purge    # também settings.toml, log e caches
#
# Por que zerar as permissões? Um build com assinatura ad hoc muda de hash a
# cada compilação; o macOS guarda a permissão de "Gravação de Tela" presa ao
# hash antigo e continua negando o binário novo, mesmo com a chave ligada nos
# Ajustes. Zerar a entrada faz o sistema perguntar de novo para o app atual.
set -u
[ "$(uname -s)" = Darwin ] || { echo 'uninstall-macos exige macOS.'; exit 1; }

BUNDLE_ID=dev.rustzoom.RustZoom
PURGE=0
for a in "$@"; do
  case "$a" in
    --purge) PURGE=1 ;;
    -h|--help) sed -n '2,11p' "$0"; exit 0 ;;
    *) echo "opção desconhecida: $a"; exit 2 ;;
  esac
done

echo '> encerrando o RustZoom'
pkill -x rustzoom 2>/dev/null && sleep 1
pkill -9 -x rustzoom 2>/dev/null || true

echo "> zerando permissões de privacidade de $BUNDLE_ID"
for svc in ScreenCapture Accessibility ListenEvent PostEvent Microphone AppleEvents; do
  if tccutil reset "$svc" "$BUNDLE_ID" >/dev/null 2>&1; then
    echo "  $svc: ok"
  fi
done

# macOS 15+: a aprovação de Gravação de Tela também fica no replayd, fora do
# banco TCC (o tccutil não limpa). Chaves = bundle id ou caminho do binário.
APPROVALS="$HOME/Library/Group Containers/group.com.apple.replayd/ScreenCaptureApprovals.plist"
if [ -f "$APPROVALS" ]; then
  echo '> limpando aprovações de Gravação de Tela (replayd)'
  if /usr/bin/python3 - "$APPROVALS" 2>/dev/null <<'PY'
import plistlib, sys
p = sys.argv[1]
with open(p, "rb") as f:
    d = plistlib.load(f)
gone = [k for k in list(d) if "rustzoom" in k.lower()]
for k in gone:
    del d[k]
if gone:
    with open(p, "wb") as f:
        plistlib.dump(d, f, fmt=plistlib.FMT_BINARY)
print("  removidas: %d" % len(gone))
PY
  then
    killall replayd 2>/dev/null || true   # relê o arquivo no próximo uso
  else
    echo '  sem acesso ao arquivo. Dê "Acesso Total ao Disco" ao Terminal'
    echo '  (Ajustes › Privacidade e Segurança) e rode de novo, ou remova o'
    echo '  RustZoom na lista de Gravação de Tela com o botão "−".'
  fi
fi

LSREGISTER=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
for app in /Applications/RustZoom.app "$HOME/Applications/RustZoom.app"; do
  if [ -d "$app" ]; then
    echo "> removendo $app"
    "$LSREGISTER" -u "$app" >/dev/null 2>&1 || true
    rm -rf "$app" || { echo "  falhou (tente com sudo)"; }
  fi
done

if [ "$PURGE" = 1 ]; then
  echo '> removendo configurações, log e caches'
  for d in "$HOME/Library/Application Support/RustZoom" \
           "$HOME/Library/Caches/$BUNDLE_ID" \
           "$HOME/Library/Saved Application State/$BUNDLE_ID.savedState" \
           "$HOME/Library/HTTPStorages/$BUNDLE_ID" \
           "$HOME/Library/Preferences/$BUNDLE_ID.plist"; do
    [ -e "$d" ] || continue
    if rm -rf "$d"; then echo "  removido: $d"; else echo "  FALHOU: $d"; fi
  done
  defaults delete "$BUNDLE_ID" >/dev/null 2>&1 || true
  [ -e "$HOME/Library/Application Support/RustZoom" ] \
    && echo '  ! a pasta de configuração ainda existe (feche o RustZoom e rode de novo)'
else
  echo '> configurações mantidas em ~/Library/Application Support/RustZoom (use --purge para apagar)'
fi

cat <<'EOF'

RustZoom removido.
- Se "Iniciar no login" estava ligado, confira Ajustes do Sistema › Geral ›
  Itens de Início e remova uma entrada "RustZoom" que tenha sobrado.
- Em Privacidade e Segurança › Gravação de Tela, uma linha antiga do RustZoom
  pode continuar listada até reabrir os Ajustes; pode removê-la com o botão "−".
EOF
