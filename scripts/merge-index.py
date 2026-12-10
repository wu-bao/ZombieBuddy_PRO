#!/usr/bin/env python3
"""Merge one layer of the mod index and report what changed.

The fast sweep owns the dependency layer (direct + deps); the full sweep owns
the text layer. Each one reads the live index, replaces only its own layer and
leaves the other untouched — so the two workflows never overwrite each other.

Prints a human-readable diff (added / removed / changed) and optionally writes
it as JSON for the commit message and logs.
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path


def load(path: Path) -> dict[str, dict]:
    if not path.is_file():
        return {}
    data = json.loads(path.read_text(encoding="utf-8"))
    return {m["id"]: m for m in data.get("mods", [])}


# The loader itself never appears in its own dependents list, so the dependency
# sweep can never produce it. Keep whatever the live index has.
PROTECTED = {"3619862853"}


def is_text(mod: dict) -> bool:
    return mod.get("source") == "text"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--old", required=True, help="live index, may not exist")
    ap.add_argument("--fresh", required=True, help="this run's output")
    ap.add_argument("--layer", choices=["deps", "text"], required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--report", default="mods-diff.json")
    ap.add_argument("--show", type=int, default=20)
    args = ap.parse_args()

    old = load(Path(args.old))
    fresh = load(Path(args.fresh))

    def mine(mod: dict) -> bool:
        return is_text(mod) if args.layer == "text" else not is_text(mod)

    kept = {i: m for i, m in old.items() if not mine(m)}
    merged = dict(kept)
    merged.update(fresh)
    for pid in PROTECTED:
        if pid in old and pid not in merged:
            merged[pid] = old[pid]

    added = [fresh[i] for i in fresh if i not in old]
    removed = [
        old[i]
        for i in old
        if mine(old[i]) and i not in fresh and i not in PROTECTED
    ]
    changed = []
    for i, new in fresh.items():
        prev = old.get(i)
        if not prev:
            continue
        before = int(prev.get("subs_total") or 0)
        after = int(new.get("subs_total") or 0)
        if before != after:
            changed.append((prev, new, after - before))

    mods = sorted(
        merged.values(), key=lambda m: (-m.get("subs_total", 0), m["title"].lower())
    )
    counts = {"direct": 0, "deps": 0, "text": 0}
    for m in mods:
        src = m.get("source") or ("direct" if m.get("direct") else "deps")
        counts[src if src in counts else "deps"] += 1

    payload = {
        "total": len(mods),
        "counts": counts,
        "mods": mods,
    }
    Path(args.out).write_text(
        json.dumps(payload, ensure_ascii=False, indent=1) + "\n", encoding="utf-8"
    )

    report = {
        "layer": args.layer,
        "total": len(mods),
        "counts": counts,
        "added": len(added),
        "removed": len(removed),
        "changed": len(changed),
        "added_items": [{"id": m["id"], "title": m["title"]} for m in added],
        "removed_items": [{"id": m["id"], "title": m["title"]} for m in removed],
        "changed_items": [
            {
                "id": n["id"],
                "title": n["title"],
                "delta": delta,
                "from": int(p.get("subs_total") or 0),
                "to": int(n.get("subs_total") or 0),
            }
            for p, n, delta in changed
        ],
    }
    Path(args.report).write_text(
        json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )

    print(f"layer={args.layer} total={len(mods)} counts={counts}")
    print(f"added={len(added)} removed={len(removed)} changed={len(changed)}")
    for m in added[: args.show]:
        print(f"  + {m['id']} {m['title'][:60]}")
    for m in removed[: args.show]:
        print(f"  - {m['id']} {m['title'][:60]}")
    for prev, new, delta in sorted(changed, key=lambda t: -abs(t[2]))[: args.show]:
        print(f"  ~ {new['id']} {new['title'][:50]} ({delta:+d} subs)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
