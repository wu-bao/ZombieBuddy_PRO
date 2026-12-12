#!/usr/bin/env python3
"""Incremental ZB judgement: only the workshop items added since the last run.

The full sweep is already in zb-final.jsonl, so nothing there is re-judged.
This script diffs the current full-desc dump against that baseline, sends the
new ids to an OpenAI-compatible endpoint (Agnes / DeepSeek / anything), and
optionally merges the verdicts back into the main files.

New items are cheap (a few dozen a day), so every new row goes to the model;
no need for the keyword funnel here.

  # just show what is new
  python -I scripts/zb-incremental.py --dry-run

  # judge new rows and merge
  python -I scripts/zb-incremental.py --merge \
      --base-url https://apihub.agnes-ai.com/v1 --model agnes-3.0-flash \
      --key "$AGNES_KEY"

  # only items touched in the last 7 days (new OR updated)
  python -I scripts/zb-incremental.py --since 7 --dry-run
"""

from __future__ import annotations

import argparse
import gzip
import json
import os
import re
import sys
import threading
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path

try:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
except Exception:
    pass

HERE = Path(__file__).resolve().parent
PROMPT = (HERE / "zb-prompt.txt").read_text(encoding="utf-8")
KEY_RE = re.compile(r"zombie\s*buddy|viewpoint|\bzb\b|\bvp\b", re.I)


