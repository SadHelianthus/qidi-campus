#!/bin/sh
# Exercise the shipped LAN launcher without exposing the service to the network.
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
mkdir "$work/qidi"
ln -s "$PWD/web" "$work/qidi/web"
mkdir "$work/qidi/bin"
ln -s "$PWD/target/release/qidi" "$work/qidi/bin/qidi"
cp 启动手机联动.command "$work/qidi/"
export QIDI_LAN_IP=127.0.0.1
export QIDI_PORT=$(node -e 'const s=require("net").createServer().listen(0,"127.0.0.1",()=>{console.log(s.address().port);s.close()})')
export QIDI_PHONE_URL="https://127.0.0.1:$QIDI_PORT"
export QIDI_ADMIN_PASSWORD=test-only-password
unset QIDI_CERT QIDI_KEY QIDI_LAN_DB
"$work/qidi/启动手机联动.command" > "$work/phone.log" 2>&1 &
pid=$!
cleanup(){
  kill -TERM "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 130' INT TERM
cert="$work/qidi/.data/lan-127.0.0.1.crt"
for attempt in $(seq 1 100); do
  if [ -s "$cert" ] && curl --http2 --noproxy '*' --cacert "$cert" -fs "$QIDI_PHONE_URL/api/health" >/dev/null; then
    curl --http1.1 --noproxy '*' --cacert "$cert" -fsS "$QIDI_PHONE_URL/api/health" >/dev/null
    SPKI=$(openssl x509 -in "$cert" -pubkey -noout | openssl pkey -pubin -outform DER | openssl dgst -sha256 -binary | openssl base64)
    export SPKI
    (cd web && node tests/phone.mjs)
    exit 0
  fi
  if ! kill -0 "$pid" 2>/dev/null; then break; fi
  sleep 0.1
done
cat "$work/phone.log" >&2
exit 1
