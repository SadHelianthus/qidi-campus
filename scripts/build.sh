#!/bin/sh
# Build from the checked-in lockfiles. The launcher only needs bin/qidi and web/dist.
set -eu
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
for tool in cargo node pnpm; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "未找到 $tool。请参考 README.md 的构建环境。" >&2
    exit 1
  fi
done
(cd web && pnpm install --frozen-lockfile && pnpm run build)
./scripts/vision.sh
cargo build --release --locked
mkdir -p bin
install -m 755 target/release/qidi bin/qidi.new
mv -f bin/qidi.new bin/qidi
echo '构建完成，重新启动栖递即可载入新版本。'
