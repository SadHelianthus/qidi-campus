#!/bin/sh
# Run after building the release binary and web/dist. Every mutating suite gets its own DB.
set -eu
cd "$(dirname "$0")/.."
(cd web && node tests/hbeu.mjs && node tests/dispatch-lab.mjs && node tests/walking-order.mjs)
run_isolated() (
  set -eu
  work=$(mktemp -d)
  target/release/qidi --port 0 --db "$work/demo.sqlite3" > "$work/server.log" 2>&1 &
  pid=$!
  cleanup_v5() {
    kill -INT "$pid" 2>/dev/null || true
    wait "$pid" || true
    rm -rf "$work"
  }
  trap cleanup_v5 EXIT
  trap 'exit 130' INT TERM
  for attempt in $(seq 1 140); do
    QIDI_URL=$(grep -Eo 'http://127[.]0[.]0[.]1:[0-9]+' "$work/server.log" | head -1)
    if [ -n "$QIDI_URL" ] && curl --noproxy '*' -fs "$QIDI_URL/api/health" >/dev/null; then
      export QIDI_URL
      (cd web && node "tests/$1.mjs")
      exit 0
    fi
    if ! kill -0 "$pid" 2>/dev/null; then break; fi
    sleep 0.1
  done
  cat "$work/server.log" >&2
  exit 1
)
for suite in campus-v5 ops-assistant walk dispatch-ui six-sites home-widgets student-wallet walk-preview visual-shell studio campus-explore student-life ops-center; do
  run_isolated "$suite"
done
