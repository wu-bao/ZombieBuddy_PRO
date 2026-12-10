#!/usr/bin/env python3
"""Expand the ZombieBuddy dependency set to the full ecosystem.

The direct listing (`childpublishedfileid=3619862853`) only finds items that
declare ZombieBuddy themselves. Frameworks built on top of it — Project
Viewpoint above all — have their own dependents, and those patches and add-ons
are part of the same ecosystem even though they never name ZombieBuddy.

This walks that graph breadth first:
  1. start from the direct dependents in mods.json
  2. treat high-subscription / framework-looking items as intermediate layers
  3. pull their dependents too, and recurse a bounded number of levels

Every item keeps the route it was found by, so the launcher can badge direct
ZB mods differently from Viewpoint patches.
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import gzip
import importlib.util
import json
import os
import re
import sys
import time
import urllib.error
import urllib.parse
from collections import deque
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("fetchmods", HERE / "fetch-mods.py")
fetchmods = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fetchmods)

APPID = fetchmods.APPID
ZB_ID = fetchmods.ZB_ID
page_url = fetchmods.page_url
parse_page = fetchmods.parse_page
normalise = fetchmods.normalise
opener = fetchmods.opener

FRAMEWORK = re.compile(
    r"viewpoint|framework|library|\bapi\b|engine|\bcore\b|extension|loader|"
    r"template|sdk|mod check|base mod",
    re.I,
)


def fetch_html(op, url: str, delay: float, retries: int = 6) -> str:
    last = None
    for attempt in range(retries):
        try:
            req = __import__("urllib.request").request.Request(
                url,
                headers={
                    "User-Agent": fetchmods.UA,
                    "Accept": "text/html,application/xhtml+xml",
                    "Accept-Language": "en-US,en;q=0.9",
                    "Accept-Encoding": "gzip",
                },
            )
            with op.open(req, timeout=45) as resp:
                return fetchmods.read_body(resp)
        except urllib.error.HTTPError as err:
            last = err
            if err.code == 429:
                # anonymous browse is throttled hard; a two minute pause is
                # enough for the window to reopen in practice
                wait = 150 + attempt * 60
                print(f"  rate limited, sleeping {wait}s", file=sys.stderr, flush=True)
                time.sleep(wait)
            else:
                time.sleep(8 + attempt * 8)
        except Exception as err:  # noqa: BLE001 - network layer
            last = err
            time.sleep(8 + attempt * 8)
    raise RuntimeError(f"fetch failed: {url}: {last}")


API = "https://api.steampowered.com/IPublishedFileService/QueryFiles/v1/"


def api_page(
    op, key: str, item_id: str, cursor: str, per_page: int = 100
) -> tuple[list[dict], str, int]:
    """One QueryFiles page for "items that reference item_id"."""
    params = {
        "key": key,
        "appid": APPID,
        "query_type": 1,
        "child_publishedfileid": item_id,
        "cursor": cursor,
        "numperpage": per_page,
        "return_short_description": "true",
        "return_tags": "true",
        "return_previews": "true",
        "return_metadata": "true",
    }
    url = API + "?" + urllib.parse.urlencode(params)
    req = __import__("urllib.request").request.Request(
        url, headers={"User-Agent": fetchmods.UA, "Accept-Encoding": "gzip"}
    )
    last = None
    for attempt in range(6):
        try:
            with op.open(req, timeout=45) as resp:
                raw = resp.read()
                if resp.headers.get("Content-Encoding", "").lower() == "gzip":
                    raw = gzip.decompress(raw)
                body = json.loads(raw.decode("utf-8", "replace")).get("response", {})
                rows = body.get("publishedfiledetails") or []
                return rows, body.get("next_cursor") or "", int(body.get("total") or 0)
        except urllib.error.HTTPError as err:
            last = err
            if err.code == 403:
                raise RuntimeError("QueryFiles 403: key rejected or quota spent") from err
            wait = 90 + attempt * 60 if err.code == 429 else 5 + attempt * 5
            print(f"  api retry {attempt} ({err.code}), sleeping {wait}s",
                  file=sys.stderr, flush=True)
            time.sleep(wait)
        except Exception as err:  # noqa: BLE001
            last = err
            time.sleep(5 + attempt * 5)
    raise RuntimeError(f"QueryFiles failed: {last}")


def api_dependents(
    op, key: str, item_id: str, delay: float, verbose: bool
) -> tuple[list[dict], int]:
    out: list[dict] = []
    cursor = "*"
    total = 0
    while True:
        rows, cursor, raw_total = api_page(op, key, item_id, cursor)
        total = max(total, raw_total)
        out.extend(m for m in (normalise(r) for r in rows) if m)
        if verbose:
            print(f"    {item_id} api +{len(rows)} ({len(out)}/{total})", flush=True)
        if not rows or not cursor:
            break
        time.sleep(delay)
    return out, total


def dependents(
    op, item_id: str, cache: Path | None, delay: float, verbose: bool
) -> tuple[list[dict], int]:
    """All items that declare `item_id` as required."""
    out: list[dict] = []
    page = 1
    total_pages = 1
    total_count = 0
    while page <= total_pages:
        url = page_url("readytouseitems", "trend", page).replace(
            f"childpublishedfileid={ZB_ID}", f"childpublishedfileid={item_id}"
        )
        cached = cache / f"deps-{item_id}-{page}.html" if cache else None
        if cached and cached.is_file() and cached.stat().st_size > 50_000:
            html = cached.read_text(encoding="utf-8", errors="replace")
        else:
            html = fetch_html(op, url, delay)
            if cached:
                cached.parent.mkdir(parents=True, exist_ok=True)
                cached.write_text(html, encoding="utf-8")
            time.sleep(delay)
        data = parse_page(html)
        if data is None:
            break
        total_pages = data["total_pages"] or 1
        total_count = max(total_count, data["total_count"])
        out.extend(m for m in (normalise(r) for r in data["results"]) if m)
        if verbose:
            print(
                f"    {item_id} p{page}/{total_pages} +{len(data['results'])}",
                flush=True,
            )
        page += 1
    return out, total_count


def main() -> int:
    try:
        sys.stdout.reconfigure(line_buffering=True)
    except AttributeError:
        pass
    ap = argparse.ArgumentParser()
    ap.add_argument("--mods", default="mods.json")
    ap.add_argument("--out", default="mods.json")
    ap.add_argument("--cache", default=".cache/workshop")
    ap.add_argument("--proxy", default="http://127.0.0.1:7890")
    ap.add_argument("--no-proxy", action="store_true")
    ap.add_argument("--delay", type=float, default=0.9)
    ap.add_argument("--key", default=os.environ.get("STEAM_API_KEY", ""))
    ap.add_argument("--min-subs", type=int, default=0)
    ap.add_argument("--child-subs", type=int, default=1000)
    ap.add_argument("--depth", type=int, default=2)
    ap.add_argument("--concurrency", type=int, default=1)
    ap.add_argument("--max-expand", type=int, default=1200)
    ap.add_argument("--quiet", action="store_true")
    args = ap.parse_args()

    verbose = not args.quiet
    base = json.loads(Path(args.mods).read_text(encoding="utf-8"))
    items: dict[str, dict] = {}
    for m in base.get("mods", []):
        m = dict(m)
        m.setdefault("direct", True)
        m.setdefault("via", "zombiebuddy")
        items[m["id"]] = m

    op = opener(None if args.no_proxy else args.proxy)
    cache = Path(args.cache)

    def candidate(item: dict, threshold: int) -> bool:
        return item["subs_total"] >= threshold or bool(FRAMEWORK.search(item["title"]))

    queue = deque()
    for item in items.values():
        if candidate(item, args.min_subs):
            queue.append((item["id"], 1, item["id"]))
    seen_expand: set[str] = set()
    expanded = 0
    requests_pages = 0

    out = Path(args.out)

    def write_out(expanded_nodes: int) -> None:
        mods = sorted(
            items.values(),
            key=lambda m: (-m["subs_total"], -m["subs"], m["title"].lower()),
        )
        payload = {
            "generated_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
            "appid": APPID,
            "zombiebuddy_id": ZB_ID,
            "total": len(mods),
            "direct": sum(1 for m in mods if m.get("direct")),
            "expanded_nodes": expanded_nodes,
            "mods": mods,
        }
        out.write_text(
            json.dumps(payload, ensure_ascii=False, indent=1) + "\n",
            encoding="utf-8",
        )

    def expand_one(item_id: str) -> tuple[list[dict], int]:
        if args.key:
            return api_dependents(op, args.key, item_id, args.delay, verbose)
        return dependents(op, item_id, cache, args.delay, verbose)

    while queue and expanded < args.max_expand:
        batch: list[tuple[str, int, str]] = []
        while (
            queue
            and len(batch) < args.concurrency
            and expanded + len(batch) < args.max_expand
        ):
            item_id, depth, origin = queue.popleft()
            if item_id in seen_expand:
                continue
            seen_expand.add(item_id)
            batch.append((item_id, depth, origin))
        if not batch:
            break

        if verbose:
            for item_id, depth, _ in batch:
                title = items[item_id]["title"] if item_id in items else item_id
                print(f"[d{depth}] {item_id} {title[:50]}", flush=True)

        outcomes: list[tuple[list[dict], int] | None] = [None] * len(batch)
        if args.concurrency > 1 and len(batch) > 1:
            with cf.ThreadPoolExecutor(max_workers=len(batch)) as pool:
                outcomes = list(pool.map(lambda it: expand_one(it[0]), batch))
        else:
            outcomes = [expand_one(it[0]) for it in batch]

        for (item_id, depth, origin), outcome in zip(batch, outcomes):
            expanded += 1
            if outcome is None:
                continue
            found, total = outcome
            new = 0
            for mod in found:
                if mod["id"] in items:
                    continue
                mod["direct"] = False
                mod["via"] = origin if origin != ZB_ID else "zombiebuddy"
                mod["depth"] = depth
                items[mod["id"]] = mod
                new += 1
                if depth < args.depth and candidate(mod, args.child_subs):
                    queue.append((mod["id"], depth + 1, origin))
            if verbose:
                print(
                    f"  total_count={total} new={new} queue={len(queue)} "
                    f"items={len(items)}",
                    flush=True,
                )
        if not verbose and expanded % 20 == 0:
            print(
                f"[{expanded}/{args.max_expand}] {len(items)} items, "
                f"{len(queue)} queued",
                flush=True,
            )
        if expanded % 25 == 0:
            write_out(expanded)

    write_out(expanded)
    mods = items.values()
    print(
        f"\nexpanded {expanded} nodes, {len(mods)} mods "
        f"({sum(1 for m in mods if m.get('direct'))} direct) -> {out}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
