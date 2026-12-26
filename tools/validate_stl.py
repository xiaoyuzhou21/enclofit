#!/usr/bin/env python3
"""Validate an STL mesh for basic slicer suitability.

Parses both ASCII and binary STL (standard library only) and reports:
triangle count, bounding box, signed volume (divergence theorem),
surface area, degenerate triangles, stored-normal vs. vertex-winding
consistency, and watertightness via undirected edge pairing.

Usage:
    python3 tools/validate_stl.py file.stl [--json]

Exit codes: 0 = PASS or PASS_WITH_WARNINGS, 1 = FAIL (not slicer-ready),
2 = usage / I/O / parse error.

Units are whatever the STL uses (conventionally millimetres); volume is
reported in cubic units and area in square units of that same unit.
"""

from __future__ import annotations

import argparse
import json
import math
import struct
import sys
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path

Vec3 = tuple[float, float, float]
Triangle = tuple[Vec3, Vec3, Vec3, Vec3]  # (stored_normal, v0, v1, v2)

# A triangle whose area is at most this is degenerate (spec M-03:
# area > 1e-12 required). Doubled area |cross| = 2*area, so the cross
# threshold is 2e-12, not 1e-12.
DEGENERATE_AREA_EPS = 1e-12
# Vertices are keyed for edge pairing after rounding to this many decimals,
# so ASCII text round-off does not split a shared vertex.
VERTEX_ROUND_DECIMALS = 6
# Stored normal counts as agreeing with winding when cos(angle) exceeds this.
NORMAL_AGREE_COS = 0.999


@dataclass
class Report:
    file: str
    format: str
    triangles: int = 0
    bbox_min: Vec3 | None = None
    bbox_max: Vec3 | None = None
    bbox_size: Vec3 | None = None
    signed_volume: float = 0.0
    surface_area: float = 0.0
    degenerate_triangles: int = 0
    non_finite_triangles: int = 0
    normal_ok: int = 0
    normal_flipped: int = 0
    normal_zero: int = 0
    normal_mismatched: int = 0
    normal_non_unit: int = 0
    vertices: int = 0
    edges: int = 0
    euler_characteristic: int = 0
    normal_max_angle_deg: float = 0.0
    edge_count_distribution: dict[int, int] = field(default_factory=dict)
    boundary_edges: int = 0        # undirected edges seen exactly once
    non_manifold_edges: int = 0    # undirected edges seen 3+ times
    directed_edge_duplicates: int = 0  # deprecated alias of directed_edge_imbalances
    directed_edge_imbalances: int = 0  # edges whose forward/reverse refs differ
    non_manifold_vertices: int = 0     # bowtie vertices: link has >1 component
    watertight: bool = False
    verdict: str = "FAIL"
    reasons: list[str] = field(default_factory=list)
    warnings: list[str] = field(default_factory=list)

    def to_dict(self) -> dict:
        return {
            "file": self.file,
            "format": self.format,
            "triangles": self.triangles,
            "bbox_min": list(self.bbox_min) if self.bbox_min else None,
            "bbox_max": list(self.bbox_max) if self.bbox_max else None,
            "bbox_size": list(self.bbox_size) if self.bbox_size else None,
            "signed_volume": self.signed_volume,
            "abs_volume": abs(self.signed_volume),
            "surface_area": self.surface_area,
            "degenerate_triangles": self.degenerate_triangles,
            "non_finite_triangles": self.non_finite_triangles,
            "normals": {
                "ok": self.normal_ok,
                "flipped": self.normal_flipped,
                "zero_stored": self.normal_zero,
                "mismatched": self.normal_mismatched,
                "non_unit": self.normal_non_unit,
                "max_angle_deg": self.normal_max_angle_deg,
            },
            "edge_count_distribution": {
                str(k): v for k, v in sorted(self.edge_count_distribution.items())
            },
            "boundary_edges": self.boundary_edges,
            "non_manifold_edges": self.non_manifold_edges,
            "directed_edge_duplicates": self.directed_edge_duplicates,
            "directed_edge_imbalances": self.directed_edge_imbalances,
            "non_manifold_vertices": self.non_manifold_vertices,
            "vertices": self.vertices,
            "edges": self.edges,
            "euler_characteristic": self.euler_characteristic,
            "watertight": self.watertight,
            "verdict": self.verdict,
            "reasons": self.reasons,
            "warnings": self.warnings,
        }


