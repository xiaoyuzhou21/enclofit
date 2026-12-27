#!/usr/bin/env python3
"""Enclofit 参数空间扫测：合法参数批量生成 + 独立网格校验 + 非法参数拦截。

判定口径（严格单流形壳）：

  合法参数（>=200 组，覆盖圆角 0/小/大、壁厚边界、线缆开/关与位置边界、
  散热开/关与槽数边界、内腔小/大、螺丝孔径边界、柱内缩边界等）：
    - CLI exit 0，产出 base/lid STL + report json/txt 四文件；
    - 报告 pass=true、checks 全过、params 回显与输入一致；
    - 每件 STL 独立边配对（本脚本自带解析/焊接，不复用 validate_stl /
      其他校验器，避免同源 bug 互相掩盖）：边界边=0、非流形边=0、
      方向失衡边=0、bowtie 顶点=0、退化面=0、存储法向非零/单位化/
      与绕序 cos>0.999、有向体积>0；
    - 网格体积/包围盒/面数与报告 JSON 一致（体积容差 max(0.05mm3, 1e-5 相对)，
      包围盒容差 0.001mm——ASCII STL 6 位小数坐标的舍入量级）；
    - 包围盒与派生期望一致（0.05mm）；欧拉示性数 chi=2-2g
      （base g=线缆?1:0，lid g=4+散热槽数），边连通分量=1。
  非法参数（每条只违反一条规则）：CLI exit 2 且零文件产出。

合法集取 CLI 判定域内的保守子集（如 inner_width>=20、
inner_height<=150、vent_slot_count<=24），保证"合法"样本确实合法。

用法:
    python3 tools/sweep_check.py [--bin PATH] [--seed N] [--legal N]
        [--limit-legal N] [--examples N] [--json-out PATH] [--keep-temp]

Exit code: 0 全部通过；1 存在失败；
2 用法错误 / 二进制缺失 / 定向边界用例与合法性谓词不一致（脚本需更新）。
仅用标准库。单位 mm。
"""

from __future__ import annotations

import argparse
import json
import math
import random
import struct
import subprocess
import sys
import tempfile
from collections import Counter, defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
DEFAULT_BIN = REPO / "target" / "release" / "enclofit"

# ---------------------------------------------------------------------------
# 合法性谓词（CLI validate() 判定域的保守子集）
# ---------------------------------------------------------------------------

def _sdf(px, py, cx, cy, hx, hy, r):
    qx = abs(px - cx) - (hx - r)
    qy = abs(py - cy) - (hy - r)
    ax, ay = max(qx, 0.0), max(qy, 0.0)
    return math.hypot(ax, ay) + min(max(qx, qy), 0.0) - r


def _seg_dist(px, py, ax, ay, bx, by):
    dx, dy = bx - ax, by - ay
    t = 0.0 if dx == dy == 0 else max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)))
    return math.hypot(px - (ax + t * dx), py - (ay + t * dy))


