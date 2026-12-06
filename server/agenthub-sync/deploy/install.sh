#!/usr/bin/env bash
# Idempotent installer & upgrader for Easy-AgentHub Cloud Sync Server
# Usage:
#   bash install.sh              # Fresh install or safe upgrade (preserves token & data)
#   PORT=9446 bash install.sh
set -euo pipefail

if [[ "${EUID}" -ne 0 ]]; then
  echo "Please run as root." >&2
  exit 1
fi

for tool in python3 openssl systemctl curl; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "Required command not found: $tool" >&2
    exit 1
  fi
done

SCRIPT_DIR="$(cd -- "$(dirname -- "$0")" && pwd)"
PACKAGE_ROOT="$(cd -- "$SCRIPT_DIR/.." && pwd)"
APP_DIR="${APP_DIR:-/opt/agenthub-sync}"
CONFIG_DIR="${CONFIG_DIR:-/etc/agenthub-sync}"
DATA_DIR="${DATA_DIR:-/var/lib/agenthub-sync}"
LISTEN_HOST="${LISTEN_HOST:-127.0.0.1}"
LISTEN_PORT="${PORT:-9446}"
UNIT_NAME="${UNIT_NAME:-agenthub-sync.service}"
UNIT_FILE="/etc/systemd/system/${UNIT_NAME}"

if ! id agenthubsync >/dev/null 2>&1; then
  useradd --system --home-dir "$DATA_DIR" --shell /usr/sbin/nologin agenthubsync
fi

install -d -o root -g root -m 0755 "$APP_DIR" "$CONFIG_DIR"
install -d -o agenthubsync -g agenthubsync -m 0750 "$DATA_DIR"

# Safe code sync (never touches /var/lib/agenthub-sync or /etc/agenthub-sync/server.env)
rm -rf "${APP_DIR}/agenthub_sync.new"
cp -R "${PACKAGE_ROOT}/agenthub_sync" "${APP_DIR}/agenthub_sync.new"
if [[ -d "${APP_DIR}/agenthub_sync" ]]; then
  rm -rf "${APP_DIR}/agenthub_sync.prev"
  mv "${APP_DIR}/agenthub_sync" "${APP_DIR}/agenthub_sync.prev"
fi
mv "${APP_DIR}/agenthub_sync.new" "${APP_DIR}/agenthub_sync"
chown -R root:root "$APP_DIR"

if [[ ! -s "${CONFIG_DIR}/server.env" ]]; then
  umask 077
  TOKEN="$(openssl rand -hex 24)"
  cat > "${CONFIG_DIR}/server.env" <<ENV
AGENTHUB_SYNC_TOKEN=${TOKEN}
AGENTHUB_MAX_SKILL_MB=50
AGENTHUB_MAX_TOTAL_MB=1024
ENV
  chmod 0600 "${CONFIG_DIR}/server.env"
  echo "[NEW] Generated sync token at ${CONFIG_DIR}/server.env (kept server-side)."
else
  chmod 0600 "${CONFIG_DIR}/server.env"
  echo "[OK] Preserved existing ${CONFIG_DIR}/server.env."
fi

cat > "$UNIT_FILE" <<UNIT
[Unit]
Description=Easy-AgentHub Multi-Device Cloud Sync Service
After=network.target

[Service]
Type=simple
User=agenthubsync
Group=agenthubsync
WorkingDirectory=${APP_DIR}
EnvironmentFile=${CONFIG_DIR}/server.env
ExecStart=/usr/bin/python3 -m agenthub_sync --host ${LISTEN_HOST} --port ${LISTEN_PORT} --data ${DATA_DIR}
Restart=on-failure
RestartSec=3
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true
ReadWritePaths=${DATA_DIR}
UMask=0077

[Install]
WantedBy=multi-user.target
UNIT

systemctl daemon-reload
systemctl enable "${UNIT_NAME}"
systemctl restart "${UNIT_NAME}"
sleep 1
systemctl is-active --quiet "${UNIT_NAME}"

PROBE_HOST="${LISTEN_HOST}"
if [[ "$PROBE_HOST" == "0.0.0.0" || "$PROBE_HOST" == "::" ]]; then
  PROBE_HOST="127.0.0.1"
fi
curl --fail --silent --show-error "http://${PROBE_HOST}:${LISTEN_PORT}/v1/health"
printf '\n[OK] Easy-AgentHub Cloud Sync is running on http://%s:%s\n' "$LISTEN_HOST" "$LISTEN_PORT"
