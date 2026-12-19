#!/bin/bash
# CI: puts Lasso's signing certificate (repo secrets LASSO_SIGN_P12, base64, and LASSO_SIGN_PASSWORD,
# passed in as P12 and PASSWORD) into a throwaway keychain and tells tools/bundle.sh to sign with it.
# Every release signed by the same certificate is the same app to macOS, so the Accessibility
# permission survives updates. Without the secrets, builds get an ad-hoc signature.
set -euo pipefail
if [ -z "${P12:-}" ]; then
  echo "No signing certificate: this build gets an ad-hoc signature."
  exit 0
fi
KEYCHAIN="$RUNNER_TEMP/lasso-signing.keychain-db"
KEYCHAIN_PASSWORD=$(openssl rand -hex 24)
P12_FILE="$RUNNER_TEMP/lasso.p12"
trap 'rm -f "$P12_FILE"' EXIT
printf '%s' "$P12" | base64 --decode > "$P12_FILE"
security create-keychain -p "$KEYCHAIN_PASSWORD" "$KEYCHAIN"
security set-keychain-settings -lut 21600 "$KEYCHAIN"
security unlock-keychain -p "$KEYCHAIN_PASSWORD" "$KEYCHAIN"
security import "$P12_FILE" -k "$KEYCHAIN" -P "$PASSWORD" -T /usr/bin/codesign >/dev/null
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$KEYCHAIN_PASSWORD" "$KEYCHAIN" >/dev/null
# shellcheck disable=SC2046
security list-keychains -d user -s "$KEYCHAIN" $(security list-keychains -d user | tr -d '"')
HASH=$(security find-certificate -c "Lasso Self-Signed" -Z "$KEYCHAIN" | awk '/SHA-1/ { print $NF }')
[ -n "$HASH" ] || { echo "The certificate isn't in the keychain"; exit 1; }
echo "LASSO_SIGN_IDENTITY=$HASH" >> "$GITHUB_ENV"
echo "LASSO_SIGN_KEYCHAIN=$KEYCHAIN" >> "$GITHUB_ENV"
echo "Signing with the Lasso certificate $HASH"