def legal(p: dict) -> tuple[bool, str]:
    """返回 (是否合法, 首个违反原因)。p 须为全量 13 键。"""
    L, W, H, t = p["inner_length"], p["inner_width"], p["inner_height"], p["wall_thickness"]
    R, d, inset = p["corner_radius"], p["screw_hole_diameter"], p["screw_post_inset"]
    r_hole, r_post = d / 2, d / 2 + 1.2
    r_in = max(R - t, 0.0)
    eps = 1e-9
    checks = [
        (20 <= L <= 300, "L域"), (20 <= W <= 300, "W域(CLI>=20)"),
        (8 <= H <= 150, "H域(check<=150)"), (1.2 <= t <= 6.0, "壁厚域"),
        (R == 0 or t <= R <= min(L, W) / 2, "圆角域(CLI<=min(L,W)/2)"),
        (1.5 <= d <= 6.0, "孔径域"),
        (2.0 <= inset <= min(L, W) / 2 - 1.0, "inset域"),
        (t <= min(L, W) / 4 and t < H, "G-03壁厚比例"),
        (L + 2 * t <= 320 and W + 2 * t <= 320 and H + 2 * t <= 320, "G-01外包围盒"),
        (L * W - (4 - math.pi) * r_in ** 2 >= 0.5 * L * W, "G-02内腔可用"),
        (H - 2.5 >= 3.0, "G-06盲孔深"),
        (L - 2 * inset >= 2 * r_post + 2.0 and W - 2 * inset >= 2 * r_post + 2.0, "G-05柱柱距"),
    ]
    for ok, why in checks:
        if not ok:
            return False, why
    # 柱-内壁间隙：圆角弧处须用 SDF（inset-r_post 只在直壁段成立）
    posts = [(t + inset, t + inset), (t + L - inset, t + inset),
             (t + L - inset, t + W - inset), (t + inset, t + W - inset)]
    for px, py in posts:
        if -_sdf(px, py, t + L / 2, t + W / 2, L / 2, W / 2, r_in) - r_post < 0.3 - eps:
            return False, "G-04柱壁间隙(SDF)"
        if -_sdf(px, py, (L + 2 * t) / 2, (W + 2 * t) / 2, (L + 2 * t) / 2, (W + 2 * t) / 2, R) - r_hole < 0.8 - eps:
            return False, "盖孔边距>=0.8"
    # 定位唇四边不消失（保守近似：避让圆裁切后剩余长度 > 2）
    rn = r_post + 0.4
    if L - 0.6 - 2 * max(0.0, inset + rn - 0.3) <= 2.0 or \
       W - 0.6 - 2 * max(0.0, inset + rn - 0.3) <= 2.0:
        return False, "定位唇边消失风险"
    n = p["vent_slot_count"]
    if p["vent_enabled"] and not (0 <= n <= 24):
        return False, "槽数域(CLI启用时<=24；关闭时忽略并警告)"
    if p["vent_enabled"]:
        if n < 1:
            return False, "P-07启用须>=1"
        slot_len = 0.55 * L
        span = (n - 1) * 5.0 + 3.0
        a_slot = (slot_len - 3.0) * 3.0 + math.pi * 1.5 ** 2
        a_in = L * W - (4 - math.pi) * r_in ** 2
        if span > W - 8.0 + eps:
            return False, "散热跨度<=W-8(CLI)"
        if slot_len > L - 6.0 + eps or n * a_slot / a_in > 0.25 + eps:
            return False, "G-07槽长/开孔率"
        hs = max(0.0, slot_len / 2 - 1.5)
        cx = t + L / 2
        for i in range(n):
            cy = t + W / 2 + (i - (n - 1) / 2) * 5.0
            for px, py in posts:
                if _seg_dist(px, py, cx - hs, cy, cx + hs, cy) - 1.5 - r_hole < 1.0 - eps:
                    return False, "散热槽-螺丝孔韧带>=1"
    if p["cable_enabled"]:
        cw, ch, pos = p["cable_width"], p["cable_height"], p["cable_position"]
        if cw < 3 or ch < 3 or not (0 <= pos <= L):
            return False, "P-08线缆域"
        lo, hi = pos - cw / 2, pos + cw / 2
        if lo < 3.0 - eps or hi > L - 3.0 + eps:
            return False, "G-08线缆边距"
        if ch > H - 2.0 + eps:
            return False, "G-09线缆高度"
        margin = max(R + 0.5, t + 1.0)
        if t + lo < margin - eps or t + hi > L + 2 * t - margin + eps:
            return False, "线缆口直壁段(CLI)"
        for cy in (inset, L - inset):
            if max(lo - (cy + r_post), (cy - r_post) - hi) < 1.0 - eps:
                return False, "G-10线缆-柱间隙"
    return True, ""


def tags(p: dict) -> set[str]:
    L, W, H, t, R, d = (p["inner_length"], p["inner_width"], p["inner_height"],
                        p["wall_thickness"], p["corner_radius"], p["screw_hole_diameter"])
    out = set()
    if R == 0: out.add("圆角0")
    if R == t: out.add("圆角=壁厚(小)")
    if R >= 8: out.add("圆角大>=8")
    if t == 1.2: out.add("壁厚下限1.2")
    if t == 6.0: out.add("壁厚上限6.0")
    if d == 1.5: out.add("孔径下限1.5")
    if d == 6.0: out.add("孔径上限6.0")
    if H == 8: out.add("内高下限8")
    if L <= 30 and W <= 24: out.add("内腔小")
    if L >= 180 or W >= 140: out.add("内腔大")
    out.add("散热开" if p["vent_enabled"] else "散热关")
    if p["vent_enabled"] and p["vent_slot_count"] == 1: out.add("槽数=1")
    if p["vent_enabled"] and p["vent_slot_count"] >= 12: out.add("槽数多>=12")
    out.add("线缆开" if p["cable_enabled"] else "线缆关")
    if p["cable_enabled"]:
        lo = p["cable_position"] - p["cable_width"] / 2
        hi = p["cable_position"] + p["cable_width"] / 2
        # 注：G-08 韧带=3 的位置必然违反 G-10（口投影压柱），交集内
        # 可达的左右边界是 G-10 间隙=1 处。
        r_post = d / 2 + 1.2
        if abs(lo - (p["screw_post_inset"] + r_post + 1.0)) < 1e-9:
            out.add("线缆左边界(G-10间隙=1)")
        if abs(hi - (L - p["screw_post_inset"] - r_post - 1.0)) < 1e-9:
            out.add("线缆右边界(G-10间隙=1)")
        if abs(p["cable_height"] - (H - 2.0)) < 1e-9: out.add("线缆高边界(H-2)")
    if abs(p["screw_post_inset"] - (d / 2 + 1.2 + 0.3)) < 1e-9:
        out.add("柱间隙边界0.3")
    return out


