# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 吴泽浩 (Shinato / wu-bao). Licensed under GNU GPL v3 with an additional
# term under section 7(b): preserve the author attributions.
# See LICENSE and LICENSE-ADDITIONAL-TERMS.md at the root of this repository.
"""Conformance check for src/styles.css.

Outside the :root token block, a colour, font size, line height, font weight,
radius, duration, easing or spacing may only come from a Fluent token. Whatever
still is written as a literal is listed so each one can be justified against the
official source (or fixed).

    python scripts/check-fluent-tokens.py            # report
    python scripts/check-fluent-tokens.py --strict   # non-zero exit on literals
"""
import pathlib, re, sys

css_path = pathlib.Path(__file__).resolve().parent.parent / "src" / "styles.css"
text = css_path.read_text(encoding="utf-8")
root_end = text.index("}\n", text.index(":root {"))
tokens_block, body = text[:root_end], text[root_end:]
body = re.sub(r"/\*.*?\*/", "", body, flags=re.S)

TOKEN = re.compile(r"^(?:var\(--[\w-]+\)|(?:transparent|inherit|currentColor|none|auto|0))$")
SPACING_PROPS = re.compile(r"^(?:margin|padding|gap|row-gap|column-gap|top|right|bottom|left|inset|height|width|min-width|max-width|min-height|max-height|outline-offset|border-width|border-bottom-width|border-top-width|letter-spacing|text-underline-offset|transform|translate)(?:-[\w-]+)?$")
literal_colors = re.findall(r"#[0-9a-fA-F]{3,8}\b|rgba?\(", body)
findings = {"colour": [c for c in literal_colors]}
for prop, value in re.findall(r"([-\w]+)\s*:\s*([^;{}]+);", body):
    prop, value = prop.lower(), value.strip()
    def literal(v):
        v = v.strip()
        if TOKEN.match(v) or v == "":
            return None
        if re.fullmatch(r"(?:calc\(.*\)|min\(.*\)|max\(.*\)|clamp\(.*\)|var\(--[\w-]+\)\s*[-+*/]\s*[\d.]+[%\w]*)", v):
            inner = re.sub(r"var\(--[\w-]+\)", "", v)
            return None if not re.search(r"\d(px|em|rem|%)", inner) else v
        return v
    hits = []
    for part in re.split(r"\s+(?![^()]*\))|,\s*(?![^(]*\))", value) if "(" not in value.replace("var(", "") else [value]:
        hit = literal(part)
        if hit:
            hits.append(hit)
    if not hits:
        continue
    if prop in ("font-size", "line-height", "font-weight", "border-radius", "border-top-left-radius", "border-bottom-left-radius", "border-top-right-radius", "border-bottom-right-radius"):
        findings.setdefault("type/shape", []).append(f"{prop}: {value}")
    elif prop in ("transition-duration", "transition", "animation", "transition-timing-function", "transition-property"):
        findings.setdefault("motion", []).append(f"{prop}: {value}")
    elif prop in ("outline", "border", "border-bottom", "border-top", "box-shadow", "background", "background-image", "background-size", "background-position"):
        if re.search(r"#[0-9a-fA-F]{3,8}|rgba?\(|(?<![\w-])\d+px", value) and "var(--" not in value:
            findings.setdefault("paint/geometry", []).append(f"{prop}: {value}")
    elif SPACING_PROPS.match(prop):
        findings.setdefault("spacing/size", []).append(f"{prop}: {value}")

for title, rows in findings.items():
    print(f"== {title}: {len(rows)} literal value(s)")
    for row in sorted(set(rows)):
        print(f"   {rows.count(row)}x  {row}")
if "--strict" in sys.argv and findings:
    sys.exit(1)
