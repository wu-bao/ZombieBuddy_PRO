#!/usr/bin/env python3
"""Probe how fast the Steam workshop API answers from this host.

Fetches N pages of QueryFiles at a given concurrency and reports throughput,
latency percentiles and how many requests hit 429. Used to decide how many
parallel workers the crawl workflows can afford.
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import json
import os
import statistics
import time
import urllib.error
import urllib.parse
import urllib.request

API = "https://api.steampowered.com/IPublishedFileService/QueryFiles/v1/"


def one_page(key: str, page: int, per_page: int, proxy: str | None) -> tuple[int, float, str]:
    params = {
        "key": key,
        "appid": 108600,
        "creator_appid": 108600,
        "filetype": 0,
        "query_type": 1,
        "page": page,
        "numperpage": per_page,
        "return_tags": "true",
    }
    url = API + "?" + urllib.parse.urlencode(params)
    op = urllib.request.build_opener()
    if proxy:
        op = urllib.request.build_opener(
            urllib.request.ProxyHandler({"http": proxy, "https": proxy})
        )
    started = time.time()
    try:
        with op.open(url, timeout=45) as resp:
            body = resp.read()
            json.loads(body)
        return 200, time.time() - started, ""
    except urllib.error.HTTPError as err:
        return err.code, time.time() - started, str(err)
    except Exception as err:  # noqa: BLE001
        return 0, time.time() - started, str(err)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--key", default=os.environ.get("STEAM_API_KEY", ""))
    ap.add_argument("--concurrency", type=int, default=4)
    ap.add_argument("--pages", type=int, default=40)
    ap.add_argument("--per-page", type=int, default=100)
    ap.add_argument("--proxy", default="")
    ap.add_argument("--no-proxy", action="store_true")
    args = ap.parse_args()

    if not args.key:
        print("need STEAM_API_KEY", flush=True)
        return 2

    proxy = None if args.no_proxy else (args.proxy or None)
    started = time.time()
    codes: dict[int, int] = {}
    latencies: list[float] = []
    errors: list[str] = []

    with cf.ThreadPoolExecutor(max_workers=args.concurrency) as pool:
        futures = [
            pool.submit(one_page, args.key, p, args.per_page, proxy)
            for p in range(1, args.pages + 1)
        ]
        for fut in cf.as_completed(futures):
            code, elapsed, err = fut.result()
            codes[code] = codes.get(code, 0) + 1
            latencies.append(elapsed)
            if err:
                errors.append(err)

    total = time.time() - started
    latencies.sort()
    p50 = statistics.median(latencies)
    p95 = latencies[int(len(latencies) * 0.95) - 1]
    print(f"concurrency={args.concurrency} pages={args.pages} elapsed={total:.1f}s")
    print(f"requests/s={args.pages / total:.2f} pages/s={args.pages / total:.2f}")
    print(f"codes={codes} p50={p50:.2f}s p95={p95:.2f}s")
    if errors:
        print(f"first errors: {errors[:3]}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