def full(**kw) -> dict:
    p = dict(inner_length=90.0, inner_width=62.0, inner_height=28.0,
             wall_thickness=2.0, corner_radius=4.0, screw_hole_diameter=3.0,
             screw_post_inset=6.0, vent_enabled=True, vent_slot_count=8,
             cable_enabled=True, cable_width=12.0, cable_height=8.0,
             cable_position=45.0)
    p.update(kw)
    return p


def directed_cases() -> list[dict]:
    """定向边界用例：每组钉住一个边界，其余参数取安全值。"""
    cases = [
        full(),  # 树莓派级基准
        full(inner_length=58, inner_width=38, inner_height=20, wall_thickness=1.6,
             corner_radius=3, screw_hole_diameter=2.5, screw_post_inset=5,
             vent_enabled=False, vent_slot_count=0, cable_width=10,
             cable_height=6, cable_position=29),
        full(inner_length=160, inner_width=110, inner_height=55, wall_thickness=3,
             corner_radius=6, screw_hole_diameter=4, screw_post_inset=8,
             vent_slot_count=12, cable_width=20, cable_height=12, cable_position=80),
        # 圆角 0 / =壁厚 / 大
        full(corner_radius=0), full(corner_radius=2.0),
        full(inner_length=140, inner_width=100, corner_radius=14, screw_post_inset=9,
             cable_position=70, vent_slot_count=10),
        full(inner_length=120, inner_width=90, corner_radius=10, screw_post_inset=8,
             cable_position=60),
        # 壁厚边界
        full(wall_thickness=1.2, corner_radius=1.2),
        full(wall_thickness=1.2, corner_radius=0),
        full(inner_length=120, inner_width=90, inner_height=40, wall_thickness=6.0,
             corner_radius=6.0, screw_post_inset=8, cable_position=60, vent_slot_count=10),
        full(inner_length=100, inner_width=80, wall_thickness=6.0, corner_radius=0,
             screw_post_inset=8, cable_position=50),
        # 内腔小 / 大 / 高边界
        full(inner_length=24, inner_width=20, inner_height=8, wall_thickness=1.2,
             corner_radius=0, screw_hole_diameter=1.5, screw_post_inset=3.0,
             vent_enabled=False, vent_slot_count=0, cable_width=6,
             cable_height=3, cable_position=12),
        full(inner_length=30, inner_width=24, inner_height=12, wall_thickness=1.6,
             corner_radius=1.6, screw_hole_diameter=2.0, screw_post_inset=3.8,
             vent_slot_count=2, cable_width=8, cable_height=5, cable_position=15),
        full(inner_length=240, inner_width=180, inner_height=90, wall_thickness=3.5,
             corner_radius=8, screw_hole_diameter=5, screw_post_inset=10,
             vent_slot_count=20, cable_width=30, cable_height=20, cable_position=120),
        full(inner_height=8, cable_height=6, vent_slot_count=4),  # 线缆高=H-2 边界
        full(inner_height=150, cable_height=30, vent_slot_count=8),
        # 孔径边界 + 柱间隙边界（inset=r_post+0.3，R 小使 SDF=直壁间隙）
        full(screw_hole_diameter=1.5, screw_post_inset=1.5 / 2 + 1.2 + 0.3, corner_radius=2.0),
        full(inner_length=120, inner_width=90, screw_hole_diameter=6.0,
             screw_post_inset=6.0 / 2 + 1.2 + 0.3, corner_radius=2.0, cable_position=60),
        full(screw_hole_diameter=6.0, screw_post_inset=7.0, vent_slot_count=6),
        full(screw_hole_diameter=1.5, screw_post_inset=4.0),
        # 散热 关 / 1 / 多 / 跨度边界（W=span+8）
        full(vent_enabled=False, vent_slot_count=0),
        # 关闭时槽数越界只警告并忽略（与线缆口尺寸同口径），不得拦截
        full(vent_enabled=False, vent_slot_count=99),
        full(vent_enabled=False, vent_slot_count=-3),
        full(vent_slot_count=1), full(vent_slot_count=2),
        full(inner_length=160, inner_width=110, vent_slot_count=16, cable_position=80,
             screw_post_inset=8),
        # span=W-8 精确边界（大 n 时与 G-07 开孔率<=0.25 不可兼得，故取 n=3）
        full(inner_length=60, inner_width=21, vent_slot_count=3, cable_position=30,
             cable_width=10, cable_height=8),
        full(inner_length=240, inner_width=180, inner_height=90, wall_thickness=3.5,
             corner_radius=8, screw_hole_diameter=5, screw_post_inset=10,
             vent_slot_count=24, cable_width=30, cable_height=20, cable_position=120),
        # 线缆 关 / 左右边界 / 高边界 / 宽
        full(cable_enabled=False),
        # 左右位置边界：G-10 间隙=1 精确处（G-08 韧带=3 处必压柱，不可达）
        full(cable_position=5.2 + 6.0, corner_radius=2.0, screw_hole_diameter=1.5,
             screw_post_inset=2.25, vent_slot_count=6),
        full(cable_position=90 - 5.2 - 6.0, corner_radius=2.0, screw_hole_diameter=1.5,
             screw_post_inset=2.25, vent_slot_count=6),
        full(cable_width=40, cable_position=45, corner_radius=2.0),
        full(cable_width=3, cable_height=3, cable_position=45),
        full(cable_height=26),  # H-2=26 高边界
        # 组合极端
        full(inner_length=60, inner_width=44, inner_height=16, wall_thickness=1.2,
             corner_radius=0, screw_hole_diameter=1.5, screw_post_inset=3.0,
             vent_slot_count=6, cable_width=10, cable_height=6, cable_position=30),
        full(inner_length=200, inner_width=60, inner_height=30, wall_thickness=2.5,
             corner_radius=5, screw_hole_diameter=4, screw_post_inset=8,
             vent_slot_count=8, cable_width=24, cable_height=14, cable_position=100),
        full(inner_length=70, inner_width=70, inner_height=70, wall_thickness=3,
             corner_radius=3, screw_hole_diameter=3.5, screw_post_inset=7,
             vent_slot_count=10, cable_width=16, cable_height=24, cable_position=35),
    ]
    return cases


