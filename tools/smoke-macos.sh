#!/bin/bash
# Runs the built app on macOS (CI): renders each screen to shots/, and checks that a
# real pasteboard copy lands in the history. Usage: tools/smoke-macos.sh dist/Lasso.app
set -uo pipefail
APP_BIN="$1/Contents/MacOS/Lasso"
export LASSO_HOME="${RUNNER_TEMP:-/tmp}/lasso-smoke"
rm -rf "$LASSO_HOME" shots && mkdir -p "$LASSO_HOME" shots
with_timeout() { perl -e 'alarm shift; exec @ARGV' "$@"; }
fail=0

shoot() {
  local name=$1; shift
  with_timeout 90 "$APP_BIN" --demo "$@" --screenshot "shots/$name.png" 2>&1 | grep -v '^$' | tail -3
  if [ -s "shots/$name.png" ]; then echo "PASS rendered $name"; else echo "FAIL no screenshot for $name"; fail=1; fi
}
shoot launcher --show
shoot calculator --show --query "(12+30)*2.5"
shoot apps --show --query "term"
shoot clipboard --clipboard
shoot clipboard-search --clipboard --query "rgb"
# The light theme renders the same screens.
printf '{"theme":"light"}' > "$LASSO_HOME/ui.json"
shoot launcher-light --show
shoot clipboard-light --clipboard
# Dragged tall: the shelf shows every clip as a grid.
printf '{"shelf_height":640,"tall_height":640}' > "$LASSO_HOME/ui.json"
shoot clipboard-grid --clipboard
rm -f "$LASSO_HOME/ui.json"

# A copy made while Lasso runs must be recorded (NSPasteboard polling).
"$APP_BIN" --show --delay 9000 --screenshot shots/after-copy.png >/dev/null 2>&1 &
pid=$!
sleep 4
printf 'smoke marker from pbcopy' | pbcopy
sleep 2
if grep -q 'smoke marker from pbcopy' "$LASSO_HOME/history.json" 2>/dev/null; then
  echo "PASS pasteboard copy recorded"
else
  echo "FAIL pasteboard copy not recorded"; fail=1
fi
wait $pid

# Updates: GitHub's latest release is readable (a warning only: the API rate-limits CI runners).
if out=$(with_timeout 60 "$APP_BIN" --check-update 2>&1) && [[ $out == LASSO_UPDATE* ]]; then
  echo "PASS $out"
else
  echo "WARN update check: $out"
fi
# Install this very build over a copy of the app, the way the Update button does.
APP_DIR="$(cd "$(dirname "$1")" && pwd)"
ZIP="file://$APP_DIR/Lasso.zip"
T="$(mktemp -d)"
cp -R "$1" "$T/Lasso.app"
if out=$(with_timeout 300 "$T/Lasso.app/Contents/MacOS/Lasso" --update-from "$ZIP" 2>&1) && [[ $out == LASSO_UPDATED* ]] \
  && codesign --verify --deep --strict "$T/Lasso.app" && [ "$(ls -A "$T")" = "Lasso.app" ]; then
  echo "PASS update installs in place ($out)"
else
  echo "FAIL update install: $out / $(ls -A "$T")"; fail=1
fi
# Once Lasso is signed with its certificate, an update signed any other way is refused.
if codesign -d -r- "$1" 2>&1 | grep -q 'certificate'; then
  O="$(mktemp -d)"
  cp -R "$1" "$O/Lasso.app"
  codesign --force --deep --sign - --identifier app.lasso.Lasso "$O/Lasso.app"
  (cd "$O" && ditto -c -k --keepParent Lasso.app other.zip)
  if out=$(with_timeout 120 "$T/Lasso.app/Contents/MacOS/Lasso" --update-dry-run "file://$O/other.zip" 2>&1); then
    echo "FAIL an ad-hoc signed update was accepted"; fail=1
  else
    echo "PASS foreign signature refused ($out)"
  fi
else
  echo "WARN built without the Lasso certificate: signature pinning not tested"
fi
ls -la shots
exit $fail
