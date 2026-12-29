#!/bin/sh
# Run HTTP tests and browser flows on a fresh throwaway database.
set -eu
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
./scripts/vision.sh
cargo test --locked
(cd web && pnpm run build)
cargo build --release --locked
./scripts/test-v5.sh
work=$(mktemp -d)
target/release/qidi --port 0 --db "$work/e2e.sqlite3" > "$work/server.log" 2>&1 &
pid=$!
cleanup() {
  kill -INT "$pid" 2>/dev/null || true
  wait "$pid" || true
  rm -f "$work/e2e.sqlite3" "$work/e2e.sqlite3-wal" "$work/e2e.sqlite3-shm" "$work/server.log"
  rm -rf "$work/e2e.sqlite3.backups"
  rmdir "$work"
}
trap cleanup EXIT
trap 'exit 130' INT TERM
for attempt in $(seq 1 100); do
  QIDI_URL=$(grep -Eo 'http://127[.]0[.]0[.]1:[0-9]+' "$work/server.log" | head -1)
  if [ -n "$QIDI_URL" ] && curl --noproxy '*' -sf "$QIDI_URL/api/health" >/dev/null; then
    export QIDI_URL
    (cd web && node tests/route.mjs && node tests/parcels.mjs && node tests/orders.mjs && node tests/accounts.mjs && node tests/station.mjs && node tests/upgrade.mjs && node tests/appearance.mjs && node tests/motion.mjs && node tests/network.mjs && node tests/branches.mjs && node tests/delivery.mjs && node tests/campus.mjs)
    if [ "$(uname)" = Darwin ]; then ./scripts/test-phone.sh; fi
    exit 0
  fi
  if ! kill -0 "$pid" 2>/dev/null; then break; fi
  sleep 0.1
done
cat "$work/server.log" >&2
exit 1
