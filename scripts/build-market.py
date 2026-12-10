#!/usr/bin/env python3
"""Merge the three discovery layers into the marketplace index.

Inputs:
  mods.json         - BFS result: items that declare ZB or a framework above it
  all-mods.json     - full workshop metadata (77k), used for text recall
  ai-review.json    - LLM verdicts for items that only mention ZB/VP in prose

Output market.json:
  - every direct/dependency item from the BFS
  - text-recall candidates the model marked "yes" (or "unsure" when --keep-unsure)
  - each row tagged with source: direct | deps | text
"""

from __future__ import annotations

import argparse
import json
import re
from datetime import datetime, timezone
from pathlib import Path

CANDIDATE = re.compile(
    r"zombie\s*buddy|\bzb\b|viewpoint|\bvp\b|first[\s-]*person|"
    r"shader|光影|渲染|第一人称",
    re.I,
)


def load_mods(path: Path) -> dict[str, dict]:
    data = json.loads(path.read_text(encoding="utf-8"))
    return {m["id"]: m for m in data["mods"]}


def load_ai(path: Path) -> dict[str, dict]:
    out: dict[str, dict] = {}
    if not path.is_file():
        return out
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        try:
            row = json.loads(line)
            out[row["id"]] = row
        except (json.JSONDecodeError, KeyError):
            pass
    return out


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--bfs", default="mods.json")
    ap.add_argument("--all", default="all-mods.json")
    ap.add_argument("--ai", default="ai-review.json")
    ap.add_argument("--out", default="market.json")
    ap.add_argument("--keep-unsure", action="store_true")
    ap.add_argument("--report", default="")
    args = ap.parse_args()

    bfs = load_mods(Path(args.bfs))
    ai = load_ai(Path(args.ai))
    all_path = Path(args.all)
    allm = load_mods(all_path) if all_path.is_file() else {}

    rows: dict[str, dict] = {}
    for mod in bfs.values():
        row = dict(mod)
        row["source"] = "direct" if mod.get("direct") else "deps"
        verdict = ai.get(mod["id"])
        if verdict:
            # keep it as a note only: the dependency itself is hard data
            row["ai"] = {
                "verdict": verdict.get("needs_zb"),
                "reason": verdict.get("reason", ""),
            }
        rows[row["id"]] = row

    text_added = 0
    if allm:
        for mod in allm.values():
            if mod["id"] in rows:
                continue
            blob = mod.get("title", "") + " " + (mod.get("description") or "")
            if not CANDIDATE.search(blob):
                continue
            verdict = ai.get(mod["id"])
            if not verdict:
                continue
            needs = verdict.get("needs_zb")
            if needs == "yes" or (args.keep_unsure and needs == "unsure"):
                row = dict(mod)
                row["source"] = "text"
                row["ai_reason"] = verdict.get("reason", "")
                rows[row["id"]] = row
                text_added += 1

    mods = sorted(
        rows.values(), key=lambda m: (-m.get("subs_total", 0), m["title"].lower())
    )
    payload = {
        "generated_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "appid": 108600,
        "total": len(mods),
        "counts": {
            "direct": sum(1 for m in mods if m["source"] == "direct"),
            "deps": sum(1 for m in mods if m["source"] == "deps"),
            "text": sum(1 for m in mods if m["source"] == "text"),
        },
        "workshop_total_scanned": len(allm),
        "mods": mods,
    }
    Path(args.out).write_text(
        json.dumps(payload, ensure_ascii=False, indent=1) + "\n", encoding="utf-8"
    )
    print(
        f"market.json: {payload['total']} mods "
        f"({payload['counts']['direct']} direct, {payload['counts']['deps']} deps, "
        f"{payload['counts']['text']} text), scanned {len(allm)}"
    )
    if args.report:
        Path(args.report).write_text(
            json.dumps(payload["counts"], ensure_ascii=False, indent=2), encoding="utf-8"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
