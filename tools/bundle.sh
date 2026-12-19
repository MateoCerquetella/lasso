#!/bin/bash
# Builds dist/Patina.app (universal: Apple silicon + Intel) and dist/Patina.zip. Run on macOS.
# TARGETS="x86_64-apple-darwin" tools/bundle.sh   builds one architecture only.
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
export MACOSX_DEPLOYMENT_TARGET=11.0
TARGETS="${TARGETS:-aarch64-apple-darwin x86_64-apple-darwin}"

bins=()
for target in $TARGETS; do
  command -v rustup >/dev/null && rustup target add "$target" >/dev/null
  cargo build --release --target "$target"
  bins+=("target/$target/release/patina")
done

APP=dist/Patina.app
rm -rf dist
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
lipo -create "${bins[@]}" -output "$APP/Contents/MacOS/patina"
sed "s/__VERSION__/$VERSION/g" packaging/Info.plist > "$APP/Contents/Info.plist"

ICONSET="$(mktemp -d)/Patina.iconset"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
  sips -z $size $size assets/icon.png --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  sips -z $((size * 2)) $((size * 2)) assets/icon.png --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/Patina.icns"

# Ad-hoc signature: enough to run locally. Accessibility must be re-granted after each new build.
codesign --force --deep --sign - --identifier app.patina.Patina "$APP"
ditto -c -k --keepParent "$APP" dist/Patina.zip
echo "Built $APP $VERSION"
lipo -info "$APP/Contents/MacOS/patina"