# --------------------------------------------------------------------------
# Parsing
# --------------------------------------------------------------------------

def parse_binary(data: bytes) -> list[Triangle]:
    if len(data) < 84:
        raise ValueError("binary STL too short for header + triangle count")
    (count,) = struct.unpack_from("<I", data, 80)
    expected = 84 + 50 * count
    if len(data) != expected:
        raise ValueError(
            f"binary STL size mismatch: header declares {count} triangles "
            f"({expected} bytes) but file is {len(data)} bytes"
        )
    triangles: list[Triangle] = []
    offset = 84
    for _ in range(count):
        vals = struct.unpack_from("<12fH", data, offset)
        offset += 50
        normal = (vals[0], vals[1], vals[2])
        v0 = (vals[3], vals[4], vals[5])
        v1 = (vals[6], vals[7], vals[8])
        v2 = (vals[9], vals[10], vals[11])
        triangles.append((normal, v0, v1, v2))
    return triangles


def parse_ascii(text: str) -> list[Triangle]:
    triangles: list[Triangle] = []
    normal: Vec3 = (0.0, 0.0, 0.0)
    vertices: list[Vec3] = []
    for lineno, raw in enumerate(text.splitlines(), start=1):
        parts = raw.split()
        if not parts:
            continue
        keyword = parts[0].lower()
        if keyword == "facet":
            # facet normal nx ny nz
            if len(parts) != 5 or parts[1].lower() != "normal":
                raise ValueError(f"line {lineno}: malformed facet line: {raw.strip()!r}")
            normal = (float(parts[2]), float(parts[3]), float(parts[4]))
            vertices = []
        elif keyword == "vertex":
            if len(parts) != 4:
                raise ValueError(f"line {lineno}: malformed vertex line: {raw.strip()!r}")
            vertices.append((float(parts[1]), float(parts[2]), float(parts[3])))
        elif keyword == "endfacet":
            if len(vertices) != 3:
                raise ValueError(
                    f"line {lineno}: facet has {len(vertices)} vertices, expected 3"
                )
            triangles.append((normal, vertices[0], vertices[1], vertices[2]))
            vertices = []
        # solid / endsolid / outer loop / endloop need no handling.
    if not triangles:
        raise ValueError("no facets found; not a valid ASCII STL")
    return triangles


def parse_stl(path: Path) -> tuple[str, list[Triangle]]:
    """Detect format. Size-consistent binary wins over a 'solid' header,
    because some binary writers put 'solid' in the 80-byte header."""
    data = path.read_bytes()
    if len(data) >= 84:
        (count,) = struct.unpack_from("<I", data, 80)
        if count > 0 and len(data) == 84 + 50 * count:
            return "binary", parse_binary(data)
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError:
        text = data.decode("latin-1")
    if "facet" in text.lower():
        return "ascii", parse_ascii(text)
    # Last resort: try binary so the size-mismatch message is informative.
    return "binary", parse_binary(data)


# --------------------------------------------------------------------------
# Geometry helpers
# --------------------------------------------------------------------------

def sub(a: Vec3, b: Vec3) -> Vec3:
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def cross(a: Vec3, b: Vec3) -> Vec3:
    return (
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    )


def dot(a: Vec3, b: Vec3) -> float:
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def norm(a: Vec3) -> float:
    return math.sqrt(dot(a, a))


def vertex_key(v: Vec3) -> Vec3:
    # "+ 0.0" normalises -0.0 to 0.0 so signed zeros pair up.
    return tuple(round(c, VERTEX_ROUND_DECIMALS) + 0.0 for c in v)  # type: ignore[return-value]


