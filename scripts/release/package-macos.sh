#!/bin/sh
# Gera dist/XoomIt.app, dist/XoomIt-<versão>-macos-arm64.zip e (opcional) .dmg
#
# Variáveis de ambiente:
#   SIGN_IDENTITY   identidade do codesign (padrão "-": assinatura ad hoc local)
#   NOTARY_PROFILE  perfil do `xcrun notarytool store-credentials`; se definido,
#                   envia para notarização e grampeia (exige Developer ID)
#   NO_DMG=1        não gera o .dmg
set -eu
VERSION=${1:-0.1.0}
[ "$(uname -s)" = Darwin ] || { echo 'package-macos exige macOS.'; exit 1; }
cd "$(dirname "$0")/../.."
ROOT=$(pwd)
TARGET=aarch64-apple-darwin

echo "> cargo build --release -p xoomit --target $TARGET"
cargo build --release -p xoomit --target "$TARGET"

APP="$ROOT/dist/XoomIt.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "target/$TARGET/release/xoomit" "$APP/Contents/MacOS/xoomit"
sed "s/@VERSION@/$VERSION/g" installers/macos/Info.plist > "$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist"

# Ícone .icns a partir dos PNGs originais de assets/icons.
ICONSET="$ROOT/dist/XoomIt.iconset"
rm -rf "$ICONSET"; mkdir -p "$ICONSET"
I=assets/icons
cp $I/xoomit_16.png   "$ICONSET/icon_16x16.png"
cp $I/xoomit_32.png   "$ICONSET/icon_16x16@2x.png"
cp $I/xoomit_32.png   "$ICONSET/icon_32x32.png"
cp $I/xoomit_64.png   "$ICONSET/icon_32x32@2x.png"
cp $I/xoomit_128.png  "$ICONSET/icon_128x128.png"
cp $I/xoomit_256.png  "$ICONSET/icon_128x128@2x.png"
cp $I/xoomit_256.png  "$ICONSET/icon_256x256.png"
cp $I/xoomit_512.png  "$ICONSET/icon_256x256@2x.png"
cp $I/xoomit_512.png  "$ICONSET/icon_512x512.png"
cp $I/xoomit_1024.png "$ICONSET/icon_512x512@2x.png"
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/XoomIt.icns"
rm -rf "$ICONSET"

IDENTITY=${SIGN_IDENTITY:--}
if [ "$IDENTITY" = "-" ]; then
  echo '> codesign ad hoc (uso local; o Gatekeeper avisará em outros Macs)'
  codesign --force --sign - "$APP"
else
  echo "> codesign com '$IDENTITY' (hardened runtime)"
  # Carimbo de tempo da Apple só é exigido (e só funciona online) para notarizar.
  if [ -n "${NOTARY_PROFILE:-}" ]; then TS=--timestamp; else TS=--timestamp=none; fi
  codesign --force --options runtime $TS --sign "$IDENTITY" "$APP"
fi
codesign --verify --strict --verbose=2 "$APP"

ZIP="$ROOT/dist/XoomIt-$VERSION-macos-arm64.zip"
rm -f "$ZIP"
ditto -c -k --keepParent "$APP" "$ZIP"

if [ -n "${NOTARY_PROFILE:-}" ]; then
  echo '> notarização (Apple notary service)'
  xcrun notarytool submit "$ZIP" --keychain-profile "$NOTARY_PROFILE" --wait
  xcrun stapler staple "$APP"
  rm -f "$ZIP"; ditto -c -k --keepParent "$APP" "$ZIP"
fi

if [ "${NO_DMG:-0}" != 1 ]; then
  DMG="$ROOT/dist/XoomIt-$VERSION-macos-arm64.dmg"
  STAGE="$ROOT/dist/dmg-stage"
  rm -rf "$STAGE" "$DMG"; mkdir -p "$STAGE"
  cp -R "$APP" "$STAGE/"
  ln -s /Applications "$STAGE/Applications"
  hdiutil create -volname "XoomIt $VERSION" -srcfolder "$STAGE" -ov -format UDZO "$DMG"
  rm -rf "$STAGE"
  echo "DMG: $DMG"
fi
echo "App: $APP"
echo "ZIP: $ZIP"