def random_cases(rng: random.Random, want: int, seen: set) -> list[dict]:
    out, attempts = [], 0
    while len(out) < want and attempts < want * 60:
        attempts += 1
        L = round(rng.uniform(26, 220), 1)
        W = round(rng.uniform(22, 160), 1)
        H = round(rng.uniform(8, 90), 1)
        t = rng.choice([1.2, 1.6, 2.0, 2.4, 3.0, 4.0, 5.0, 6.0,
                        round(rng.uniform(1.2, 6.0), 2)])
        if t > min(L, W) / 4 or t >= H:
            continue
        r_choice = rng.random()
        if r_choice < 0.2:
            R = 0.0
        elif r_choice < 0.4:
            R = t
        else:
            R = round(rng.uniform(t, min(16.0, min(L, W) / 2)), 2)
        d = rng.choice([1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 5.0, 6.0,
                        round(rng.uniform(1.5, 6.0), 2)])
        r_post = d / 2 + 1.2
        inset_hi = min(min(L, W) / 2 - 1.5, (min(L, W) - 2 * r_post - 2) / 2 - 0.1,
                       r_post + 5.0)
        if inset_hi <= r_post + 0.35:
            continue
        inset = round(rng.uniform(r_post + 0.35, inset_hi), 2)
        vent = rng.random() < 0.65
        n = 0
        if vent:
            max_n = int((W - 8 - 3) // 5) + 1
            if max_n < 1:
                continue
            n = rng.randint(1, min(max_n, 24))
        cable = rng.random() < 0.7
        cw = round(rng.uniform(3, min(40.0, L - 8)), 1) if cable else 10.0
        ch = round(rng.uniform(3, max(3.1, H - 2.5)), 1) if cable else 6.0
        pos_lo, pos_hi = 3 + cw / 2 + 0.5, L - 3 - cw / 2 - 0.5
        if cable and pos_hi <= pos_lo:
            continue
        pos = round(rng.uniform(pos_lo, pos_hi), 1) if cable else L / 2
        p = full(inner_length=L, inner_width=W, inner_height=H, wall_thickness=t,
                 corner_radius=R, screw_hole_diameter=d, screw_post_inset=inset,
                 vent_enabled=vent, vent_slot_count=n, cable_enabled=cable,
                 cable_width=cw, cable_height=ch, cable_position=pos)
        ok, _ = legal(p)
        key = json.dumps(p, sort_keys=True)
        if ok and key not in seen:
            seen.add(key)
            out.append(p)
    return out


def illegal_cases() -> list[tuple[str, object]]:
    """(名称, 参数 dict 或原始 JSON 文本)。每条只违反一条规则，须 exit2 零文件。"""
    return [
        ("壁厚0.5<P-03", full(wall_thickness=0.5)),
        ("壁厚6.5>上限", full(wall_thickness=6.5)),
        ("内长19<下限", full(inner_length=19, cable_position=9.5)),
        ("内高7<下限", full(inner_height=7, cable_height=3)),
        ("0<R<t内圆角为负", full(corner_radius=1.0)),
        ("R>min(L,W)/2", full(corner_radius=40)),
        ("孔径1.4<下限", full(screw_hole_diameter=1.4)),
        ("孔径6.5>上限", full(screw_hole_diameter=6.5)),
        ("柱壁干涉inset过小", full(screw_post_inset=2.6)),
        ("柱柱干涉inset过大", full(inner_width=30, screw_post_inset=13,
                                  vent_enabled=False, vent_slot_count=0)),
        ("散热启用槽数0", full(vent_slot_count=0)),
        ("槽数25>CLI上限24", full(inner_length=200, inner_width=160,
                                 vent_slot_count=25, cable_position=100)),
        ("散热跨度超W-8", full(vent_slot_count=12)),
        ("线缆左韧带<3", full(cable_position=8)),
        ("线缆右韧带<3", full(cable_position=84)),
        ("线缆高超H-1.5", full(cable_height=27)),
        ("线缆宽<3", full(cable_width=2)),
        ("线缆位置出界", full(cable_position=95)),
        ("未知键", {**full(), "wall_thicknes": 2.0}),
        ("缺必填wall_thickness", {k: v for k, v in full().items() if k != "wall_thickness"}),
        ("槽数非整数8.5", full(vent_slot_count=8.5)),
        ("槽数bool", full(vent_slot_count=True)),
        ("vent_enabled非bool", full(vent_enabled="yes")),
        ("内长字符串", full(inner_length="90")),
        ("畸形JSON", "{not json"),
        ("顶层非对象", "[1,2,3]"),
    ]


# ---------------------------------------------------------------------------
# 独立 STL 解析与网格校验（不复用 tools 内其它校验器）
# ---------------------------------------------------------------------------

def parse_stl(path: Path):
    data = path.read_bytes()
    if len(data) >= 84:
        (count,) = struct.unpack_from("<I", data, 80)
        if count > 0 and len(data) == 84 + 50 * count:
            tris, off = [], 84
            for _ in range(count):
                v = struct.unpack_from("<12fH", data, off)
                off += 50
                tris.append((v[0:3], v[3:6], v[6:9], v[9:12]))
            return tris
    text = data.decode("utf-8")
    tris, normal, verts = [], None, []
    for line in text.splitlines():
        parts = line.split()
        if not parts:
            continue
        if parts[0] == "facet":
            normal = tuple(float(x) for x in parts[2:5]); verts = []
        elif parts[0] == "vertex":
            verts.append(tuple(float(x) for x in parts[1:4]))
        elif parts[0] == "endfacet":
            if len(verts) != 3:
                raise ValueError(f"facet 顶点数 {len(verts)} != 3")
            tris.append((normal, *verts)); normal, verts = None, []
    if not tris:
        raise ValueError("未解析到 facet")
    return tris


def _sub(a, b): return (a[0] - b[0], a[1] - b[1], a[2] - b[2])
def _cross(a, b): return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])
def _dot(a, b): return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def mesh_stats(tris) -> dict:
    def weld(v):
        return tuple(round(c, 6) + 0.0 for c in v)
    edge_refs = defaultdict(list)
    links = defaultdict(list)
    vol = 0.0
    degenerate = bad_normal = 0
    mins = [math.inf] * 3
    maxs = [-math.inf] * 3
    welded = []
    for i, (normal, v0, v1, v2) in enumerate(tris):
        w = [weld(v) for v in (v0, v1, v2)]
        welded.append(w)
        for a, b in ((0, 1), (1, 2), (2, 0)):
            if w[a] == w[b]:
                continue
            edge_refs[tuple(sorted((w[a], w[b])))].append((i, w[a] < w[b]))
        if len(set(w)) == 3:
            for k in range(3):
                links[w[k]].append((w[(k + 1) % 3], w[(k + 2) % 3]))
        cr = _cross(_sub(v1, v0), _sub(v2, v0))
        cr_len = math.sqrt(_dot(cr, cr))
        if cr_len / 2 <= 1e-12:
            degenerate += 1
        else:
            n_len = math.sqrt(_dot(normal, normal))
            if n_len <= 1e-12 or abs(n_len - 1) > 1e-3 or \
                    _dot(normal, cr) / (n_len * cr_len) <= 0.999:
                bad_normal += 1
        vol += _dot(v0, _cross(v1, v2)) / 6.0
        for v in (v0, v1, v2):
            for k in range(3):
                mins[k] = min(mins[k], v[k]); maxs[k] = max(maxs[k], v[k])
    boundary = sum(1 for r in edge_refs.values() if len(r) == 1)
    nonman = sum(1 for r in edge_refs.values() if len(r) > 2)
    imbalance = sum(1 for r in edge_refs.values()
                    if sum(1 for _, f in r if f) * 2 != len(r))
    bowtie = 0
    for link_edges in links.values():
        parent = {}
        def find(x, parent=parent):
            parent.setdefault(x, x)
            while parent[x] != x:
                parent[x] = parent[parent[x]]; x = parent[x]
            return x
        for a, b in link_edges:
            ra, rb = find(a), find(b)
            if ra != rb:
                parent[ra] = rb
        if len({find(a) for a, _ in link_edges}) > 1:
            bowtie += 1
    parent = list(range(len(tris)))
    def find2(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]; x = parent[x]
        return x
    for refs in edge_refs.values():
        for other, _ in refs[1:]:
            ra, rb = find2(refs[0][0]), find2(other)
            if ra != rb:
                parent[ra] = rb
    components = len({find2(i) for i in range(len(tris))}) if tris else 0
    vertices = {v for w in welded for v in w}
    return dict(triangles=len(tris), volume=vol, bbox_min=mins, bbox_max=maxs,
                boundary=boundary, nonmanifold=nonman, imbalance=imbalance,
                bowtie=bowtie, degenerate=degenerate, bad_normal=bad_normal,
                components=components,
                chi=len(vertices) - len(edge_refs) + len(tris))


