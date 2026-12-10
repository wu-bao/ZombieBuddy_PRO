#!/usr/bin/env python3
"""Ask an LLM which workshop items really need ZombieBuddy.

The dependency graph is handled by fetch-ecosystem.py; this script covers the
items that never declared it. Candidates are picked by a cheap regex over
title/description/tags, then batched into a chat completion so the model can
judge "does this feature require ZB or Viewpoint?" with the ecosystem described
in the system prompt.

Any OpenAI-compatible endpoint works:

  OPENAI_API_KEY=... OPENAI_BASE_URL=https://... MODEL=... \
    python -I scripts/ai-review.py --input mods.json --out ai-review.json

Resumable: every finished batch appends to the output, and ids already judged
are skipped on the next run.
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
from pathlib import Path

# Cheap pre-filter: only these items are worth an LLM call.
CANDIDATE = re.compile(
    r"zombie\s*buddy|\bzb\b|viewpoint|\bvp\b|first[\s-]*person|3d\b|"
    r"render|shader|光影|渲染|第一人称|镜头|camera",
    re.I,
)

SYSTEM = """You classify Project Zomboid workshop mods.

Background you must use:
- ZombieBuddy (ZB) is a Java agent loader for Project Zomboid. It does not add
  gameplay by itself; it is what makes Java-side mods like rendering hooks,
  3D cameras and custom shaders possible.
- Project Viewpoint (VP) is a 3D rendering framework built on top of ZB.
  Anything that requires VP also requires ZB, even if it never mentions ZB.
- A mod that only retextures, adds items, vehicles, map cells or Lua gameplay
  does NOT need ZB, even if its description mentions 3D-looking art.
- Descriptions saying "No ZombieBuddy", "works without ZombieBuddy" or
  "vanilla compatible" mean it does NOT need ZB.

For each mod decide whether it requires ZombieBuddy (directly or through VP):
  "yes"    - clearly needs ZB/VP (rendering, camera, 3D world objects, shaders,
             first-person view, or it explicitly lists ZB/VP as required)
  "unsure" - the text hints at rendering/3D but does not make it certain
  "no"     - unrelated, or explicitly says it does not need ZB

