#!/usr/bin/env python3
"""Cheap first-pass triage: which workshop mods need ZombieBuddy (ZB) / Viewpoint (VP)?

Funnel (cost in credits, not money):

  L0 rules      explicit "needs ZB/VP/shader/3D camera"  -> yes
                explicit "no ZombieBuddy / vanilla compatible" -> no
  L1 model      TF-IDF char n-gram + logistic regression trained on the
                existing DeepSeek labels (ai-review.json). Scores all 77k rows
                in seconds on CPU.
  L2 queue      rows the model is not sure about (or that mention rendering
                terms but score low) go to a small LLM for final judgement.

Only ~2k rows reach L2, instead of 77k.

Usage:
  python -I scripts/zb-triage.py \
      --desc .cache/allmeta/full-desc.jsonl.gz \
      --meta .cache/allmeta/all-mods.json \
      --labels ai-review.json \
      --out .cache/allmeta/zb-triage.jsonl \
      --queue .cache/allmeta/zb-review-queue.jsonl
"""

from __future__ import annotations

import argparse
import gzip
import json
import random
import re
import sys
from pathlib import Path

import numpy as np
from sklearn.feature_extraction.text import TfidfVectorizer
from sklearn.linear_model import LogisticRegression

# --- L0 rule vocabulary (title + description) -------------------------------
# Strong "needs ZB/VP" signals. Kept narrow: 3D-looking art does NOT count.
YES_RE = re.compile(
    r"zombie\s*buddy|zombiebuddy|\bzb\b(?!\s*(?:card|id|code))|"
    r"view\s*point|\bviewpoint\b|\bvp\b|"
    r"shader\s*pack|shaderpack|\bshader\b|着色器|"
    r"first[\s_-]*person|第一人称|一人称|"
    r"(?:render|rendering)\s*pipeline|渲染管线|render\s*hook|"
    r"post[\s-]*process|后期处理|"
    r"free\s*(?:cam|camera|look)|自由视角|自由镜头|3d\s*camera|"
    r"agentlib|java\s*agent|-agentlib",
    re.I,
)
# Explicit "does not need ZB" / vanilla-friendly.
NO_RE = re.compile(
    r"(?:no|without|does\s*n[o']?t\s*need|do(?:es)?\s*not\s*require|not\s*require|"
    r"independent\s*of)[^\n\r]{0,30}"
    r"(?:zombie\s*buddy|zombiebuddy|\bzb\b|view\s*point|viewpoint)",
    re.I,
)
NO_RE2 = re.compile(
    r"vanilla[\s-]*compatible|兼容原版|原版兼容|无需[^\n\r]{0,8}"
    r"(?:zombie\s*buddy|zb|viewpoint)|不需要[^\n\r]{0,8}"
    r"(?:zombie\s*buddy|zb|viewpoint)",
    re.I,
)
# External post-processors: injected into the D3D/OpenGL layer, not the JVM.
# "ReShade preset" needs no ZB even though it says shader/post-process.
RESHADE_RE = re.compile(r"\breshade\b|reshade\s*preset|gshade", re.I)
# Render-ish words used only to decide whether a low-scoring row is suspicious.
SUSPECT_RE = re.compile(
    r"\b3d\b|3d\s*model|camera|shader|render|视角|镜头|光影|第一人称|"
    r"photo\s*mode|screenshot|cinematic|visual\s*effect|\bpbr\b|voxel|"
    r"\bdlss\b|ray\s*trac|光线追踪|透视",
    re.I,
)

MAX_CHARS = 3000  # descriptions go to 8000; the tail is boilerplate/links


def text_of(rec: dict, meta: dict) -> str:
    title = rec.get("title") or (meta or {}).get("title") or ""
    desc = rec.get("description") or (meta or {}).get("description") or ""
    tags = " ".join((meta or {}).get("tags") or [])
    return (title + " . " + tags + " . " + desc)[:MAX_CHARS]


def load_desc(path: Path) -> dict[str, dict]:
    out = {}
    with gzip.open(path, "rt", encoding="utf-8", errors="replace") as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            o = json.loads(line)
            out[o["id"]] = o
    return out