# --------------------------------------------------------------------------
# Analysis
# --------------------------------------------------------------------------

def analyse(path: Path, fmt: str, triangles: list[Triangle]) -> Report:
    report = Report(file=str(path), format=fmt, triangles=len(triangles))

    mins = [math.inf, math.inf, math.inf]
    maxs = [-math.inf, -math.inf, -math.inf]
    undirected: Counter = Counter()
    directed: Counter = Counter()
    vertex_set: set = set()
    vertex_links: dict = {}  # vertex -> list of link edges (other two vertices)
    finite_triangles = 0

    for normal, v0, v1, v2 in triangles:
        coords = normal + v0 + v1 + v2
        if not all(math.isfinite(c) for c in coords):
            report.non_finite_triangles += 1
            continue

        finite_triangles += 1
        for v in (v0, v1, v2):
            for axis in range(3):
                mins[axis] = min(mins[axis], v[axis])
                maxs[axis] = max(maxs[axis], v[axis])

        # Signed volume via the divergence theorem: sum of signed volumes
        # of tetrahedra (origin, v0, v1, v2). Positive when winding is
        # outward (counter-clockwise seen from outside) on a closed mesh.
        report.signed_volume += dot(v0, cross(v1, v2)) / 6.0

        face_cross = cross(sub(v1, v0), sub(v2, v0))
        cross_len = norm(face_cross)
        report.surface_area += 0.5 * cross_len

        if cross_len <= 2.0 * DEGENERATE_AREA_EPS:
            report.degenerate_triangles += 1
        else:
            # Stored normal vs. winding-implied normal.
            stored_len = norm(normal)
            if stored_len > 1e-12 and abs(stored_len - 1.0) > 1e-3:
                report.normal_non_unit += 1
            if stored_len <= 1e-12:
                report.normal_zero += 1
            else:
                cos_angle = dot(normal, face_cross) / (stored_len * cross_len)
                cos_clamped = max(-1.0, min(1.0, cos_angle))
                angle = math.degrees(math.acos(cos_clamped))
                report.normal_max_angle_deg = max(report.normal_max_angle_deg, angle)
                if cos_angle < 0.0:
                    report.normal_flipped += 1
                elif cos_angle >= NORMAL_AGREE_COS:
                    report.normal_ok += 1
                else:
                    report.normal_mismatched += 1

        keys = [vertex_key(v) for v in (v0, v1, v2)]
        vertex_set.update(keys)
        if len(set(keys)) == 3:
            for i in range(3):
                vertex_links.setdefault(keys[i], []).append(
                    (keys[(i + 1) % 3], keys[(i + 2) % 3]))
        for a, b in ((keys[0], keys[1]), (keys[1], keys[2]), (keys[2], keys[0])):
            if a == b:
                continue  # collapsed edge of a degenerate triangle
            undirected[(a, b) if a < b else (b, a)] += 1
            directed[(a, b)] += 1

    if report.triangles > report.non_finite_triangles:
        report.bbox_min = (mins[0], mins[1], mins[2])
        report.bbox_max = (maxs[0], maxs[1], maxs[2])
        report.bbox_size = tuple(maxs[i] - mins[i] for i in range(3))  # type: ignore[assignment]

    report.vertices = len(vertex_set)
    report.edges = len(undirected)
    # Euler characteristic chi = V - E + F (2 for one genus-0 solid;
    # each through-hole subtracts 2, each extra solid adds 2). F counts
    # finite triangles only: non-finite ones contributed no vertices or
    # edges above, so counting them would corrupt chi. Note chi of a
    # multi-shell file whose shells share edges/vertices is NOT
    # 2*C-2g for the shell count C; shared cells are welded once.
    report.euler_characteristic = report.vertices - report.edges + finite_triangles
    distribution: Counter = Counter(undirected.values())
    report.edge_count_distribution = dict(sorted(distribution.items()))
    report.boundary_edges = distribution.get(1, 0)
    report.non_manifold_edges = sum(
        count for times, count in distribution.items() if times >= 3
    )
    # Winding consistency is a per-undirected-edge balance question:
    # forward refs must equal reverse refs. A coplanar-contact edge
    # referenced 2x forward + 2x reverse (two closed shells touching)
    # is balanced and must NOT be reported as a winding clash; a
    # 3-1 or 4-0 split is a flipped face even amid contact. Counting
    # "any directed edge seen twice" misdiagnoses the balanced case.
    report.directed_edge_imbalances = sum(
        1 for (a, b) in undirected
        if directed[(a, b)] != directed[(b, a)]
    )
    report.directed_edge_duplicates = report.directed_edge_imbalances
    # Bowtie (non-manifold) vertices: edge pairing alone passes a
    # vertex where two fans meet only at a point (e.g. a duplicated
    # hole-bridge vertex). The vertex link must be one component.
    report.non_manifold_vertices = 0
    for link_edges in vertex_links.values():
        parent: dict = {}

        def find(x, parent=parent):
            parent.setdefault(x, x)
            while parent[x] != x:
                parent[x] = parent[parent[x]]
                x = parent[x]
            return x

        for a, b in link_edges:
            ra, rb = find(a), find(b)
            if ra != rb:
                parent[ra] = rb
        if len({find(a) for a, _ in link_edges}) > 1:
            report.non_manifold_vertices += 1
    report.watertight = (
        report.triangles > 0
        and report.boundary_edges == 0
        and report.non_manifold_edges == 0
        and report.directed_edge_imbalances == 0
        and report.non_manifold_vertices == 0
    )

    judge(report)
    return report


