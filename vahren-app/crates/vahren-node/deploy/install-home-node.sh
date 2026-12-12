#!/usr/bin/env bash
set -euo pipefail

# One-command installer for Vahren Home Sanctuary Box (vahren-node) on Linux (Raspberry Pi / home server).
# Builds from source cleanly and installs the hardened systemd service.

if [ "$(uname -s)" != "Linux" ]; then
  echo "Note: systemd install is for Linux. On macOS, run directly:"
  echo "  cd vahren-app && cargo run --release -p vahren-node -- --bind 127.0.0.1:18770"
  exit 0
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_ROOT="$(cd "$SCRIPT_DIR/../../.." && pwd)"

echo "Building vahren-node release binary..."
(cd "$APP_ROOT" && cargo build --release -p vahren-node)

echo "Installing binary and hardened systemd service (requires sudo)..."
sudo id -u vahren >/dev/null 2>&1 || sudo useradd --system --home-dir /var/lib/vahren-node --shell /usr/sbin/nologin vahren
sudo install -m 0755 "$APP_ROOT/target/release/vahren-node" /usr/local/bin/vahren-node
sudo install -m 0644 "$SCRIPT_DIR/vahren-node.service" /etc/systemd/system/vahren-node.service
sudo systemctl daemon-reload
sudo systemctl enable --now vahren-node.service
sudo systemctl status vahren-node.service --no-pager

echo ""
echo "Vahren Home Sanctuary Box is running on http://127.0.0.1:18770"
echo "For iPhone + Mac sync across your private network, expose via Tailscale or WireGuard,"
echo "then paste the node URL into Vahren -> Settings -> Sync & Backup."