def load_labels(path: Path) -> dict[str, dict]:
    out = {}
    if not path.exists():
        return out
    with open(path, encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            try:
                o = json.loads(line)
            except json.JSONDecodeError:
                continue
            out.setdefault(o["id"], o)
    return out


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--desc", default=".cache/allmeta/full-desc.jsonl.gz")
    ap.add_argument("--meta", default=".cache/allmeta/all-mods.json")
    ap.add_argument("--labels", default="ai-review.json")
    ap.add_argument("--out", default=".cache/allmeta/zb-triage.jsonl")
    ap.add_argument("--queue", default=".cache/allmeta/zb-review-queue.jsonl")
    ap.add_argument("--neg-sample", type=int, default=30000)
    ap.add_argument("--seed", type=int, default=42)
    args = ap.parse_args()

    random.seed(args.seed)
    np.random.seed(args.seed)

    descs = load_desc(Path(args.desc))
    meta = {m["id"]: m for m in json.load(open(args.meta, encoding="utf-8"))["mods"]}
    labels = load_labels(Path(args.labels))
    print(f"rows={len(descs)} meta={len(meta)} labels={len(labels)}")

    texts = {i: text_of(r, meta.get(i)) for i, r in descs.items()}

    pos = [i for i, v in labels.items() if v.get("needs_zb") == "yes" and i in texts]
    neg_lbl = [i for i, v in labels.items() if v.get("needs_zb") == "no" and i in texts]
    rest = [i for i in texts if i not in labels]

    # --- L0 -----------------------------------------------------------------
    l0 = {}
    for i, t in texts.items():
        if RESHADE_RE.search(t) and not re.search(r"zombie\s*buddy|viewpoint", t, re.I):
            l0[i] = "no"
        elif NO_RE.search(t) or NO_RE2.search(t):
            l0[i] = "no"
        elif YES_RE.search(t):
            l0[i] = "yes"
    print(f"L0: yes={sum(v=='yes' for v in l0.values())} no={sum(v=='no' for v in l0.values())}")

    # --- L1 training set ----------------------------------------------------
    # Negatives = random unlabeled rows, but drop any that look render-related
    # so the model does not learn "shader/3D == no".
    neg_pool = [i for i in random.sample(rest, min(args.neg_sample, len(rest)))
                if not SUSPECT_RE.search(texts[i])]
    # Strong rule-positive rows are clean extra positives.
    rule_pos = [i for i, v in l0.items() if v == "yes" and i not in labels]
    train_pos = list(dict.fromkeys(pos + rule_pos))
    train_neg = list(dict.fromkeys(neg_lbl + neg_pool))
    print(f"train: pos={len(train_pos)} neg={len(train_neg)}")

    vec = TfidfVectorizer(
        analyzer="char_wb", ngram_range=(2, 4), min_df=2,
        max_features=400_000, sublinear_tf=True,
    )
    Xtr = vec.fit_transform([texts[i] for i in train_pos + train_neg])
    ytr = np.array([1] * len(train_pos) + [0] * len(train_neg))
    clf = LogisticRegression(max_iter=1000, C=2.0, class_weight="balanced")
    clf.fit(Xtr, ytr)

    ids = list(texts)
    scores = clf.predict_proba(vec.transform([texts[i] for i in ids]))[:, 1]
    score = dict(zip(ids, scores))

    # --- combine ------------------------------------------------------------
    out_rows = []
    queue = []
    for i in ids:
        s = float(score[i])
        r0 = l0.get(i)
        if r0 == "yes":
            verdict, src = "yes", "rule"
        elif r0 == "no":
            verdict, src = "no", "rule"
        elif s >= 0.7:
            verdict, src = "yes", "model"
        elif s <= 0.05 and not SUSPECT_RE.search(texts[i]):
            verdict, src = "no", "model"
        else:
            verdict, src = "unsure", "queue"
        out_rows.append({"id": i, "title": descs[i].get("title", ""),
                         "score": round(s, 4), "verdict": verdict, "source": src})
        if verdict == "unsure":
            queue.append({"id": i, "title": descs[i].get("title", ""),
                          "score": round(s, 4), "text": texts[i]})

    with open(args.out, "w", encoding="utf-8") as f:
        for r in out_rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    with open(args.queue, "w", encoding="utf-8") as f:
        for r in queue:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")

    from collections import Counter
    print("final:", Counter((r["verdict"], r["source"]) for r in out_rows))
    print(f"queue -> {args.queue} ({len(queue)} rows)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
