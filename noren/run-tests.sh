#!/bin/bash
# Builds, then runs every test side by side, each in a folder of its own. Everything in there is made up.
#   run-tests.sh [part of a name]
cd "$(dirname "$0")"; T="${NOREN_WORK:-F:/suite-work/noren}/tests/$(date +%m%d-%H%M%S)"; mkdir -p "$T"; MSYS2_ARG_CONV_EXCL="*" compact /c /q "$(cygpath -w "$T")" > /dev/null # the pictures are not packed by themselves: 2 GB a run
X=$(timeout 300 cargo test --offline --no-run --message-format=json 2>"$T/build.txt" | grep -o '"executable":"[^"]*"' | tail -1 | cut -d'"' -f4); [ -z "$X" ] && { grep -A12 "^error" "$T/build.txt" | head -90; exit 1; }
X=$(echo "$X" | sed 's/\\\\/\//g')
for t in $("$X" --list 2>/dev/null | grep ": test$" | sed 's/: test$//' | grep "${1:-.}"); do n=${t##*::}; ( mkdir -p "$T/$n/home"; NOREN_HOME="$(cygpath -w "$T/$n/home")" timeout 60 "$X" --exact "$t" --nocapture > "$T/$n.txt" 2>&1; echo $? > "$T/$n.code" ) & done; wait
for c in "$T"/*.code; do n=$(basename "$c" .code); if [ "$(cat "$c")" = 0 ]; then echo "ok   $n  $(grep -v '^running\|^test \|^$\|^test result' "$T/$n.txt" | tr '\n' ';' | cut -c1-200)"; else echo "BAD  $n"; grep -v "^$" "$T/$n.txt" | head -25; fi; done
