#!/usr/bin/env python3
"""Enumerate every Project Zomboid workshop item through the official API.

The browse page stops at 1,000 pages (30,000 items); QueryFiles with a cursor
has no such ceiling, returns 100 items per call as JSON, and is the only way to
see all 77k. Requires a free Steam Web API key (STEAM_API_KEY or --key).

Output is one row per item with the metadata we can use for filtering:
title, description, tags, subscription counts, timestamps, size, preview.

Checkpointing: the cursor is written after every page, so a run can be resumed
by passing the same --checkpoint file again.
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import gzip
import json
import os
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

APPID = 108600
API = "https://api.steampowered.com/IPublishedFileService/QueryFiles/v1/"
UA = "zombiebuddy-pro/0.1 (mods indexer)"

# Steam ignores or rejects `page` past this value, so page mode can never see
# more than PAGE_LIMIT * per_page items. The rest has to be walked with a cursor.
PAGE_LIMIT = 500

# EPublishedFileQueryType
QUERY_TYPES = {
    "vote": 1,
    "publication": 2,
    "accepted": 3,
    "trend": 4,
    "notrated": 9,
    "votesasc": 10,
    "votesup": 11,
    "text": 12,
    "subscriptions": 13,
    "playtime": 14,
    "sessions": 17,
}


def opener(proxy: str | None) -> urllib.request.OpenerDirector:
    handlers: list[urllib.request.BaseHandler] = []
    if proxy:
        handlers.append(urllib.request.ProxyHandler({"http": proxy, "https": proxy}))
    return urllib.request.build_opener(*handlers)


def call(
    op: urllib.request.OpenerDirector,
    key: str,
    query_type: int,
    cursor: str,
    per_page: int,
    page_num: int = 0,
    retries: int = 5,
) -> dict:
    params = {
        "key": key,
        "appid": APPID,
        "creator_appid": APPID,
        "filetype": 0,
        "query_type": query_type,
        "numperpage": per_page,
        "return_short_description": "true",
        "return_tags": "true",
        "return_previews": "true",
        "return_metadata": "true",
    }
    if page_num:
        # page mode: each request is independent, which stays fast on long runs
        params["page"] = page_num
    else:
        params["cursor"] = cursor
    url = API + "?" + urllib.parse.urlencode(params)
    last: Exception | None = None
    for attempt in range(retries):
        try:
            req = urllib.request.Request(
                url, headers={"User-Agent": UA, "Accept-Encoding": "gzip"}
            )
            with op.open(req, timeout=45) as resp:
                raw = resp.read()
                if resp.headers.get("Content-Encoding", "").lower() == "gzip":
                    raw = gzip.decompress(raw)
                return json.loads(raw.decode("utf-8", "replace"))
        except urllib.error.HTTPError as err:
            last = err
            if err.code == 403:
                raise RuntimeError(
                    "403 from QueryFiles: API key missing, wrong, or out of quota"
                ) from err
            if err.code == 429:
                wait = 60 + attempt * 60
                print(f"  rate limited, sleeping {wait}s", file=sys.stderr, flush=True)
                time.sleep(wait)
            else:
                time.sleep(3 + attempt * 3)
        except Exception as err:  # noqa: BLE001 - network layer
            last = err
            time.sleep(3 + attempt * 3)
    raise RuntimeError(f"QueryFiles failed after {retries} tries: {last}")


def normalise(raw: dict) -> dict | None:
    pid = str(raw.get("publishedfileid") or "")
    if not pid or raw.get("banned"):
        return None
    title = (raw.get("title") or "").strip()
    if not title:
        return None
    tags = [
        t.get("display_name") or t.get("tag")
        for t in (raw.get("tags") or [])
        if isinstance(t, dict)
    ]
    return {
        "id": pid,
        "title": title,
        "creator": str(raw.get("creator") or ""),
        "preview": raw.get("preview_url") or "",
        "description": (
            raw.get("short_description") or raw.get("file_description") or ""
        ).strip(),
        "tags": [t for t in tags if t],
        "subs": int(raw.get("subscriptions") or 0),
        "favs": int(raw.get("favorited") or 0),
        "subs_total": int(raw.get("lifetime_subscriptions") or 0),
        "favs_total": int(raw.get("lifetime_favorited") or 0),
        "created": int(raw.get("time_created") or 0),
        "updated": int(raw.get("time_updated") or 0),
        "size": int(raw.get("file_size") or 0),
        "views": int(raw.get("views") or 0),
    }


def main() -> int:
    try:
        sys.stdout.reconfigure(line_buffering=True)
    except AttributeError:
        pass
    ap = argparse.ArgumentParser()
    ap.add_argument("--key", default=os.environ.get("STEAM_API_KEY", ""))
    ap.add_argument("--out", default="all-mods.json")
    ap.add_argument("--checkpoint", default=".cache/allmeta.cursor")
    ap.add_argument("--query-type", default="vote", choices=sorted(QUERY_TYPES))
    ap.add_argument("--per-page", type=int, default=100)
    ap.add_argument("--delay", type=float, default=0.6)
    ap.add_argument("--max-pages", type=int, default=0)
    ap.add_argument("--use-page", action="store_true")
    ap.add_argument("--start-page", type=int, default=1)
    ap.add_argument("--concurrency", type=int, default=1)
    ap.add_argument("--max-minutes", type=float, default=0)
    ap.add_argument("--proxy", default="")
    ap.add_argument("--no-proxy", action="store_true")
    args = ap.parse_args()

    if not args.key:
        print(
            "Need a Steam Web API key. Get one free at\n"
            "  https://steamcommunity.com/dev/apikey\n"
            "then export STEAM_API_KEY=... or pass --key.",
            file=sys.stderr,
        )
        return 2

    proxy = None if args.no_proxy else (args.proxy or None)
    op = opener(proxy)
    qtype = QUERY_TYPES[args.query_type]

    checkpoint = Path(args.checkpoint)
    jsonl = Path(args.out + ".jsonl")
    cursor = "*"
    items: dict[str, dict] = {}
    if jsonl.is_file():
        for line in jsonl.read_text(encoding="utf-8").splitlines():
            if not line.strip():
                continue
            try:
                mod = json.loads(line)
                items[mod["id"]] = mod
            except (json.JSONDecodeError, KeyError):
                pass
    if checkpoint.is_file():
        try:
            cursor = json.loads(checkpoint.read_text(encoding="utf-8")).get("cursor") or "*"
        except json.JSONDecodeError:
            cursor = "*"
    if items:
        print(f"resuming with {len(items)} items", flush=True)

    page = args.start_page - 1
    total = 0
    empty = 0
    deadline = time.time() + args.max_minutes * 60 if args.max_minutes else 0

    # Parallel page fetches. `page` is independent per request and the runner's
    # egress is not throttled by Steam (~124 pages/s at concurrency 128), but
    # Steam caps `page` at 500, so this mode covers at most 50k items. A full
    # 77k sweep still has to walk the cursor serially.
    if args.use_page and args.concurrency > 1:
        probe = call(
            op, args.key, qtype, "*", args.per_page, page_num=args.start_page
        )
        body = probe.get("response", {})
        total = int(body.get("total") or 0)
        wanted = max(1, -(-total // args.per_page))
        last_page = min(PAGE_LIMIT, wanted)
        if wanted > PAGE_LIMIT:
            print(
                f"page mode stops at {PAGE_LIMIT} pages "
                f"({PAGE_LIMIT * args.per_page} of {total} items); "
                f"the tail needs a cursor pass",
                file=sys.stderr,
                flush=True,
            )
        first_rows = body.get("publishedfiledetails") or []

        def ingest(rows: list[dict]) -> int:
            fresh = []
            for raw in rows:
                mod = normalise(raw)
                if mod and mod["id"] not in items:
                    items[mod["id"]] = mod
                    fresh.append(mod)
            if fresh:
                with jsonl.open("a", encoding="utf-8") as fh:
                    for mod in fresh:
                        fh.write(json.dumps(mod, ensure_ascii=False) + "\n")
            return len(fresh)

        added = ingest(first_rows)
        print(
            f"page {args.start_page}: +{added} "
            f"(total {len(items)}/{total}, {last_page} pages, "
            f"concurrency {args.concurrency})",
            flush=True,
        )

        def work(p: int) -> tuple[int, dict]:
            return p, call(
                op, args.key, qtype, "*", args.per_page, page_num=p
            )

        completed = 0
        failed = 0
        started = time.time()
        with cf.ThreadPoolExecutor(max_workers=args.concurrency) as pool:
            futures = [
                pool.submit(work, p)
                for p in range(args.start_page + 1, last_page + 1)
            ]
            for fut in cf.as_completed(futures):
                try:
                    p, data = fut.result()
                except Exception as exc:  # noqa: BLE001 - keep the pool going
                    failed += 1
                    print(f"  page failed: {exc}", file=sys.stderr, flush=True)
                    continue
                rows = data.get("response", {}).get("publishedfiledetails") or []
                ingest(rows)
                completed += 1
                if completed % 50 == 0:
                    elapsed = time.time() - started
                    rate = completed / elapsed if elapsed else 0.0
                    print(
                        f"[progress] {completed}/{last_page - args.start_page} pages "
                        f"items={len(items)} ok={completed - failed} fails={failed} "
                        f"{rate:.1f} pages/s",
                        flush=True,
                    )
        checkpoint.parent.mkdir(parents=True, exist_ok=True)
        checkpoint.write_text(json.dumps({"cursor": "", "page": last_page}),
                              encoding="utf-8")
        total = total or len(items)
    else:
      fails = 0
      streak = 0
      started = time.time()
      while True:
        if deadline and time.time() >= deadline:
            print(
                f"time budget reached at page {page}, stopping cleanly",
                flush=True,
            )
            break
        page += 1
        try:
            data = call(
                op,
                args.key,
                qtype,
                cursor,
                args.per_page,
                page_num=page if args.use_page else 0,
            )
        except Exception as exc:  # noqa: BLE001 - one bad page must not end the sweep
            fails += 1
            streak += 1
            print(f"page {page}: FAILED ({exc})", file=sys.stderr, flush=True)
            page -= 1
            if streak >= 5:
                print(
                    f"5 failures in a row at page {page + 1}; stopping",
                    file=sys.stderr,
                    flush=True,
                )
                break
            time.sleep(min(30, 2 * streak))
            continue
        streak = 0
        body = data.get("response", {})
        rows = body.get("publishedfiledetails") or []
        total = int(body.get("total") or total or 0)
        fresh = []
        for raw in rows:
            mod = normalise(raw)
            if mod and mod["id"] not in items:
                items[mod["id"]] = mod
                fresh.append(mod)
        next_cursor = body.get("next_cursor") or ""
        expected_pages = (
            min(PAGE_LIMIT, max(1, -(-total // args.per_page))) if total else 0
        )
        # One line per page, plus a roll-up every 25 so a long sweep still shows
        # where it is, how fast, and how many pages failed.
        print(
            f"page {page}: +{len(rows)} total {len(items)}/{total or '?'} "
            f"fails={fails}",
            flush=True,
        )
        if page % 25 == 0:
            elapsed = time.time() - started
            rate = page / elapsed if elapsed else 0.0
            left = max(0, (expected_pages or page) - page)
            eta = left / rate / 60 if rate else 0.0
            print(
                f"[progress] {page}/{expected_pages or '?'} pages "
                f"({page * 100 // expected_pages if expected_pages else 0}%) "
                f"items={len(items)} fails={fails} "
                f"{rate:.2f} pages/s eta={eta:.1f}m elapsed={elapsed / 60:.1f}m",
                flush=True,
            )
        if fresh:
            with jsonl.open("a", encoding="utf-8") as fh:
                for mod in fresh:
                    fh.write(json.dumps(mod, ensure_ascii=False) + "\n")
        checkpoint.parent.mkdir(parents=True, exist_ok=True)
        checkpoint.write_text(
            json.dumps({"cursor": next_cursor, "page": page}), encoding="utf-8"
        )
        if not rows:
            # page mode occasionally returns an empty body for a valid page;
            # retry the same page a couple of times before giving up
            expected = min(PAGE_LIMIT, max(1, -(-total // args.per_page))) if total else 0
            if args.use_page and expected and page < expected:
                empty += 1
                if empty <= 3:
                    print(f"  empty page {page}, retrying", file=sys.stderr, flush=True)
                    time.sleep(2)
                    page -= 1
                    continue
            break
        empty = 0
        if args.use_page:
            last_page = min(PAGE_LIMIT, max(1, -(-total // args.per_page)))
            if page >= last_page:
                break
        else:
            if not next_cursor:
                break
            cursor = next_cursor
        if args.max_pages and page - args.start_page + 1 >= args.max_pages:
            break
        time.sleep(args.delay)

    mods = sorted(items.values(), key=lambda m: (-m["subs_total"], m["title"].lower()))
    payload = {
        "generated_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "appid": APPID,
        "source": f"IPublishedFileService/QueryFiles query_type={args.query_type}",
        "total": len(mods),
        "mods": mods,
    }
    Path(args.out).write_text(
        json.dumps(payload, ensure_ascii=False, indent=1) + "\n", encoding="utf-8"
    )
    print(f"wrote {args.out}: {len(mods)} items", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
