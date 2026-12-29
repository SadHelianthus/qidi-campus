#!/bin/zsh
set -eu
umask 077
cd -- "${0:A:h}"
ip=${QIDI_LAN_IP:-$(ipconfig getifaddr "$(route -n get default | awk '/interface:/{print $2}')" || true)}
if [[ ! $ip =~ '^[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+$' ]]; then print '未找到局域网，请先连接 Wi-Fi 或网线。'; exit 1;fi
mkdir -p .data
if [[ -z "${QIDI_CERT:-}" && -z "${QIDI_KEY:-}" ]]; then
  export QIDI_CERT=".data/lan-$ip.crt" QIDI_KEY=".data/lan-$ip.key"
  if [[ ! -s "$QIDI_KEY" || ! -s "$QIDI_CERT" ]] || ! openssl x509 -checkend 600 -in "$QIDI_CERT" -noout;then
    cat >.data/lan.conf <<EOF
[req]
distinguished_name=dn
x509_extensions=ext
prompt=no
[dn]
CN=$ip
[ext]
subjectAltName=IP:$ip
keyUsage=critical,digitalSignature,keyEncipherment
extendedKeyUsage=serverAuth
basicConstraints=critical,CA:FALSE
EOF
    openssl req -config .data/lan.conf -x509 -newkey rsa:2048 -nodes -sha256 -days 180 -keyout "$QIDI_KEY" -out "$QIDI_CERT"
  fi
  print '默认使用本机自签名证书。手机需信任该证书才能完整使用相机和 PWA。可按 README 换用受信任证书。'
  openssl x509 -in "$QIDI_CERT" -noout -fingerprint -sha256
fi
db=${QIDI_LAN_DB:-.data/phone.sqlite3}
port=${QIDI_PORT:-8843}
if [[ -z "${QIDI_ADMIN_PASSWORD:-}" ]] && { [[ ! -s "$db" ]] || [[ $(sqlite3 "$db" "SELECT count(*) FROM sqlite_master WHERE name='station'") == 0 ]]; }; then
  read -rs 'QIDI_ADMIN_PASSWORD?首次启用独立手机库，请设置 admin 密码（至少八位） '
  print
  export QIDI_ADMIN_PASSWORD
fi
print "仅在可信局域网中使用。手机和电脑均访问 https://$ip:$port/ ，关闭本窗口停止共享。"
exec ./bin/qidi --lan "$ip" --port "$port" --no-demo --db "$db"
