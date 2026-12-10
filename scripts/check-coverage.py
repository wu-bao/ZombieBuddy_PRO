#!/usr/bin/env python3
"""Cross-check the dependency sweep against a keyword search.

The browse-to-dependency listing can only see items that declare ZombieBuddy in
their required items. Some authors mention it in the title or description
without declaring it, or declared it on an older revision. This walks a text
search and reports anything not already in mods.json so a human can decide.
"""

from __future__ import annotations

import json
import re
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

UA = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
    "(KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36"
)
BASE = "https://steamcommunity.com/workshop/browse/"
QUERIES = ["zombiebuddy", "zombie buddy"]


def unescape(text: str) -> str:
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


def main() -> int:
    import argparse

    ap = argparse.ArgumentParser()
    ap.add_argument("--mods", default="mods.json")
    ap.add_argument("--proxy", default="http://127.0.0.1:7890")
    ap.add_argument("--no-proxy", action="store_true")
    ap.add_argument("--delay", type=float, default=3.0)
    args = ap.parse_args()

    proxy = None if args.no_proxy else args.proxy
    op = urllib.request.build_opener(
        urllib.request.ProxyHandler({"http": proxy, "https": proxy})
    )
    mods = json.loads(Path(args.mods).read_text(encoding="utf-8"))["mods"]
    known = {m["id"]: m for m in mods}

    for query in QUERIES:
        print(f"\n=== {query}")
        page = 1
        total_pages = 1
        seen: dict[str, str] = {}
        while page <= total_pages:
            url = (
                f"{BASE}?appid=108600&searchtext={urllib.parse.quote(query)}"
                f"&browsesort=trend&section=readytouseitems&actualsort=trend&p={page}"
            )
            req = urllib.request.Request(url, headers={"User-Agent": UA})
            html = None
            for attempt in range(5):
                try:
                    html = op.open(req, timeout=45).read().decode("utf-8", "replace")
                    break
                except Exception as exc:  # noqa: BLE001 - network layer
                    print(f"  retry {attempt}: {exc}", file=sys.stderr, flush=True)
                    time.sleep(20 + attempt * 20)
            if html is None:
                print("  giving up on this page", file=sys.stderr)
                break
            text = unescape(html)
            for pid, title in re.findall(
                r'"publishedfileid":"(\d+)".{0,400}?"title":"((?:[^"\\]|\\.)*)"', text
            ):
                seen[pid] = title
            m = re.search(r'"total_pages":(\d+)', text)
            if m:
                total_pages = int(m.group(1))
            page += 1
            time.sleep(args.delay)

        missing = {k: v for k, v in seen.items() if k not in known}
        print(f"search hits {len(seen)} ({total_pages}p), not in dependency set {len(missing)}")
        for pid, title in list(missing.items())[:40]:
            print(f"  {pid}  {title[:70]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
