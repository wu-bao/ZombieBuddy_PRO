#!/usr/bin/env python3
"""Download the full description of every known workshop item.

`QueryFiles` returns a 256-character `short_description`, which hides anything
mentioning ZombieBuddy further down the page. `GetPublishedFileDetails` gives
the whole `description` (median ~2.9k chars) and takes 100 ids per request, so
the whole 77k catalogue costs 773 requests instead of 77k page scrapes.

Usage:
  python -I scripts/fetch-full-desc.py --probe 300              # sample
  python -I scripts/fetch-full-desc.py --concurrency 8          # full sweep
  python -I scripts/fetch-full-desc.py --resume                 # skip done ids

The jsonl is append-only and keyed by id, so an interrupted run resumes.
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import gzip
import json
import sys
import threading
import time
import urllib.parse
import urllib.request
from pathlib import Path

API = "https://api.steampowered.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/"
UA = "zombiebuddy-pro/0.1 (mods indexer)"
BATCH = 100

_LOCK = threading.Lock()


def opener(proxy: str | None) -> urllib.request.OpenerDirector:
    handlers: list[urllib.request.BaseHandler] = []
    if proxy:
        handlers.append(urllib.request.ProxyHandler({"http": proxy, "https": proxy}))
    return urllib.request.build_opener(*handlers)


def fetch_batch(
    op: urllib.request.OpenerDirector, ids: list[str], timeout: int, retries: int
) -> tuple[list[dict], str | None]:
    payload = [("itemcount", str(len(ids)))]
    payload += [(f"publishedfileids[{i}]", pid) for i, pid in enumerate(ids)]
    body = urllib.parse.urlencode(payload).encode()
    last = None
    for attempt in range(retries):
        try:
            req = urllib.request.Request(
                API, data=body, headers={"User-Agent": UA}
            )
            with op.open(req, timeout=timeout) as resp:
                data = json.loads(resp.read().decode("utf-8", "replace"))
            rows = (data.get("response") or {}).get("publishedfiledetails") or []
            return rows, None
        except Exception as err:  # noqa: BLE001
            last = getattr(err, "code", None) or type(err).__name__
            time.sleep(2 * (attempt + 1))
    return [], str(last)


def rows_to_records(rows: list[dict]) -> tuple[list[dict], int]:
    out: list[dict] = []
    skipped = 0
    for row in rows:
        pid = row.get("publishedfileid")
        if not pid:
            skipped += 1
            continue
        # result 1 = ok, 9 = deleted, 15 = banned, 24 = hidden
        if int(row.get("result") or 0) != 1:
            skipped += 1
            out.append({"id": str(pid), "description": "", "result": row.get("result")})
            continue
        out.append(
            {
                "id": str(pid),
                "title": row.get("title") or "",
                "description": row.get("description") or "",
                "updated": int(row.get("time_updated") or 0),
                "result": 1,
            }
        )
    return out, skipped


def load_ids(src: Path) -> list[str]:
    data = json.loads(src.read_text(encoding="utf-8"))
    rows = data.get("mods") or data.get("items") or []
    return [str(m["id"]) for m in rows if m.get("id")]


def load_done(out: Path) -> set[str]:
    if not out.is_file():
        return set()
    done: set[str] = set()
    with gzip.open(out, "rt", encoding="utf-8") if out.suffix == ".gz" else out.open(
        encoding="utf-8", errors="replace"
    ) as fh:
        for line in fh:
            if not line.strip():
                continue
            try:
                done.add(json.loads(line)["id"])
            except Exception:  # noqa: BLE001
                continue
    return done


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--input", default=".cache/allmeta/all-mods.json")
    ap.add_argument("--out", default=".cache/allmeta/full-desc.jsonl.gz")
    ap.add_argument("--concurrency", type=int, default=8)
    ap.add_argument("--probe", type=int, default=0, help="only N ids")
    ap.add_argument("--timeout", type=int, default=60)
    ap.add_argument("--retries", type=int, default=3)
    ap.add_argument("--proxy", default="")
    ap.add_argument("--no-proxy", action="store_true")
    ap.add_argument("--resume", action="store_true")
    args = ap.parse_args()

    ids = load_ids(Path(args.input))
    if not ids:
        print("no ids in input", file=sys.stderr)
        return 1
    if args.probe:
        ids = ids[: args.probe]

    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    done = load_done(out) if args.resume else set()
    todo = [i for i in ids if i not in done]
    batches = [todo[i : i + BATCH] for i in range(0, len(todo), BATCH)]
    print(
        f"ids={len(ids)} already_done={len(done)} todo={len(todo)} "
        f"batches={len(batches)} concurrency={args.concurrency}",
        flush=True,
    )
    if not batches:
        return 0

    proxy = None if args.no_proxy else (args.proxy or None)
    op = opener(proxy)

    def open_out():
        if out.suffix == ".gz":
            return gzip.open(out, "at", encoding="utf-8")
        return out.open("a", encoding="utf-8")

    ok = failed_batches = bad_result = 0
    started = time.time()
    with open_out() as fh, cf.ThreadPoolExecutor(
        max_workers=args.concurrency
    ) as pool:
        futures = {
            pool.submit(fetch_batch, op, batch, args.timeout, args.retries): batch
            for batch in batches
        }
        for fut in cf.as_completed(futures):
            rows, err = fut.result()
            if err:
                failed_batches += 1
                print(f"batch failed ({err}), {len(rows)} rows", file=sys.stderr, flush=True)
                continue
            records, skipped = rows_to_records(rows)
            bad_result += skipped
            with _LOCK:
                for rec in records:
                    fh.write(json.dumps(rec, ensure_ascii=False) + "\n")
                fh.flush()
            ok += len(records)
            processed = ok + bad_result
            if (processed // BATCH) % 20 == 0:
                elapsed = time.time() - started
                rate = processed / elapsed if elapsed else 0
                left = len(todo) - processed
                print(
                    f"[progress] {processed}/{len(todo)} "
                    f"ok={ok} skipped={bad_result} bad_batches={failed_batches} "
                    f"{rate:.0f}/s eta={left / rate / 60 if rate else 0:.1f}m "
                    f"elapsed={elapsed / 60:.1f}m",
                    flush=True,
                )

    elapsed = time.time() - started
    print(
        f"done ok={ok} skipped={bad_result} bad_batches={failed_batches} "
        f"in {elapsed / 60:.1f}m ({ok / elapsed:.0f}/s)",
        flush=True,
    )
    return 0 if failed_batches == 0 else 3


if __name__ == "__main__":
    raise SystemExit(main())
