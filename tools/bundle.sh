#!/bin/bash
# Builds dist/Lasso.app (universal: Apple silicon + Intel) and dist/Lasso.zip. Run on macOS.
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
  bins+=("target/$target/release/Lasso")
done

APP=dist/Lasso.app
rm -rf dist
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
lipo -create "${bins[@]}" -output "$APP/Contents/MacOS/Lasso"
sed "s/__VERSION__/$VERSION/g" packaging/Info.plist > "$APP/Contents/Info.plist"

ICONSET="$(mktemp -d)/Lasso.iconset"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
  sips -z $size $size assets/icon.png --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  sips -z $((size * 2)) $((size * 2)) assets/icon.png --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/Lasso.icns"

# Signed with Lasso's own certificate when tools/ci-keychain.sh set it up: then every version is
# the same app to macOS and keeps its Accessibility permission across updates. Otherwise ad-hoc,
# which runs fine but needs the permission granted again after each new build.
sign=(codesign --force --deep --sign "${LASSO_SIGN_IDENTITY:--}" --identifier app.lasso.Lasso)
[ -n "${LASSO_SIGN_KEYCHAIN:-}" ] && sign+=(--keychain "$LASSO_SIGN_KEYCHAIN")
"${sign[@]}" "$APP"
codesign --verify --deep --strict "$APP"
codesign -d -r- "$APP" 2>&1 | grep '^designated' || true
ditto -c -k --keepParent "$APP" dist/Lasso.zip
echo "Built $APP $VERSION"
lipo -info "$APP/Contents/MacOS/Lasso"
