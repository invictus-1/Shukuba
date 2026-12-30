#!/bin/bash
# Builds, then runs every test, 16 side by side, each in a folder of its own. All at once was too much for a PC that somebody works on. Everything in there is made up.
#   run-tests.sh [part of a name]
cd "$(dirname "$0")"; T="$(cygpath -m "$USERPROFILE")/Desktop/To Delete/Kaido building 2026-12-27/tests/$(date +%H%M%S)"; mkdir -p "$T"
X=$(timeout 300 cargo test --offline --no-run --message-format=json 2>"$T/build.txt" | grep -o '"executable":"[^"]*"' | tail -1 | cut -d'"' -f4); [ -z "$X" ] && { grep -A12 "^error" "$T/build.txt" | head -90; exit 1; }
X=$(echo "$X" | sed 's/\\\\/\//g')
for t in $("$X" --list 2>/dev/null | grep ": test$" | sed 's/: test$//' | grep "${1:-.}"); do n=${t##*::}; [ $((++i)) -gt 16 ] && wait -n; ( mkdir -p "$T/$n/home"; KAIDO_HOME="$(cygpath -w "$T/$n/home")" timeout 150 "$X" --exact "$t" --nocapture > "$T/$n.txt" 2>&1; echo $? > "$T/$n.code" ) & done; wait
for c in "$T"/*.code; do n=$(basename "$c" .code); if grep -q "0 failed; 1 ignored" "$T/$n.txt"; then echo "--   $n  not run, only by hand"; elif [ "$(cat "$c")" = 0 ]; then echo "ok   $n  $(grep -v '^running\|^test \|^$\|^test result' "$T/$n.txt" | tr '\n' ';' | cut -c1-200)"; else echo "BAD  $n"; grep -v "^$" "$T/$n.txt" | head -25; fi; done
