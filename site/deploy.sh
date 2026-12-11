#!/usr/bin/env bash
# Deploy the public site and its services to a Linux box.
#
#   ./deploy.sh root@<vps>
#
# Secrets are not shipped: create /opt/zb-oss.env and /opt/zb-gh.env by hand
# (see README.md), then enable the units once.
set -euo pipefail

HOST=${1:?usage: deploy.sh user@host}
ROOT=$(cd "$(dirname "$0")/.." && pwd)

ssh "$HOST" 'install -d /var/www/zb/dl /var/www/zb/market /opt/zb-stats'

scp "$ROOT/web/site-m3.html" "$HOST:/var/www/zb/index.html"
scp "$ROOT/web/dl.html"      "$HOST:/var/www/zb/dl/index.html"
scp "$ROOT/web/market.html"  "$HOST:/var/www/zb/market/index.html"

scp "$ROOT/public/logo.png"  "$HOST:/var/www/zb/logo.png"
scp "$ROOT/site/shot.png"    "$HOST:/var/www/zb/shot.png"

scp "$ROOT/site/serve.py"            "$HOST:/opt/zb-serve.py"
scp "$ROOT/site/sync.py"             "$HOST:/opt/zb-sync.py"
scp "$ROOT/site/stats/collect.py"    "$HOST:/opt/zb-stats/collect.py"
scp "$ROOT"/site/systemd/*           "$HOST:/etc/systemd/system/"
scp "$ROOT/site/Caddyfile"           "$HOST:/etc/caddy/Caddyfile"

ssh "$HOST" '
  chmod 755 /opt/zb-serve.py /opt/zb-sync.py /opt/zb-stats/collect.py
  systemctl daemon-reload
  systemctl restart zb-static
  systemctl restart zb-sync.timer zb-stats.timer
  caddy validate --config /etc/caddy/Caddyfile >/dev/null && systemctl reload caddy
'

echo "deployed to $HOST"