def judge(report: Report) -> None:
    """Slicer-suitability verdict. FAIL = a slicer will likely mis-slice
    or need repair; warnings = usually sliceable but worth fixing."""
    reasons: list[str] = []
    warnings: list[str] = []

    if report.triangles == 0:
        reasons.append("mesh has no triangles")
    if report.non_finite_triangles:
        reasons.append(
            f"{report.non_finite_triangles} triangle(s) contain NaN/Inf coordinates"
        )
    if report.boundary_edges:
        reasons.append(
            f"not watertight: {report.boundary_edges} boundary edge(s) "
            "belong to only one triangle (holes / open shell)"
        )
    if report.non_manifold_edges:
        reasons.append(
            f"non-manifold: {report.non_manifold_edges} edge(s) shared by "
            "3 or more triangles"
        )
    if report.triangles and abs(report.signed_volume) <= 1e-12:
        reasons.append("signed volume is ~0 (flat, self-cancelling, or open mesh)")
    if report.bbox_size is not None and min(report.bbox_size) <= 0:
        reasons.append(f"bounding box has a zero/negative dimension: {report.bbox_size}")

    solid = report.triangles - report.degenerate_triangles
    if report.normal_flipped:
        extra = ("; majority flipped, mesh is likely inside-out"
                 if solid > 0 and report.normal_flipped > solid / 2 else "")
        reasons.append(
            f"{report.normal_flipped} stored normal(s) oppose vertex winding{extra}"
        )

    if report.signed_volume < 0:
        reasons.append(
            "signed volume is negative: winding is inward (inside-out)"
        )
    if report.degenerate_triangles:
        ratio = report.degenerate_triangles / max(report.triangles, 1)
        msg = f"{report.degenerate_triangles} degenerate (zero-area) triangle(s)"
        if ratio >= 0.001:
            reasons.append(msg + f" ({ratio:.2%} of triangles, >= 0.1%)")
        else:
            warnings.append(msg)
    # Spec M-04: stored normals must be non-zero, unit length, and agree
    # with winding (cos > 0.999). Zero normals are sliceable in practice
    # (slicers recompute), but they fail the project acceptance spec, so
    # they are FAIL here, not warnings.
    if report.normal_zero:
        reasons.append(
            f"{report.normal_zero} triangle(s) have a zero stored normal "
            "(spec M-04 requires outward unit normals)"
        )
    if report.normal_mismatched:
        reasons.append(
            f"{report.normal_mismatched} stored normal(s) disagree with winding "
            f"by more than {math.degrees(math.acos(NORMAL_AGREE_COS)):.1f} degrees"
        )
    if report.directed_edge_imbalances:
        reasons.append(
            f"{report.directed_edge_imbalances} edge(s) have unbalanced "
            "forward/reverse references (inconsistent winding)"
        )
    if report.non_manifold_vertices:
        reasons.append(
            f"{report.non_manifold_vertices} non-manifold (bowtie) vertex/vertices: "
            "triangle fans meet only at a point (e.g. hole-bridge duplication)"
        )
    if report.normal_non_unit:
        reasons.append(
            f"{report.normal_non_unit} stored normal(s) are not unit length"
        )

    report.reasons = reasons
    report.warnings = warnings
    if reasons:
        report.verdict = "FAIL"
    elif warnings:
        report.verdict = "PASS_WITH_WARNINGS"
    else:
        report.verdict = "PASS"


