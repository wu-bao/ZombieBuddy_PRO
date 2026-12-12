# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 吴泽浩 (Shinato / wu-bao). Licensed under GNU GPL v3 with an additional
# term under section 7(b): preserve the author attributions.
# See LICENSE and LICENSE-ADDITIONAL-TERMS.md at the root of this repository.
"""Fluent 2 brand ramp (16 shades, key colour at 80).

The Theme Designer's source could not be located, so this reconstructs the ramp
from the geometry of the official ramp shipped in @fluentui/tokens (brandWeb):
lightness and chroma follow piecewise-linear curves measured on that ramp, hue is
held constant. --check prints the distance between this reconstruction and the
official ramp when both start from the same key colour.
"""
import math, sys

def lin(c): return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
def srgb(c): return 12.92 * c if c <= 0.0031308 else 1.055 * c ** (1 / 2.4) - 0.055
M = [[0.4124564, 0.3575761, 0.1804375], [0.2126729, 0.7151522, 0.0721750], [0.0193339, 0.1191920, 0.9503041]]
MI = [[3.2404542, -1.5371385, -0.4985314], [-0.9692660, 1.8760108, 0.0415560], [0.0556434, -0.2040259, 1.0572252]]
WP = (0.95047, 1.0, 1.08883)
def f(t): return t ** (1 / 3) if t > 216 / 24389 else (841 / 108) * t + 4 / 29
def finv(t): return t ** 3 if t > 6 / 29 else 3 * (108 / 841) * (t - 4 / 29)
def mul(mx, v): return [sum(mx[i][k] * v[k] for k in range(3)) for i in range(3)]
def to_lch(h):
    h = h.lstrip("#"); rgb = [lin(int(h[i:i + 2], 16) / 255) for i in (0, 2, 4)]
    x, y, z = [a / w for a, w in zip(mul(M, rgb), WP)]; fx, fy, fz = f(x), f(y), f(z)
    L, a, b = 116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz)
    return L, math.hypot(a, b), math.degrees(math.atan2(b, a))
def from_lch(L, c, hdeg):
    a, b = c * math.cos(math.radians(hdeg)), c * math.sin(math.radians(hdeg))
    fy = (L + 16) / 116; xyz = [finv(v) * w for v, w in zip((fy + a / 500, fy, fy - b / 200), WP)]
    return "#" + "".join(f"{round(max(0.0, min(1.0, srgb(v))) * 255):02x}" for v in mul(MI, xyz))
def pl(points, t):
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        if t <= x1: return y0 + (y1 - y0) * (t - x0) / (x1 - x0)
    return points[-1][1]
C_DARK = [(0, 1), (1 / 7, .877), (2 / 7, .738), (3 / 7, .629), (4 / 7, .506), (5 / 7, .421), (6 / 7, .333), (1, .225)]
L_LIGHT = [(0, 0), (.25, .3704), (.5, .5463), (.75, .779), (1, 1)]
C_LIGHT = [(0, 1), (.125, 1.056), (.25, 1.026), (.375, .879), (.5, .766), (.625, .617), (.75, .432), (.875, .266), (1, .107)]
L_END_DARK, L_END_LIGHT = 7.0, 95.5
def ramp(key):
    L0, c0, h0 = to_lch(key); out = {}
    for s in range(10, 161, 10):
        if s <= 80:
            t = (80 - s) / 70; L = L0 + (L_END_DARK - L0) * t; c = c0 * pl(C_DARK, t)
        else:
            t = (s - 80) / 80; L = L0 + (L_END_LIGHT - L0) * pl(L_LIGHT, t); c = c0 * pl(C_LIGHT, t)
        # gamut mapping: keep lightness and hue, pull chroma back until the colour fits sRGB
        def fits(cc):
            v = from_lch(L, cc, h0).lstrip("#"); rgb = [int(v[i:i + 2], 16) for i in (0, 2, 4)]
            return all(0 < x < 255 for x in rgb)
        if not fits(c):
            lo, hi = 0.0, c
            for _ in range(24):
                mid = (lo + hi) / 2
                lo, hi = (mid, hi) if fits(mid) else (lo, mid)
            c = lo
        out[s] = from_lch(L, c, h0)
    return out
OFFICIAL_WEB = {10: "#061724", 20: "#082338", 30: "#0a2e4a", 40: "#0c3b5e", 50: "#0e4775", 60: "#0f548c", 70: "#115ea3",
                80: "#0f6cbd", 90: "#2886de", 100: "#479ef5", 110: "#62abf5", 120: "#77b7f7", 130: "#96c6fa",
                140: "#b4d6fa", 150: "#cfe4fa", 160: "#ebf3fc"}
if "--check" in sys.argv:
    mine, worst = ramp("#0f6cbd"), 0
    for s, v in OFFICIAL_WEB.items():
        p, q = to_lch(mine[s]), to_lch(v)
        da, db = p[1] * math.cos(math.radians(p[2])) - q[1] * math.cos(math.radians(q[2])), p[1] * math.sin(math.radians(p[2])) - q[1] * math.sin(math.radians(q[2]))
        de = math.sqrt((p[0] - q[0]) ** 2 + da ** 2 + db ** 2); worst = max(worst, de)
        print(f"{s:>3}  official {v}  rebuilt {mine[s]}  dE76={de:5.2f}")
    print("worst dE76:", round(worst, 2))
else:
    print(" ".join(f"{k}={v}" for k, v in ramp(sys.argv[1]).items()))