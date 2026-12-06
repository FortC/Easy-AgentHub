#!/usr/bin/env bash
# Easy-AgentHub 局域网/本机一键启动器（macOS / Linux）
set -euo pipefail
cd "$(dirname "$0")"

if ! command -v python3 >/dev/null 2>&1; then
  echo "[ERROR] 未检测到 python3，请先安装 Python 3.8+。" >&2
  exit 1
fi

PORT="${PORT:-9446}"
DATA_DIR="${DATA_DIR:-./sync-data}"
mkdir -p "$DATA_DIR"
TOKEN_FILE="${DATA_DIR}/token.txt"

if [[ ! -s "$TOKEN_FILE" ]]; then
  umask 077
  python3 -c "import secrets; print(secrets.token_hex(24))" > "$TOKEN_FILE"
  chmod 600 "$TOKEN_FILE"
  echo "[NEW] 已自动生成访问令牌并保存至 ${TOKEN_FILE}"
fi

SYNC_TOKEN="$(tr -d ' \r\n' < "$TOKEN_FILE")"
LAN_IP="$(python3 -c "import socket; s=socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.connect(('8.8.8.8',80)); print(s.getsockname()[0]); s.close()" 2>/dev/null || echo '127.0.0.1')"

cat <<EOF
====================================================================
 Easy-AgentHub 局域网/自建云端同步服务已启动
====================================================================
  在其他电脑的 Easy-AgentHub「云端多机同步」中填写：
    服务器地址:  ${LAN_IP}
    访问令牌:    ${SYNC_TOKEN}
    同步空间:    default
  监听地址:      0.0.0.0:${PORT}
  数据目录:      ${DATA_DIR}
  按 Ctrl+C 停止服务
====================================================================
EOF

exec python3 -m agenthub_sync --host 0.0.0.0 --port "$PORT" --data "$DATA_DIR" --token "$SYNC_TOKEN"