# --------------------------------------------------------------------------
# Output
# --------------------------------------------------------------------------

def fmt_vec(v: Vec3 | None) -> str:
    if v is None:
        return "n/a"
    return "(" + ", ".join(f"{c:.6g}" for c in v) + ")"


def print_human(report: Report) -> None:
    dist = ", ".join(
        f"{times}x: {count}"
        for times, count in sorted(report.edge_count_distribution.items())
    ) or "none"
    lines = [
        f"File:              {report.file} ({report.format} STL)",
        f"Triangles:         {report.triangles}",
        f"Bounding box min:  {fmt_vec(report.bbox_min)}",
        f"Bounding box max:  {fmt_vec(report.bbox_max)}",
        f"Bounding box size: {fmt_vec(report.bbox_size)}",
        f"Signed volume:     {report.signed_volume:.6f} "
        f"(abs {abs(report.signed_volume):.6f})",
        f"Surface area:      {report.surface_area:.6f}",
        f"Degenerate tris:   {report.degenerate_triangles}",
        f"Normals vs winding: ok={report.normal_ok} "
        f"flipped={report.normal_flipped} zero={report.normal_zero} "
        f"mismatched={report.normal_mismatched} "
        f"max_angle={report.normal_max_angle_deg:.2f} deg",
        f"Undirected edge counts (occurrences: edges): {dist}",
        f"Boundary edges:    {report.boundary_edges}",
        f"Non-manifold edges:{report.non_manifold_edges:>2}",
        f"Dir. imbalances:   {report.directed_edge_imbalances}",
        f"Non-manifold verts:{report.non_manifold_vertices:>2}",
        f"Watertight:        {'yes' if report.watertight else 'no'}",
        f"Vertices/Edges:    {report.vertices}/{report.edges} "
        f"(Euler chi = V-E+F = {report.euler_characteristic})",
        f"Verdict:           {report.verdict}",
    ]
    for reason in report.reasons:
        lines.append(f"  FAIL: {reason}")
    for warning in report.warnings:
        lines.append(f"  WARN: {warning}")
    if report.verdict == "PASS":
        lines.append("  Suitable for slicing as-is.")
    elif report.verdict == "PASS_WITH_WARNINGS":
        lines.append("  Sliceable, but review the warnings above.")
    else:
        lines.append("  Not suitable for slicing without repair.")
    print("\n".join(lines))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Validate an STL file for slicer suitability."
    )
    parser.add_argument("file", help="path to the .stl file")
    parser.add_argument("--json", action="store_true", help="emit JSON")
    args = parser.parse_args(argv)

    path = Path(args.file)
    try:
        fmt, triangles = parse_stl(path)
    except (OSError, ValueError) as exc:
        print(f"error: cannot parse {path}: {exc}", file=sys.stderr)
        return 2

    report = analyse(path, fmt, triangles)
    if args.json:
        print(json.dumps(report.to_dict(), indent=2))
    else:
        print_human(report)
    return 0 if report.verdict != "FAIL" else 1


if __name__ == "__main__":
    sys.exit(main())