# ---------------------------------------------------------------------------
# 扫测执行
# ---------------------------------------------------------------------------

def run_case(binary: Path, work: Path, name: str, params) -> tuple[int, list[Path], str]:
    case_dir = work / name
    case_dir.mkdir(parents=True, exist_ok=True)
    params_path = case_dir / "params.json"
    if isinstance(params, str):
        params_path.write_text(params, encoding="utf-8")
    else:
        params_path.write_text(json.dumps(params), encoding="utf-8")
    prefix = case_dir / "out"
    proc = subprocess.run([str(binary), "--params", str(params_path),
                           "--out", str(prefix)],
                          capture_output=True, text=True, timeout=60)
    produced = sorted(p for p in case_dir.iterdir() if p.name != "params.json")
    return proc.returncode, produced, (proc.stderr or proc.stdout).strip()


def check_legal(binary, work, idx, p):
    """返回 (失败项列表 [(检查名, 详情)], base_stats, lid_stats)。"""
    fails = []
    code, produced, err = run_case(binary, work, f"legal-{idx:04d}", p)
    if code != 0:
        return [("cli_exit0", f"exit={code} {err[:200]}")], None, None
    names = {f.name for f in produced}
    expect = {"out-base.stl", "out-lid.stl", "out-report.json", "out-report.txt"}
    if names != expect:
        fails.append(("output_files", f"产出 {sorted(names)} != {sorted(expect)}"))
        if "out-report.json" not in names:
            return fails, None, None
    report = json.loads((work / f"legal-{idx:04d}" / "out-report.json").read_text())
    if report.get("pass") is not True or not all(c.get("pass") for c in report.get("checks", [])):
        fails.append(("report_pass", "pass!=true 或 checks 有失败"))
    for k, v in p.items():
        rv = report.get("params", {}).get(k)
        if isinstance(v, bool) or isinstance(v, int):
            if rv != v:
                fails.append(("params_echo", f"{k}: {rv} != {v}"))
        elif rv is None or abs(rv - v) > 1e-9:
            fails.append(("params_echo", f"{k}: {rv} != {v}"))
    L, W, H, t = p["inner_length"], p["inner_width"], p["inner_height"], p["wall_thickness"]
    lip_h = min(max(H / 4, 2.0), 5.0)
    expect_bbox = {"base": (L + 2 * t, W + 2 * t, t + H),
                   "lid": (L + 2 * t, W + 2 * t, t + lip_h)}
    expect_genus = {"base": 1 if p["cable_enabled"] else 0,
                    "lid": 4 + (p["vent_slot_count"] if p["vent_enabled"] else 0)}
    stats = {}
    for part in ("base", "lid"):
        stl = work / f"legal-{idx:04d}" / f"out-{part}.stl"
        if not stl.exists():
            continue
        try:
            st = mesh_stats(parse_stl(stl))
        except Exception as e:  # 解析失败即失败项，不中断扫测
            fails.append((f"{part}_parse", str(e)))
            continue
        stats[part] = st
        rep = report.get(part, {})
        def chk(cond, name, detail):
            if not cond:
                fails.append((f"{part}_{name}", detail))
        chk(st["boundary"] == 0, "boundary0", f"边界边={st['boundary']}")
        chk(st["nonmanifold"] == 0, "nonmanifold0", f"非流形边={st['nonmanifold']}")
        chk(st["imbalance"] == 0, "imbalance0", f"方向失衡边={st['imbalance']}")
        chk(st["bowtie"] == 0, "bowtie0", f"bowtie顶点={st['bowtie']}")
        chk(st["degenerate"] == 0, "degenerate0", f"退化面={st['degenerate']}")
        chk(st["bad_normal"] == 0, "normals", f"坏法向面={st['bad_normal']}")
        chk(st["volume"] > 0, "volume_positive", f"体积={st['volume']:.3f}")
        chk(st["components"] == 1, "single_component", f"边连通分量={st['components']}")
        chk(st["chi"] == 2 - 2 * expect_genus[part], "euler",
            f"chi={st['chi']} 期望 {2 - 2 * expect_genus[part]} (g={expect_genus[part]})")
        chk(st["triangles"] == rep.get("triangles"), "report_triangles",
            f"网格 {st['triangles']} vs 报告 {rep.get('triangles')}")
        rv = rep.get("volume_mm3", float("nan"))
        chk(abs(st["volume"] - rv) <= max(0.05, 1e-5 * abs(rv)), "report_volume",
            f"网格 {st['volume']:.4f} vs 报告 {rv}")
        for k in range(3):
            chk(abs(st["bbox_min"][k] - rep.get("bbox_min_mm", [9e9] * 3)[k]) <= 1e-3
                and abs(st["bbox_max"][k] - rep.get("bbox_max_mm", [9e9] * 3)[k]) <= 1e-3,
                "report_bbox", f"轴{k} 网格 [{st['bbox_min'][k]},{st['bbox_max'][k]}] "
                               f"vs 报告 [{rep.get('bbox_min_mm')},{rep.get('bbox_max_mm')}]")
            size = st["bbox_max"][k] - st["bbox_min"][k]
            chk(abs(size - expect_bbox[part][k]) <= 0.05, "derived_bbox",
                f"轴{k} 实测 {size:.4f} vs 派生 {expect_bbox[part][k]}")
    return fails, stats.get("base"), stats.get("lid")


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description="Enclofit 参数空间扫测（见文件头判定口径）")
    ap.add_argument("--bin", default=str(DEFAULT_BIN), help="CLI 二进制路径")
    ap.add_argument("--seed", type=int, default=20261226)
    ap.add_argument("--legal", type=int, default=230, help="合法组合目标数（>=200）")
    ap.add_argument("--limit-legal", type=int, default=0, help="只跑前 N 组合法（调试）")
    ap.add_argument("--examples", type=int, default=5, help="每类失败展示样例数")
    ap.add_argument("--json-out", help="汇总 JSON 输出路径")
    ap.add_argument("--keep-temp", action="store_true", help="保留临时目录")
    args = ap.parse_args(argv)

    binary = Path(args.bin)
    if not binary.exists():
        print(f"error: 二进制不存在: {binary}（先 cargo build --release）", file=sys.stderr)
        return 2
    directed = directed_cases()
    bad_directed = [(i, legal(p)[1], p) for i, p in enumerate(directed) if not legal(p)[0]]
    if bad_directed:
        print("error: 定向边界用例与合法性谓词不一致（生成器规则已变？更新脚本）:",
              file=sys.stderr)
        for i, why, p in bad_directed:
            print(f"  directed[{i}] {why}: {json.dumps(p)}", file=sys.stderr)
        return 2
    seen = {json.dumps(p, sort_keys=True) for p in directed}
    rng = random.Random(args.seed)
    legal_cases = directed + random_cases(rng, max(0, args.legal - len(directed)), seen)
    if args.limit_legal:
        legal_cases = legal_cases[:args.limit_legal]
    coverage = Counter()
    for p in legal_cases:
        coverage.update(tags(p))

    work = Path(tempfile.mkdtemp(prefix="enclofit-sweep-"))
    fail_counter: Counter = Counter()
    examples: dict[str, list] = defaultdict(list)
    part_totals = {part: Counter() for part in ("base", "lid")}
    legal_pass = 0
    try:
        for idx, p in enumerate(legal_cases):
            fails, base_st, lid_st = check_legal(binary, work, idx, p)
            for part, st in (("base", base_st), ("lid", lid_st)):
                if st:
                    for k in ("boundary", "nonmanifold", "imbalance", "bowtie",
                              "degenerate", "bad_normal"):
                        part_totals[part][k] += st[k]
                        part_totals[part][k + "_max"] = max(part_totals[part][k + "_max"], st[k])
                    part_totals[part]["files"] += 1
                    if st["boundary"] == 0 and st["nonmanifold"] == 0 and \
                            st["imbalance"] == 0 and st["bowtie"] == 0:
                        part_totals[part]["manifold_files"] += 1
            if not fails:
                legal_pass += 1
            for name, detail in fails:
                fail_counter[name] += 1
                if len(examples[name]) < args.examples:
                    examples[name].append({"case": idx, "detail": detail, "params": p})
        illegal_results = []
        for j, (name, params) in enumerate(illegal_cases()):
            code, produced, err = run_case(binary, work, f"illegal-{j:02d}", params)
            ok = code == 2 and not produced
            illegal_results.append({"name": name, "exit": code,
                                    "files": [f.name for f in produced], "ok": ok,
                                    "stderr_head": err[:160]})
            if not ok:
                fail_counter["illegal_rejected"] += 1
                if len(examples["illegal_rejected"]) < args.examples:
                    examples["illegal_rejected"].append(
                        {"case": name, "detail": f"exit={code} files={[f.name for f in produced]}",
                         "params": params})
    finally:
        if args.keep_temp:
            print(f"临时目录保留: {work}")
        else:
            import shutil
            shutil.rmtree(work, ignore_errors=True)

    illegal_pass = sum(1 for r in illegal_results if r["ok"])
    print(f"== Enclofit 扫测汇总 (bin={binary}, seed={args.seed}) ==")
    print(f"合法组合: {len(legal_cases)} 组（定向 {min(len(directed), len(legal_cases))} + 随机 "
          f"{max(0, len(legal_cases) - len(directed))}），全过 {legal_pass}，"
          f"失败 {len(legal_cases) - legal_pass} "
          f"({(len(legal_cases) - legal_pass) / max(len(legal_cases), 1):.1%})")
    print(f"非法组合: {len(illegal_results)} 组，正确拦截(exit2零文件) {illegal_pass}，"
          f"失败 {len(illegal_results) - illegal_pass}")
    print("\n-- 覆盖标签计数 --")
    for tag, cnt in sorted(coverage.items()):
        print(f"  {tag}: {cnt}")
    print("\n-- 每件网格异常总量（全部合法组）--")
    for part in ("base", "lid"):
        c = part_totals[part]
        print(f"  {part}: 文件 {c['files']}，单流形 {c['manifold_files']}，"
              f"边界边总 {c['boundary']}(max {c['boundary_max']})，"
              f"非流形边总 {c['nonmanifold']}(max {c['nonmanifold_max']})，"
              f"失衡总 {c['imbalance']}，bowtie总 {c['bowtie']}，"
              f"退化总 {c['degenerate']}，坏法向总 {c['bad_normal']}")
    if fail_counter:
        print("\n-- 失败项计数（按检查名）--")
        for name, cnt in fail_counter.most_common():
            print(f"  {name}: {cnt}")
        print("\n-- 失败样例参数 --")
        for name in fail_counter:
            for ex in examples[name][:args.examples]:
                print(f"  [{name}] case={ex['case']} {ex['detail']}")
                print(f"    params={json.dumps(ex['params'], ensure_ascii=False)}")
    else:
        print("\n全部通过。")
    if args.json_out:
        Path(args.json_out).write_text(json.dumps({
            "legal_total": len(legal_cases), "legal_pass": legal_pass,
            "illegal_total": len(illegal_results), "illegal_pass": illegal_pass,
            "coverage": dict(coverage), "fail_counter": dict(fail_counter),
            "part_totals": {k: dict(v) for k, v in part_totals.items()},
            "examples": {k: v for k, v in examples.items()},
            "illegal_results": illegal_results,
        }, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"\n汇总 JSON: {args.json_out}")
    return 0 if not fail_counter else 1


if __name__ == "__main__":
    sys.exit(main())
