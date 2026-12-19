#!/bin/bash
export LASSO_HOME=/tmp/ph; mkdir -p $LASSO_HOME
Xvfb :9 -screen 0 1440x900x24 >/dev/null 2>&1 &
export DISPLAY=:9; sleep 1
focus() { local w; w=$(xdotool search --name '^Lasso$' | head -1); xdotool windowfocus --sync "$w" 2>/dev/null; xdotool mousemove 720 300; }
pass=0; fail=0
check() { if [ "$2" = "$3" ]; then echo "PASS $1"; pass=$((pass+1)); else echo "FAIL $1: got [$2] want [$3]"; fail=$((fail+1)); fi; }

echo "== 1. capture a copy, Tab to clipboard mode, search it"
/app/Lasso --demo --show --delay 7000 --screenshot /out/e2e-capture.png >/tmp/p1.log 2>&1 &
P1=$!
# Copy only once Lasso is watching the clipboard (its window exists), or the copy counts as old.
timeout 20 xdotool search --sync --name '^Lasso$' >/dev/null; sleep 0.8
echo -n "e2e marker copied by xclip" | xclip -selection clipboard
sleep 1.5
focus; xdotool key Tab; sleep 0.3; xdotool type --delay 60 "marker"
wait $P1
check "copy recorded in history.json" "$(grep -c 'e2e marker copied by xclip' $LASSO_HOME/history.json)" "1"

echo "== 2. calculator: type, Enter copies result and hides"
/app/Lasso --show >/tmp/p2.log 2>&1 &
PID=$!; sleep 2.5
focus; xdotool type --delay 60 "2*21"; sleep 0.4; xdotool key Return; sleep 1
check "calc result on clipboard" "$(xclip -o -selection clipboard 2>/dev/null)" "42"
check "panel hidden after Enter" "$(xdotool search --onlyvisible --name '^Lasso$' | wc -l)" "0"

echo "== 3. clipboard mode: Down + Enter puts that clip on the clipboard"
kill $PID; sleep 0.5
/app/Lasso --clipboard >/tmp/p3.log 2>&1 &
PID=$!; sleep 2.5
focus; xdotool key Down; sleep 0.3; xdotool key Return; sleep 1
check "Down skips the pinned row to the newest clip" "$(xclip -o -selection clipboard 2>/dev/null)" "42"
kill $PID; sleep 0.5
/app/Lasso --clipboard >/tmp/p3.log 2>&1 &
PID=$!; sleep 2.5
focus; xdotool type --delay 60 "meeting"; sleep 0.4; xdotool key Return; sleep 1
check "search then Enter copies the match" "$(xclip -o -selection clipboard 2>/dev/null | head -1 | cut -c1-13)" "Meeting notes"
check "pasted clip moved to top of history" "$(grep -o '"text":"[^"]*' $LASSO_HOME/history.json | head -1 | cut -c9-21)" "Meeting notes"

echo "== 4. Escape clears the query, second Escape hides"
kill $PID; sleep 0.5
/app/Lasso --show >/tmp/p4.log 2>&1 &
PID=$!; sleep 2.5
focus; xdotool type --delay 60 "saf"; sleep 0.3; xdotool key Escape; sleep 0.4
check "still visible after first Esc" "$(xdotool search --onlyvisible --name '^Lasso$' | wc -l)" "1"
xdotool key Escape; sleep 0.6
check "hidden after second Esc" "$(xdotool search --onlyvisible --name '^Lasso$' | wc -l)" "0"
kill $PID

echo "== 5. long history: the strip only builds visible cards, arrows still reach far ones"
sleep 0.5
now=$(date +%s)
{
  printf '{"next_id":201,"clips":['
  for i in $(seq 0 199); do
    [ "$i" -gt 0 ] && printf ','
    printf '{"id":%d,"kind":"Text","text":"long history clip %d","created":%d,"used":%d}' $((i + 1)) "$i" $((now - i * 900)) $((now - i * 900))
  done
  printf ']}'
} > $LASSO_HOME/history.json
/app/Lasso --clipboard --delay 6000 --screenshot /out/e2e-far.png >/tmp/p5.log 2>&1 &
PID=$!; sleep 2.5
focus; for i in $(seq 1 37); do xdotool key Right; sleep 0.05; done
wait $PID
/app/Lasso --clipboard >/tmp/p6.log 2>&1 &
PID=$!; sleep 2.5
focus; for i in $(seq 1 37); do xdotool key Right; sleep 0.05; done; sleep 0.3; xdotool key Return; sleep 1
check "37 steps right then Enter copies clip 37" "$(xclip -o -selection clipboard 2>/dev/null)" "long history clip 37"
kill $PID 2>/dev/null
echo "RESULT pass=$pass fail=$fail"
