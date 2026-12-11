#!/usr/bin/env python3
"""Build the published copy of the mod index.

The repository keeps the full index: the merge base needs `direct` / `via` /
`depth` / `ai_reason` so the two sweeps can tell their layers apart. The browser
only needs what the market renders, so publishing trims descriptions and drops
bookkeeping fields. Target: keep the served file under 1 MB.

    python -I scripts/compact-index.py --in mods.json --out publish/mods.json
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

# Fields the market page actually renders or sorts on.
KEEP = ("id", "title", "preview", "description", "tags", "subs", "subs_total",
        "updated", "source")

# Card copy is clamped to a few lines anyway; search still works on this prefix.
DESC_LIMIT = 160


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--in", dest="src", default="mods.json")
    ap.add_argument("--out", default="publish/mods.json")
    ap.add_argument("--desc-limit", type=int, default=DESC_LIMIT)
    ap.add_argument("--max-kb", type=int, default=1024)
    args = ap.parse_args()

    data = json.loads(Path(args.src).read_text(encoding="utf-8"))
    rows = []
    for m in data.get("mods", []):
        row = {k: m[k] for k in KEEP if m.get(k) not in (None, "", [])}
        desc = row.get("description", "")
        if len(desc) > args.desc_limit:
            row["description"] = desc[: args.desc_limit].rstrip() + "…"
        rows.append(row)

    payload = {
        "generated_at": data.get("generated_at"),
        "total": len(rows),
        "counts": data.get("counts", {}),
        "mods": rows,
    }
    blob = json.dumps(payload, ensure_ascii=False, separators=(",", ":")).encode()

    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(blob)

    kb = len(blob) / 1024
    print(f"compact {args.src} -> {out}: {len(rows)} mods, {kb:.1f} KB")
    if kb > args.max_kb:
        print(f"warning: {kb:.1f} KB exceeds the {args.max_kb} KB budget")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
