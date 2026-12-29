#!/bin/sh
# Optional rebuild of whisper.cpp. The source distribution omits bin/voice.
set -eu
cd "$(dirname "$0")/.."
command -v cmake >/dev/null || { echo '重建语音组件需要 CMake 和 C++ 编译器。' >&2; exit 1; }
mkdir -p bin
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
trap 'exit 130' INT TERM
curl -fLsS --retry 3 --connect-timeout 20 -o "$tmp/src.tgz" \
  'https://codeload.github.com/ggml-org/whisper.cpp/tar.gz/refs/tags/v1.9.6'
printf '%s  %s\n' '7ab15dc88022d2425ad94dcffd8abbf1b6d7018089b4e48d6b40780738e0b445' "$tmp/src.tgz" | shasum -a 256 -c -
tar -xzf "$tmp/src.tgz" -C "$tmp"
cmake -S "$tmp/whisper.cpp-1.9.6" -B "$tmp/build" -DCMAKE_BUILD_TYPE=Release \
  -DBUILD_SHARED_LIBS=OFF -DWHISPER_BUILD_TESTS=OFF -DGGML_OPENMP=OFF \
  -DGGML_METAL=OFF -DGGML_NATIVE=OFF -DGGML_BLAS=OFF
cmake --build "$tmp/build" --config Release --target whisper-cli -j 5
install -m 755 "$tmp/build/bin/whisper-cli" bin/voice.new
mv -f bin/voice.new bin/voice
echo '已构建离线语音转写程序。'
