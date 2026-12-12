#!/usr/bin/env python3
"""L2: final ZB/VP judgement for the ~2k rows the cheap funnel was unsure about.

Reads the review queue produced by zb-triage.py, asks DeepSeek (OpenAI-compatible)
in small batches, writes one verdict per row. Resumable: ids already in --out
are skipped, so a 429 or a crash costs nothing.

  python -I scripts/zb-review.py --queue .cache/allmeta/zb-review-queue.jsonl \
      --out .cache/allmeta/zb-review.jsonl --concurrency 12
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import threading
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path

SYSTEM = """你在给《僵尸毁灭工程》(Project Zomboid) 创意工坊模组做 ZB 依赖判定。

背景：
- ZombieBuddy (ZB) 是 Java agent 加载器，靠 -agentlib 注入 JVM、对字节码打补丁。
  它本身不加玩法，只打开 Java 层的能力缺口（渲染管线、3D 相机、自定义着色器、
  访问未暴露的 Java 类、改核心循环）。
- Project Viewpoint (VP) 是建立在 ZB 之上的 3D 渲染框架。依赖 VP 必然依赖 ZB，
  哪怕描述一个字没提 ZB。
- Lua 能做到且不需要 ZB：增删物品/配方/车辆/地图、玩法逻辑、事件钩子、
  ISUI 界面、音效、动画、替换原生贴图和模型。

判定规则：
- "yes"：明确需要 ZB/VP。涉及渲染管线、自定义 shader、3D 相机/自由视角/
  第一人称、在等距场景里渲染真实 3D 物体、修改引擎核心循环、访问未暴露的
  Java 类；或描述/标题/兼容性里出现 ZombieBuddy、ZB、Viewpoint、VP，
  或明确是该生态的补丁/修复/扩展。
- "no"：只换皮/加物品/加车辆/加地图/写 Lua 玩法；画面好看不等于需要 ZB；
  明确写了"不需要 ZombieBuddy""原版可用""vanilla 兼容"。
- "unsure"：只暗示渲染或 3D，无法确定。

两个易错例外，必须遵守：
1. ReShade / GShade 预设（.ini、preset）是外部 D3D/OpenGL 后处理，不注入 JVM，
   不需要 ZB → "no"。但 ZB 生态里的 shader pack（shaderpack）→ "yes"。
2. 纯模型/贴图资源包：内容只是静态 .obj/.glb/贴图，供别的框架使用。
   如果它是"给 Viewpoint 用的 3D 模型包" → 依赖 VP → "yes"；
   如果只是替换 2D 贴图或 UI 图标 → "no"。

只输出 JSON：{"results":[{"id":"<id>","needs_zb":"yes|unsure|no","reason":"<不超过15字>"}]}"""


def load_jsonl(p: Path) -> list[dict]:
    rows = []
    if not p.exists():
        return rows
    with open(p, encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if line:
                rows.append(json.loads(line))
    return rows


def call(url: str, key: str, model: str, batch: list[dict], max_tokens: int, retries: int = 5):
    payload = {"model": model, "temperature": 0, "max_tokens": max_tokens,
               "messages": [
                   {"role": "system", "content": SYSTEM},
                   {"role": "user", "content": json.dumps(
                       [{"id": r["id"], "title": r["title"],
                         "description": (r.get("text") or "")[:1800]} for r in batch],
                       ensure_ascii=False)},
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
                wait = min(30 * (attempt + 1), 120)
                time.sleep(wait)
                continue
            raise
        except Exception:
            time.sleep(5 * (attempt + 1))
    return None, {}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--queue", default=".cache/allmeta/zb-review-queue.jsonl")
    ap.add_argument("--out", default=".cache/allmeta/zb-review.jsonl")
    ap.add_argument("--batch", type=int, default=12)
    ap.add_argument("--max-tokens", type=int, default=0,
                    help="output budget per request; 0 = auto from batch size")
    ap.add_argument("--concurrency", type=int, default=10)
    ap.add_argument("--key", default=os.environ.get("DEEPSEEK_API_KEY", ""))
    ap.add_argument("--base-url", default=os.environ.get("DEEPSEEK_BASE_URL",
                                                         "https://api.deepseek.com/v1"))
    ap.add_argument("--model", default=os.environ.get("DEEPSEEK_MODEL", "deepseek-chat"))
    args = ap.parse_args()

    if not args.key:
        print("Need DEEPSEEK_API_KEY", file=sys.stderr)
        return 2

    queue = load_jsonl(Path(args.queue))
    done = {r["id"] for r in load_jsonl(Path(args.out))}
    todo = [r for r in queue if r["id"] not in done]
    print(f"queue={len(queue)} done={len(done)} todo={len(todo)}", flush=True)

    max_tokens = args.max_tokens or max(1024, args.batch * 80)
    batches = [todo[i:i + args.batch] for i in range(0, len(todo), args.batch)]
    url = args.base_url.rstrip("/") + "/chat/completions"
    lock = threading.Lock()
    out = open(args.out, "a", encoding="utf-8")
    stats = {"prompt": 0, "completion": 0, "ok": 0, "fail": 0, "missing": 0}

    def work(b):
        return b, call(url, args.key, args.model, b, max_tokens)

    with ThreadPoolExecutor(max_workers=args.concurrency) as ex:
        futs = [ex.submit(work, b) for b in batches]
        for n, fut in enumerate(as_completed(futs), 1):
            b, (results, usage) = fut.result()
            with lock:
                if results is None:
                    stats["fail"] += 1
                else:
                    by_id = {r["id"]: r for r in results
                             if isinstance(r, dict) and isinstance(r.get("id"), str)}
                    for row in b:
                        r = by_id.get(row["id"])
                        if not r:
                            # model output was truncated / dropped this id:
                            # leave it unwritten so the next run retries it.
                            stats["missing"] += 1
                            continue
                        rec = {"id": row["id"], "title": row["title"],
                               "needs_zb": r.get("needs_zb", "unsure"),
                               "reason": r.get("reason", "")}
                        out.write(json.dumps(rec, ensure_ascii=False) + "\n")
                    out.flush()
                    stats["ok"] += 1
                    stats["prompt"] += usage.get("prompt_tokens", 0)
                    stats["completion"] += usage.get("completion_tokens", 0)
                if n % 10 == 0 or n == len(futs):
                    print(f"batch {n}/{len(futs)} ok={stats['ok']} fail={stats['fail']} "
                          f"missing={stats['missing']} tok_in={stats['prompt']} "
                          f"tok_out={stats['completion']}", flush=True)
    out.close()
    # deepseek-chat: ~¥2/M miss, ¥3/M out. Rough upper bound.
    cost = stats["prompt"] / 1e6 * 2 + stats["completion"] / 1e6 * 3
    print(f"done. approx cost {cost:.2f} CNY")
    return 0


if __name__ == "__main__":
    sys.exit(main())
