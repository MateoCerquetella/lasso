#!/bin/bash
export PATINA_HOME=/tmp/ph; mkdir -p $PATINA_HOME
Xvfb :9 -screen 0 1440x900x24 >/dev/null 2>&1 &
export DISPLAY=:9; sleep 1
focus() { local w; w=$(xdotool search --name '^Patina$' | head -1); xdotool windowfocus --sync "$w" 2>/dev/null; xdotool mousemove 720 300; }
pass=0; fail=0
check() { if [ "$2" = "$3" ]; then echo "PASS $1"; pass=$((pass+1)); else echo "FAIL $1: got [$2] want [$3]"; fail=$((fail+1)); fi; }

echo "== 1. capture a copy, Tab to clipboard mode, search it"
/app/patina --demo --show --delay 7000 --screenshot /out/e2e-capture.png >/tmp/p1.log 2>&1 &
P1=$!
sleep 2.5
echo -n "e2e marker copied by xclip" | xclip -selection clipboard
sleep 1.5
focus; xdotool key Tab; sleep 0.3; xdotool type --delay 60 "marker"
wait $P1
check "copy recorded in history.json" "$(grep -c 'e2e marker copied by xclip' $PATINA_HOME/history.json)" "1"

echo "== 2. calculator: type, Enter copies result and hides"
/app/patina --show >/tmp/p2.log 2>&1 &
PID=$!; sleep 2.5
focus; xdotool type --delay 60 "2*21"; sleep 0.4; xdotool key Return; sleep 1
check "calc result on clipboard" "$(xclip -o -selection clipboard 2>/dev/null)" "42"
check "panel hidden after Enter" "$(xdotool search --onlyvisible --name '^Patina$' | wc -l)" "0"

echo "== 3. clipboard mode: Down + Enter puts that clip on the clipboard"
kill $PID; sleep 0.5
/app/patina --clipboard >/tmp/p3.log 2>&1 &
PID=$!; sleep 2.5
focus; xdotool key Down; sleep 0.3; xdotool key Return; sleep 1
check "Down skips the pinned row to the newest clip" "$(xclip -o -selection clipboard 2>/dev/null)" "42"
kill $PID; sleep 0.5
/app/patina --clipboard >/tmp/p3.log 2>&1 &
PID=$!; sleep 2.5
focus; xdotool type --delay 60 "meeting"; sleep 0.4; xdotool key Return; sleep 1
check "search then Enter copies the match" "$(xclip -o -selection clipboard 2>/dev/null | head -1)" "Meeting notes"
check "pasted clip moved to top of history" "$(python3 -c "import json;print(json.load(open('$PATINA_HOME/history.json'))['clips'][0]['text'].splitlines()[0])" 2>/dev/null || grep -o '"text":"[^"]*' $PATINA_HOME/history.json | head -1 | cut -c9-21)" "Meeting notes"

echo "== 4. Escape clears the query, second Escape hides"
kill $PID; sleep 0.5
/app/patina --show >/tmp/p4.log 2>&1 &
PID=$!; sleep 2.5
focus; xdotool type --delay 60 "saf"; sleep 0.3; xdotool key Escape; sleep 0.4
check "still visible after first Esc" "$(xdotool search --onlyvisible --name '^Patina$' | wc -l)" "1"
xdotool key Escape; sleep 0.6
check "hidden after second Esc" "$(xdotool search --onlyvisible --name '^Patina$' | wc -l)" "0"
kill $PID
echo "RESULT pass=$pass fail=$fail"
