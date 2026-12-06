#!/usr/bin/env bash
# Easy-AgentHub Cloud Sync Server — Linux 一键安装脚本
#
# 用法（在目标 Linux 服务器上以 root 执行）：
#   # 1) 独立公网/内网直连模式（监听 0.0.0.0:9446，无需配置 Nginx，客户端直接填服务器 IP 即可）：
#   curl -fsSL https://raw.githubusercontent.com/FortC/Easy-AgentHub/main/server/agenthub-sync/deploy/quick-install.sh | sudo bash
#
#   # 2) Nginx 反代模式（仅监听 127.0.0.1:9446，适合已有 Nginx 站点通过 /agenthub-sync/ 反代）：
#   curl -fsSL https://raw.githubusercontent.com/FortC/Easy-AgentHub/main/server/agenthub-sync/deploy/quick-install.sh | sudo MODE=nginx bash
#
# 可选环境变量：
#   MODE=direct|nginx   默认 direct（0.0.0.0:9446）；nginx 模式监听 127.0.0.1:9446
#   PORT=9446           监听端口（默认 9446）
#   BRANCH=main         GitHub 分支名
set -euo pipefail

if [[ "${EUID}" -ne 0 ]]; then
  echo "[ERROR] 请使用 root 或 sudo 运行本安装脚本。" >&2
  exit 1
fi

for cmd in python3 openssl systemctl curl tar; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "[ERROR] 缺少必要命令: $cmd，请先安装后重试。" >&2
    exit 1
  fi
done

MODE="${MODE:-direct}"
PORT="${PORT:-9446}"
BRANCH="${BRANCH:-main}"
REPO_TARBALL="${REPO_TARBALL:-https://codeload.github.com/FortC/Easy-AgentHub/tar.gz/refs/heads/${BRANCH}}"

if [[ "$MODE" == "nginx" ]]; then
  LISTEN_HOST="127.0.0.1"
else
  LISTEN_HOST="0.0.0.0"
fi

TMP_DIR="$(mktemp -d /tmp/agenthub-sync-install.XXXXXX)"
cleanup() { rm -rf "$TMP_DIR"; }
trap cleanup EXIT

echo "=== [1/4] 下载 Easy-AgentHub 云同步服务端源码 ==="
curl -fsSL "$REPO_TARBALL" | tar -xz -C "$TMP_DIR"
PKG_DIR="$(find "$TMP_DIR" -maxdepth 4 -type d -path '*/server/agenthub-sync' | head -n 1)"
if [[ -z "$PKG_DIR" || ! -f "${PKG_DIR}/deploy/install.sh" ]]; then
  echo "[ERROR] 未能在归档中找到 server/agenthub-sync/deploy/install.sh" >&2
  exit 1
fi

echo "=== [2/4] 安装并启动 systemd 服务（${LISTEN_HOST}:${PORT}） ==="
chmod +x "${PKG_DIR}/deploy/install.sh"
LISTEN_HOST="$LISTEN_HOST" PORT="$PORT" bash "${PKG_DIR}/deploy/install.sh"

echo "=== [3/4] 防火墙检查 ==="
if [[ "$MODE" != "nginx" ]]; then
  if command -v firewall-cmd >/dev/null 2>&1 && systemctl is-active --quiet firewalld; then
    firewall-cmd --permanent --add-port="${PORT}/tcp" >/dev/null 2>&1 || true
    firewall-cmd --reload >/dev/null 2>&1 || true
    echo "[OK] 已在 firewalld 放行 ${PORT}/tcp（若使用云服务器，请同时在云控制台安全组放行 ${PORT} 端口）。"
  elif command -v ufw >/dev/null 2>&1 && ufw status | grep -q "Status: active"; then
    ufw allow "${PORT}/tcp" >/dev/null 2>&1 || true
    echo "[OK] 已在 ufw 放行 ${PORT}/tcp（若使用云服务器，请同时在云控制台安全组放行 ${PORT} 端口）。"
  else
    echo "[INFO] 未检测到活跃防火墙，请确保云服务器安全组已放行 ${PORT}/tcp。"
  fi
else
  echo "[INFO] 当前为 Nginx 反代模式，仅监听 127.0.0.1:${PORT}，请在 Nginx 中配置 /agenthub-sync/ 反向代理。"
fi

echo "=== [4/4] 部署完成 ==="
PUB_IP="$(curl -fsS --max-time 4 https://api.ipify.org 2>/dev/null || hostname -I 2>/dev/null | awk '{print $1}' || echo '<你的服务器IP>')"
TOKEN="$(grep '^AGENTHUB_SYNC_TOKEN=' /etc/agenthub-sync/server.env | cut -d= -f2-)"

cat <<EOF

====================================================================
 Easy-AgentHub 云端同步服务已部署成功！
====================================================================
  服务状态:   systemctl status agenthub-sync
  数据目录:   /var/lib/agenthub-sync
  配置文件:   /etc/agenthub-sync/server.env
  监听地址:   ${LISTEN_HOST}:${PORT}
--------------------------------------------------------------------
  在 Easy-AgentHub「云端多机同步」页面中填写以下信息即可连接：
    服务器地址:  ${PUB_IP}
    访问令牌:    ${TOKEN}
    同步空间:    default
====================================================================
EOF