def load_jsonl(path: Path) -> list[dict]:
    rows = []
    if not path.exists():
        return rows
    with open(path, encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if line:
                try:
                    rows.append(json.loads(line))
                except json.JSONDecodeError:
                    pass
    return rows


def load_desc(path: Path) -> dict[str, dict]:
    opener = gzip.open if path.suffix == ".gz" else open
    out: dict[str, dict] = {}
    with opener(path, "rt", encoding="utf-8", errors="replace") as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            try:
                o = json.loads(line)
            except json.JSONDecodeError:
                continue
            out[o["id"]] = o
    return out


def call(url: str, key: str, model: str, batch: list[dict], max_tokens: int,
         retries: int = 5):
    payload = {"model": model, "temperature": 0, "max_tokens": max_tokens,
               "messages": [
                   {"role": "system", "content": PROMPT},
                   {"role": "user", "content": json.dumps(
                       [{"id": r["id"], "title": r["title"],
                         "description": (r.get("description") or "")[:4000]}
                        for r in batch], ensure_ascii=False)},
               ]}
    body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
    for attempt in range(retries):
        try:
            req = urllib.request.Request(
                url, data=body,
                headers={"Authorization": "Bearer " + key,
                         "Content-Type": "application/json"})
            resp = json.loads(urllib.request.urlopen(req, timeout=180).read())
            txt = resp["choices"][0]["message"]["content"].strip()
            if txt.startswith("```"):
                txt = txt.split("```")[1]
                if txt.startswith("json"):
                    txt = txt[4:]
            obj = json.loads(txt[txt.find("{"):txt.rfind("}") + 1])
            res = obj.get("results")
            if not isinstance(res, list):
                raise ValueError("results is not a list")
            return res, resp.get("usage", {})
        except urllib.error.HTTPError as e:
            if e.code in (429, 500, 502, 503, 504):
                time.sleep(min(30 * (attempt + 1), 120))
                continue
            raise
        except Exception:
            time.sleep(5 * (attempt + 1))
    return None, {}


def merge(increment: Path, final: Path, yes_tsv: Path, meta_path: Path):
    rows = load_jsonl(final)
    seen = {r["id"] for r in rows}
    added = 0
    for r in load_jsonl(increment):
        if r["id"] in seen:
            continue
        rows.append({"id": r["id"], "title": r["title"],
                     "needs_zb": r["needs_zb"], "source": "llm",
                     "confidence": "incremental", "reason": r.get("reason", "")})
        seen.add(r["id"])
        added += 1
    with open(final, "w", encoding="utf-8") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    meta = {}
    if meta_path.is_file():
        meta = {m["id"]: m for m in
                json.load(open(meta_path, encoding="utf-8"))["mods"]}
    yes = [r for r in rows if r["needs_zb"] == "yes"]
    yes.sort(key=lambda r: -meta.get(r["id"], {}).get("subs_total", 0))
    with open(yes_tsv, "w", encoding="utf-8") as f:
        f.write("id\ttitle\tconfidence\tsubs_total\tis_zb\n")
        for r in yes:
            core = "core" if any(k in r["title"].lower()
                                 for k in ("viewpoint", "zombiebuddy")) else ""
            f.write(f"{r['id']}\t{r['title']}\t{r['confidence']}\t"
                    f"{meta.get(r['id'], {}).get('subs_total', 0)}\t{core}\n")
    print(f"merged {added} new rows -> {final.name} "
          f"(total {len(rows)}, yes {len(yes)})", flush=True)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--baseline", default=".cache/allmeta/zb-final.jsonl")
    ap.add_argument("--desc", default=".cache/allmeta/full-desc.jsonl.gz")
    ap.add_argument("--out", default=".cache/allmeta/zb-increment.jsonl")
    ap.add_argument("--final", default=".cache/allmeta/zb-final.jsonl")
    ap.add_argument("--yes-tsv", default=".cache/allmeta/zb-yes.tsv")
    ap.add_argument("--meta", default=".cache/allmeta/all-mods.json")
    ap.add_argument("--since", type=int, default=0,
                    help="only items updated within N days (0 = new ids only)")
    ap.add_argument("--batch", type=int, default=20)
    ap.add_argument("--max-tokens", type=int, default=0)
    ap.add_argument("--concurrency", type=int, default=3)
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--merge", action="store_true")
    ap.add_argument("--key", default=os.environ.get("AGNES_KEY")
                    or os.environ.get("DEEPSEEK_API_KEY", ""))
    ap.add_argument("--base-url", default=os.environ.get("AGNES_BASE_URL",
                    "https://apihub.agnes-ai.com/v1"))
    ap.add_argument("--model", default=os.environ.get("AGNES_MODEL",
                    "agnes-3.0-flash"))
    args = ap.parse_args()

    baseline = load_jsonl(Path(args.baseline))
    done = {r["id"] for r in baseline}
    current = load_desc(Path(args.desc))
    print(f"baseline={len(done)} current={len(current)}", flush=True)

    cutoff = 0
    if args.since:
        cutoff = int(time.time()) - args.since * 86400

    new: list[dict] = []
    for i, o in current.items():
        if i in done:
            continue
        updated = 0
        try:
            updated = int(o.get("updated") or 0)
        except (TypeError, ValueError):
            pass
        if cutoff and updated < cutoff:
            continue
        new.append({"id": i, "title": o.get("title", ""),
                    "description": o.get("description") or "",
                    "updated": updated})
    new.sort(key=lambda r: -r["updated"])

    print(f"\n新增 {len(new)} 条（按更新时间倒序）:", flush=True)
    for r in new[:60]:
        mark = "VP命中" if KEY_RE.search(r["title"] + " " + r["description"][:500]) else "      "
        ts = time.strftime("%Y-%m-%d", time.localtime(r["updated"])) if r["updated"] else "   ?    "
        print(f"  [{mark}] {ts}  {r['title'][:56]}", flush=True)
    if len(new) > 60:
        print(f"  ... 还有 {len(new) - 60} 条", flush=True)

    if not new:
        print("没有新增，结束。", flush=True)
        return 0
    if args.dry_run:
        print("--dry-run，不发送请求。", flush=True)
        return 0
    if not args.key:
        print("需要 --key 或环境变量 AGNES_KEY / DEEPSEEK_API_KEY", file=sys.stderr)
        return 2

    max_tokens = args.max_tokens or max(1024, args.batch * 80)
    batches = [new[i:i + args.batch] for i in range(0, len(new), args.batch)]
    url = args.base_url.rstrip("/") + "/chat/completions"
    lock = threading.Lock()
    out = open(args.out, "a", encoding="utf-8")
    stats = {"ok": 0, "fail": 0, "missing": 0, "prompt": 0, "completion": 0}

    def work(b):
        res, usage = call(url, args.key, args.model, b, max_tokens)
        return b, res, usage

    with ThreadPoolExecutor(max_workers=args.concurrency) as ex:
        futs = [ex.submit(work, b) for b in batches]
        for n, fut in enumerate(as_completed(futs), 1):
            b, results, usage = fut.result()
            with lock:
                if results is None:
                    stats["fail"] += 1
                    print(f"batch {n}/{len(batches)} FAILED", flush=True)
                    continue
                by_id = {r["id"]: r for r in results
                         if isinstance(r, dict) and isinstance(r.get("id"), str)}
                for row in b:
                    r = by_id.get(row["id"])
                    if not r:
                        stats["missing"] += 1
                        continue
                    out.write(json.dumps({
                        "id": row["id"], "title": row["title"],
                        "needs_zb": r.get("needs_zb", "unsure"),
                        "reason": r.get("reason", ""),
                    }, ensure_ascii=False) + "\n")
                out.flush()
                stats["ok"] += 1
                stats["prompt"] += usage.get("prompt_tokens", 0)
                stats["completion"] += usage.get("completion_tokens", 0)
                if n % 10 == 0 or n == len(batches):
                    print(f"batch {n}/{len(batches)} ok={stats['ok']} "
                          f"tok_in={stats['prompt']} tok_out={stats['completion']}",
                          flush=True)
    out.close()

    written = {json.loads(l)["id"] for l in open(args.out, encoding="utf-8")
               if l.strip()}
    missing = [r["id"] for r in new if r["id"] not in written]
    if missing:
        print(f"未判定 {len(missing)} 条，再跑一次会自动补（断点续跑）", flush=True)
    print(f"完成: {len(written)}/{len(new)} -> {args.out}", flush=True)

    if args.merge:
        merge(Path(args.out), Path(args.final), Path(args.yes_tsv),
              Path(args.meta))
    return 0


if __name__ == "__main__":
    sys.exit(main())
