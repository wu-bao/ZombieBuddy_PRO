#!/usr/bin/env bash
# Refresh mods.json: every item that declares ZombieBuddy, then the frameworks
# built on top of it (Project Viewpoint and friends), one sweep.
#
#   ./scripts/scrape.sh              # no proxy, 4s between pages
#   PROXY=http://127.0.0.1:7890 ./scripts/scrape.sh
#   DELAY=6 MIN_SUBS=0 ./scripts/scrape.sh
set -euo pipefail
cd "$(dirname "$0")/.."

if [ -n "${PROXY:-}" ]; then
  NET=(--proxy "$PROXY")
else
  NET=(--no-proxy)
fi

DELAY=${DELAY:-4}
MIN_SUBS=${MIN_SUBS:-300}
DEPTH=${DEPTH:-2}
MAX_EXPAND=${MAX_EXPAND:-700}

echo "== direct dependents"
python -I scripts/fetch-mods.py "${NET[@]}" \
  --sections readytouseitems --sorts trend,mostrecent \
  --delay "$DELAY" --out mods.json

echo "== framework layers"
python -I scripts/fetch-ecosystem.py "${NET[@]}" \
  --mods mods.json --out mods.json \
  --delay "$DELAY" --min-subs "$MIN_SUBS" --depth "$DEPTH" \
  --max-expand "$MAX_EXPAND"

python -I - <<'PY'
import json
d = json.load(open("mods.json", encoding="utf-8"))
direct = sum(1 for m in d["mods"] if m.get("direct"))
print(f"mods.json: {d['total']} total, {direct} direct, "
      f"{d['total'] - direct} indirect")
PY
