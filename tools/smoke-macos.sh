#!/bin/bash
# Runs the built app on macOS (CI): renders each screen to shots/, and checks that a
# real pasteboard copy lands in the history. Usage: tools/smoke-macos.sh dist/Echo.app
set -uo pipefail
APP_BIN="$1/Contents/MacOS/Echo"
export ECHO_HOME="${RUNNER_TEMP:-/tmp}/echo-smoke"
rm -rf "$ECHO_HOME" shots && mkdir -p "$ECHO_HOME" shots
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

# A copy made while Echo runs must be recorded (NSPasteboard polling).
"$APP_BIN" --show --delay 9000 --screenshot shots/after-copy.png >/dev/null 2>&1 &
pid=$!
sleep 4
printf 'smoke marker from pbcopy' | pbcopy
sleep 2
if grep -q 'smoke marker from pbcopy' "$ECHO_HOME/history.json" 2>/dev/null; then
  echo "PASS pasteboard copy recorded"
else
  echo "FAIL pasteboard copy not recorded"; fail=1
fi
wait $pid
ls -la shots
exit $fail
