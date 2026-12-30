#!/bin/sh
# Keep the native binary's loopback-only default. The Compose mapping binds only to the host loopback.
set -eu
socat TCP4-LISTEN:8787,reuseaddr,fork TCP4:127.0.0.1:8788 &
exec ./bin/qidi --port 8788
