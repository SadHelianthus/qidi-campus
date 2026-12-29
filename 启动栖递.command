#!/bin/zsh
# 栖递 Rust 版，服务随窗口关闭。
set -u
cd -- "${0:A:h}" || { print -u2 "请从项目根目录启动。"; exit 1; }
port=${QIDI_PORT:-8787}
if [[ "$port" != <1-65535> ]]; then
  print -u2 "请使用 1–65535 之间的端口号。"
  exit 1
fi
url="http://127.0.0.1:$port"

qidi_ready() {
  local result
  result=$(curl -fs --max-time 0.6 --max-filesize 512 --noproxy '*' "$url/api/health") || return 1
  [[ "$result" == '{"app":"qidi-rust"}' ]]
}

qidi_open() {
  print -- "在浏览器中访问 $url"
  if [[ -z "${QIDI_SKIP_OPEN:-}" ]]; then
    open "$url" || print -u2 "如浏览器未打开，请点击上面的地址。"
  fi
}

if qidi_ready; then
  print -- "服务已启动。"
  qidi_open
  exit 0
fi
if [[ ! -f web/dist/index.html || ! -x bin/qidi ]]; then
  print -u2 "未找到前端页面或栖递程序。请按 README.md 重新构建。"
  exit 1
fi
print -- "正在启动栖递 · 校园快递管理系统"
./bin/qidi --port "$port" &
qidi_pid=$!
trap 'kill -INT "$qidi_pid" 2>/dev/null; wait "$qidi_pid" 2>/dev/null' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP

for attempt in {1..80}; do
  if ! kill -0 "$qidi_pid" 2>/dev/null; then
    trap - EXIT
    print -u2 -- "启动失败。若端口 $port 被占用，请按说明更换端口。"
    exit 1
  fi
  if qidi_ready; then
    qidi_open
    print -- "请保留这个窗口。按 Ctrl+C 停止。"
    wait "$qidi_pid"
    result=$?
    trap - EXIT
    exit "$result"
  fi
  sleep 0.15
done
print -u2 "服务未就绪，请查看上方的启动信息。"
exit 1
