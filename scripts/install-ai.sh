#!/bin/sh
# Optional inference components for Apple Silicon. Nothing is installed globally.
set -eu
cd "$(dirname "$0")/.."
if [ "$(uname -sm)" != "Darwin arm64" ]; then
  echo '此安装脚本适用于 Apple Silicon Mac。其他平台仍可使用内置业务查询。' >&2
  exit 1
fi
speech_hash=60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe
model_hash=6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e
engine_hash=e55da094f98870905d23f8bfa01804c17340f1051c611ff4c0144600f1b9a044
check_hash() {
  printf '%s  %s\n' "$1" "$2" | shasum -a 256 -c -
}
mkdir -p local-ai
tmp=$(mktemp -d local-ai/setup.XXXXXXXX)
trap 'rm -rf "$tmp"' EXIT
trap 'exit 130' INT TERM
if [ ! -x local-ai/engine/llama-completion ]; then
  echo '正在获取 llama.cpp b13382 …'
  curl -fL --retry 3 --connect-timeout 20 -o "$tmp/engine.tgz" \
    'https://github.com/ggml-org/llama.cpp/releases/download/b13382/llama-b13382-bin-macos-arm64.tar.gz'
  check_hash "$engine_hash" "$tmp/engine.tgz"
  mkdir "$tmp/engine"
  tar -xzf "$tmp/engine.tgz" -C "$tmp/engine" --strip-components 1
  test -x "$tmp/engine/llama-completion"
  mkdir -p local-ai/engine
  cp -Rp "$tmp/engine/." local-ai/engine/
fi
if [ ! -f local-ai/model.gguf ] || ! check_hash "$model_hash" local-ai/model.gguf; then
  echo '正在获取千问 Qwen2.5 1.5B Instruct Q4_K_M，约 1.1 GB …'
  curl -fL --retry 4 --retry-all-errors --connect-timeout 20 -o "$tmp/model.gguf" \
    'https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf'
  check_hash "$model_hash" "$tmp/model.gguf"
  mv "$tmp/model.gguf" local-ai/model.gguf
fi
if [ ! -f local-ai/speech.bin ] || ! check_hash "$speech_hash" local-ai/speech.bin; then
  echo '正在获取 Whisper 多语言 base 语音模型，约 141 MiB …'
  curl -fL --retry 4 --retry-all-errors --connect-timeout 20 -o "$tmp/speech.bin" \
    'https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin'
  check_hash "$speech_hash" "$tmp/speech.bin"
  mv "$tmp/speech.bin" local-ai/speech.bin
fi
local-ai/engine/llama-completion -m local-ai/model.gguf --no-conversation \
  --no-display-prompt --no-warmup -p '你好' -n 1 -c 512 >"$tmp/test.log" 2>&1 || {
  tail -n 10 "$tmp/test.log" >&2
  exit 1
}
echo '本地千问已就绪。重新打开栖递的「AI 助手」即可使用。'
if [ -x bin/voice ]; then
  echo '语音模型已就绪。'
else
  echo '语音输入还需运行 scripts/build-voice.sh 构建转写程序。'
fi