Reply with JSON only: {"results":[{"id":"<id>","needs_zb":"yes|unsure|no",
"reason":"<max 20 words>"}]}"""


def opener(proxy: str | None) -> urllib.request.OpenerDirector:
    handlers: list[urllib.request.BaseHandler] = []
    if proxy:
        handlers.append(urllib.request.ProxyHandler({"http": proxy, "https": proxy}))
    return urllib.request.build_opener(*handlers)


_WRITE_LOCK = threading.Lock()


def write_batch(out: Path, batch: list[dict], results: list[dict]) -> int:
    by_id = {r.get("id"): r for r in results if isinstance(r, dict)}
    written = 0
    with _WRITE_LOCK, out.open("a", encoding="utf-8") as fh:
        for mod in batch:
            row = by_id.get(mod["id"])
            if not row:
                continue
            row["title"] = mod["title"]
            fh.write(json.dumps(row, ensure_ascii=False) + "\n")
            written += 1
    return written


def call_model(
    proxy: str | None,
    base: str,
    key: str,
    model: str,
    batch: list[dict],
    retries: int = 5,
) -> list[dict]:
    user = json.dumps(
        [
            {
                "id": m["id"],
                "title": m["title"],
                "description": (m.get("description") or "")[:4000],
                "tags": m.get("tags") or [],
                "known_required": m.get("required") or [],
            }
            for m in batch
        ],
        ensure_ascii=False,
    )
    body = json.dumps(
        {
            "model": model,
            "temperature": 0,
            "response_format": {"type": "json_object"},
            "messages": [
                {"role": "system", "content": SYSTEM},
                {"role": "user", "content": user},
            ],
        }
    ).encode("utf-8")
    url = base.rstrip("/") + "/chat/completions"
    op = opener(proxy)
    last: Exception | None = None
    for attempt in range(retries):
        try:
            req = urllib.request.Request(
                url,
                data=body,
                headers={
                    "Content-Type": "application/json",
                    "Authorization": f"Bearer {key}",
                    "User-Agent": "zombiebuddy-pro/0.1",
                },
            )
            with op.open(req, timeout=120) as resp:
                raw = resp.read()
                if resp.headers.get("Content-Encoding", "").lower() == "gzip":
                    raw = gzip.decompress(raw)
                data = json.loads(raw.decode("utf-8", "replace"))
            text = data["choices"][0]["message"]["content"]
            parsed = json.loads(text)
            return parsed.get("results") or []
        except urllib.error.HTTPError as err:
            last = err
            wait = 30 + attempt * 30 if err.code == 429 else 5 + attempt * 10
            print(f"  model retry {attempt} ({err.code}) in {wait}s",
                  file=sys.stderr, flush=True)
            time.sleep(wait)
        except Exception as err:  # noqa: BLE001 - network + parse
            last = err
            time.sleep(5 + attempt * 10)
    print(f"  batch failed: {last}", file=sys.stderr, flush=True)
    return []


def main() -> int:
    try:
        sys.stdout.reconfigure(line_buffering=True)
    except AttributeError:
        pass
    ap = argparse.ArgumentParser()
    ap.add_argument("--input", default="mods.json")
    ap.add_argument("--out", default="ai-review.json")
    ap.add_argument("--key", default=os.environ.get("OPENAI_API_KEY", ""))
    ap.add_argument("--base-url", default=os.environ.get("OPENAI_BASE_URL", "https://api.openai.com/v1"))
    ap.add_argument("--model", default=os.environ.get("MODEL", "gpt-4o-mini"))
    ap.add_argument("--batch", type=int, default=12)
    ap.add_argument("--sleep", type=float, default=1.0)
    ap.add_argument("--concurrency", type=int, default=1)
    ap.add_argument("--filter", default="")
    ap.add_argument("--proxy", default="")
    ap.add_argument("--no-proxy", action="store_true")
    ap.add_argument("--dry-run", action="store_true")
    args = ap.parse_args()

    data = json.loads(Path(args.input).read_text(encoding="utf-8"))
    rows = data["mods"]
    pattern = re.compile(args.filter, re.I) if args.filter else CANDIDATE
    candidates = [
        m for m in rows if pattern.search(m.get("title", "") + " " + (m.get("description") or ""))
    ]
    print(f"{len(rows)} items, {len(candidates)} candidates", flush=True)

    done: dict[str, dict] = {}
    out = Path(args.out)
    if out.is_file():
        for line in out.read_text(encoding="utf-8").splitlines():
            if line.strip():
                try:
                    row = json.loads(line)
                    done[row["id"]] = row
                except json.JSONDecodeError:
                    pass
        print(f"resuming with {len(done)} judged", flush=True)

    todo = [m for m in candidates if m["id"] not in done]
    if args.dry_run:
        print(f"would judge {len(todo)} items in {-(-len(todo)//args.batch)} batches")
        return 0
    if not args.key:
        print("Need OPENAI_API_KEY (or --key)", file=sys.stderr)
        return 2

    proxy = None if args.no_proxy else (args.proxy or None)
    batches = [todo[i : i + args.batch] for i in range(0, len(todo), args.batch)]
    written = 0
    done_batches = 0

    def run(batch: list[dict]) -> tuple[list[dict], list[dict]]:
        results = call_model(proxy, args.base_url, args.key, args.model, batch)
        return batch, results

    if args.concurrency > 1:
        from concurrent.futures import ThreadPoolExecutor, as_completed

        with ThreadPoolExecutor(max_workers=args.concurrency) as pool:
            futures = [pool.submit(run, b) for b in batches]
            for fut in as_completed(futures):
                batch, results = fut.result()
                written += write_batch(out, batch, results)
                done_batches += 1
                print(
                    f"batch {done_batches}/{len(batches)}: "
                    f"judged {len(results)}/{len(batch)}",
                    flush=True,
                )
    else:
        for i, batch in enumerate(batches):
            results = call_model(proxy, args.base_url, args.key, args.model, batch)
            written += write_batch(out, batch, results)
            print(f"batch {i+1}/{len(batches)}: judged {len(results)}/{len(batch)}", flush=True)
            time.sleep(args.sleep)

    print(f"wrote {written} judgements to {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
