#!/usr/bin/env python3
"""Collect every Steam Workshop item that depends on ZombieBuddy.

Steam's browse page for an item's "required by" listing is fully server
rendered: the React Query payload sits in the HTML as a JSON string. We read
that payload instead of the DOM, so one request per page of 30 is enough.

"Complete" here means: walk every section and every sort order, dedupe by
publishedfileid, and keep going until the reported total_pages is exhausted.
Different sorts expose different items when a listing shifts under us, so the
union is what we publish.

Usage:
  python -I scripts/fetch-mods.py                 # full sweep, writes mods.json
  python -I scripts/fetch-mods.py --probe         # show counts per sort/section
  python -I scripts/fetch-mods.py --sorts trend   # quick single-sort run
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import gzip
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

APPID = 108600
ZB_ID = "3619862853"
BASE = "https://steamcommunity.com/workshop/browse/"
UA = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
    "(KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36"
)

SECTIONS = ["readytouseitems", "collections", "art", "screenshots", "videos"]
SORTS = ["trend", "mostrecent", "toprated", "mostsubscribed", "mostfavorited"]


# ---------------------------------------------------------------- fetching


def opener(proxy: str | None) -> urllib.request.OpenerDirector:
    handlers: list[urllib.request.BaseHandler] = []
    if proxy:
        handlers.append(
            urllib.request.ProxyHandler({"http": proxy, "https": proxy})
        )
    return urllib.request.build_opener(*handlers)


def read_body(resp) -> str:
    """Decode a response, inflating gzip when the server used it.

    Steam serves these pages at ~90 KB compressed against ~520 KB plain, so
    asking for gzip cuts the bandwidth cost of a full sweep by about 80%.
    """
    raw = resp.read()
    if resp.headers.get("Content-Encoding", "").lower() == "gzip":
        raw = gzip.decompress(raw)
    return raw.decode("utf-8", "replace")


def fetch(op: urllib.request.OpenerDirector, url: str, retries: int = 3) -> str:
    last: Exception | None = None
    for attempt in range(retries):
        req = urllib.request.Request(
            url,
            headers={
                "User-Agent": UA,
                "Accept": "text/html,application/xhtml+xml",
                "Accept-Language": "en-US,en;q=0.9",
                "Accept-Encoding": "gzip",
            },
        )
        try:
            with op.open(req, timeout=45) as resp:
                return read_body(resp)
        except (urllib.error.URLError, TimeoutError, OSError) as err:
            last = err
            time.sleep(2 + attempt * 3)
    raise RuntimeError(f"fetch failed: {url}: {last}")


# ---------------------------------------------------------------- parsing


def unescape(text: str) -> str:
    """Undo one level of JSON string escaping."""
    out: list[str] = []
    i, n = 0, len(text)
    simple = {
        "n": "\n",
        "t": "\t",
        "r": "\r",
        "b": "\b",
        "f": "\f",
        '"': '"',
        "\\": "\\",
        "/": "/",
    }
    while i < n:
        c = text[i]
        if c == "\\" and i + 1 < n:
            d = text[i + 1]
            if d in simple:
                out.append(simple[d])
                i += 2
                continue
            if d == "u" and i + 5 < n:
                try:
                    out.append(chr(int(text[i + 2 : i + 6], 16)))
                    i += 6
                    continue
                except ValueError:
                    pass
            out.append(d)
            i += 2
            continue
        out.append(c)
        i += 1
    return "".join(out)


DECODER = json.JSONDecoder()


def parse_page(html: str) -> dict | None:
    """Pull the browse payload out of a rendered page."""
    text = unescape(html)
    best = None
    for match in re.finditer(r'"results":\[', text):
        start = match.end() - 1
        try:
            results, _ = DECODER.raw_decode(text[start:])
        except json.JSONDecodeError:
            continue
        if not isinstance(results, list):
            continue
        if best is None or len(results) > len(best):
            best = results
    if best is None:
        return None

    def number(key: str) -> int:
        m = re.search(rf'"{key}":(\d+)', text)
        return int(m.group(1)) if m else 0

    return {
        "results": best,
        "current_page": number("current_page"),
        "total_pages": number("total_pages"),
        "total_count": number("total_count"),
    }


def page_url(section: str, sort: str, page: int) -> str:
    return (
        f"{BASE}?appid={APPID}&childpublishedfileid={ZB_ID}"
        f"&browsesort={sort}&section={section}&actualsort={sort}&p={page}"
    )


def normalise(raw: dict) -> dict | None:
    pid = str(raw.get("publishedfileid") or "")
    if not pid or pid == ZB_ID:
        return None
    if raw.get("banned"):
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
        "description": (raw.get("short_description") or "").strip(),
        "tags": [t for t in tags if t],
        "subs": int(raw.get("subscriptions") or 0),
        "favs": int(raw.get("favorited") or 0),
        "subs_total": int(raw.get("lifetime_subscriptions") or 0),
        "favs_total": int(raw.get("lifetime_favorited") or 0),
        "created": int(raw.get("time_created") or 0),
        "updated": int(raw.get("time_updated") or 0),
        "size": int(raw.get("file_size") or 0),
        "children": int(raw.get("num_children") or 0),
    }


# ---------------------------------------------------------------- driving


def sweep(
    op: urllib.request.OpenerDirector,
    section: str,
    sort: str,
    cache: Path | None,
    delay: float,
    verbose: bool,
    concurrency: int = 1,
) -> tuple[list[dict], int, int]:
    """Walk one section/sort until the last page. Returns items, pages, total."""
    collected: list[dict] = []
    total_pages = 0
    total_count = 0

    def load_page(page: int) -> str | None:
        url = page_url(section, sort, page)
        cached = cache / f"{section}-{sort}-{page}.html" if cache else None
        if cached and cached.is_file() and cached.stat().st_size > 50_000:
            return cached.read_text(encoding="utf-8", errors="replace")
        html = fetch(op, url)
        if cached:
            cached.parent.mkdir(parents=True, exist_ok=True)
            cached.write_text(html, encoding="utf-8")
        time.sleep(delay)
        return html

    first = load_page(1)
    data = parse_page(first) if first else None
    if data is None:
        if verbose:
            print(f"  ! {section}/{sort} p1: no payload", file=sys.stderr)
        return collected, 0, 0

    total_pages = data["total_pages"]
    total_count = data["total_count"]
    collected.extend(m for m in (normalise(r) for r in data["results"]) if m)
    if verbose:
        print(
            f"  {section}/{sort} p1/{total_pages} +{len(collected)}",
            flush=True,
        )

    pages = list(range(2, total_pages + 1))
    if concurrency > 1 and pages:
        with cf.ThreadPoolExecutor(max_workers=concurrency) as pool:
            for page_no, html in zip(pages, pool.map(load_page, pages)):
                page_data = parse_page(html) if html else None
                if page_data is None:
                    continue
                batch = [
                    m for m in (normalise(r) for r in page_data["results"]) if m
                ]
                collected.extend(batch)
                if verbose:
                    print(
                        f"  {section}/{sort} p{page_no}/{total_pages} "
                        f"+{len(batch)} (total {len(collected)})",
                        flush=True,
                    )
    else:
        for page_no in pages:
            html = load_page(page_no)
            page_data = parse_page(html) if html else None
            if page_data is None:
                continue
            batch = [m for m in (normalise(r) for r in page_data["results"]) if m]
            collected.extend(batch)
            if verbose:
                print(
                    f"  {section}/{sort} p{page_no}/{total_pages} "
                    f"+{len(batch)} (total {len(collected)})",
                    flush=True,
                )
    return collected, total_pages, total_count


def main() -> int:
    try:
        sys.stdout.reconfigure(line_buffering=True)
    except AttributeError:
        pass
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default="mods.json")
    ap.add_argument("--cache", default=".cache/workshop")
    ap.add_argument("--no-cache", action="store_true")
    ap.add_argument("--proxy", default=os.environ.get("HTTPS_PROXY") or "http://127.0.0.1:7890")
    ap.add_argument("--no-proxy", action="store_true")
    ap.add_argument("--delay", type=float, default=1.0)
    ap.add_argument("--concurrency", type=int, default=1)
    ap.add_argument("--sorts", default=",".join(SORTS))
    ap.add_argument("--sections", default=",".join(SECTIONS))
    ap.add_argument("--probe", action="store_true")
    ap.add_argument("--quiet", action="store_true")
    args = ap.parse_args()

    proxy = None if args.no_proxy else args.proxy
    op = opener(proxy)
    cache = None if args.no_cache else Path(args.cache)
    sections = [s.strip() for s in args.sections.split(",") if s.strip()]
    sorts = [s.strip() for s in args.sorts.split(",") if s.strip()]
    verbose = not args.quiet

    if args.probe:
        for section in sections:
            for sort in sorts:
                html = fetch(op, page_url(section, sort, 1))
                data = parse_page(html)
                if data is None:
                    print(f"{section:16} {sort:16} -> no payload")
                    continue
                print(
                    f"{section:16} {sort:16} -> "
                    f"total_count={data['total_count']:5d} "
                    f"total_pages={data['total_pages']:3d} "
                    f"page1={len(data['results'])}"
                )
                time.sleep(args.delay)
        return 0

    merged: dict[str, dict] = {}
    stats: list[str] = []
    for section in sections:
        for sort in sorts:
            if verbose:
                print(f"[{section}/{sort}]")
            items, pages, total = sweep(
                op, section, sort, cache, args.delay, verbose, args.concurrency
            )
            if total == 0 and pages == 0 and not items:
                if verbose:
                    print("  (empty)")
                continue
            before = len(merged)
            for item in items:
                merged.setdefault(item["id"], item)
            stats.append(
                f"{section}/{sort}: {len(items)} rows, {len(set(i['id'] for i in items))} ids, "
                f"{pages}p report {total} total, {len(merged) - before} new"
            )

    mods = sorted(
        merged.values(),
        key=lambda m: (-m["subs_total"], -m["subs"], m["title"].lower()),
    )
    payload = {
        "generated_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "appid": APPID,
        "zombiebuddy_id": ZB_ID,
        "total": len(mods),
        "mods": mods,
    }
    out = Path(args.out)
    out.write_text(
        json.dumps(payload, ensure_ascii=False, indent=1) + "\n", encoding="utf-8"
    )

    print()
    for line in stats:
        print(line)
    print(f"\nwrote {out} — {len(mods)} unique mods")
    return 0


if __name__ == "__main__":
    sys.exit(main())
