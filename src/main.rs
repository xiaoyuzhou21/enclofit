//! enclofit: narrow-vertical parametric electronics enclosure
//! generator (base + lid). Zero external dependencies, std only.
//!
//! Input : flat JSON parameter file (mm).
//! Output: `<out>-base.stl`, `<out>-lid.stl` (ASCII STL, outward normals),
//!         `<out>-report.json` (machine-readable acceptance report),
//!         `<out>-report.txt`  (human-readable acceptance report).
//! Exit codes: 0 success / --help, 2 usage or parameter validation error
//!             (no files generated), 1 I/O or internal geometry error.
//! Output is deterministic: no timestamps, fixed segment counts and
//! fixed float formatting, so identical inputs give identical files.
//!
//! Geometry method: direct single-shell construction. Each part is one
//! closed, consistently oriented manifold shell stitched from its boundary
//! faces (outer/inner walls, rim, cavity floor, screw posts, cable jambs
//! and lintel for the base; plate, hole walls, ceiling and locating lip
//! for the lid) along shared loops, with no coincident contact faces.
//! Planar faces with holes are triangulated by an in-house strict
//! ear-clipping triangulator after bridging holes into the outer loop;
//! collinear boundary points are simplified away and fanned back in so
//! every boundary sub-edge pairs exactly with the adjacent wall band.

use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::exit;

const VERSION: &str = "0.1.8";

/// A simplified boundary edge plus the collinear chain points it replaced.
type BoundaryChain = (Pt, Pt, Vec<Pt>);
/// Quantized directed-edge key for shell statistics.
type EdgeKey = ((i64, i64), (i64, i64));

// ---------------------------------------------------------------------------
// Small 2D / 3D types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pt {
    x: f64,
    y: f64,
}

impl Pt {
    fn new(x: f64, y: f64) -> Self {
        Pt { x, y }
    }
    fn sub(self, o: Pt) -> Pt {
        Pt::new(self.x - o.x, self.y - o.y)
    }
    fn cross(self, o: Pt) -> f64 {
        self.x * o.y - self.y * o.x
    }
    fn dot(self, o: Pt) -> f64 {
        self.x * o.x + self.y * o.y
    }
    fn len(self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    fn dist(self, o: Pt) -> f64 {
        self.sub(o).len()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct V3 {
    x: f64,
    y: f64,
    z: f64,
}

impl V3 {
    fn new(x: f64, y: f64, z: f64) -> Self {
        V3 { x, y, z }
    }
    fn sub(self, o: V3) -> V3 {
        V3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    fn cross(self, o: V3) -> V3 {
        V3::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    fn dot(self, o: V3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
}

// ---------------------------------------------------------------------------
// Parameters
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Params {
    inner_length: f64,
    inner_width: f64,
    inner_height: f64,
    wall_thickness: f64,
    corner_radius: f64,
    screw_hole_diameter: f64,
    screw_post_inset: f64,
    vent_enabled: bool,
    vent_slot_count: i64,
    cable_width: f64,
    cable_height: f64,
    cable_position: f64, // centre distance from the left inner wall
    cable_enabled: bool,
    defaulted: Vec<String>,
    warnings: Vec<String>,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            inner_length: 80.0,
            inner_width: 60.0,
            inner_height: 30.0,
            wall_thickness: 2.0,
            corner_radius: 4.0,
            screw_hole_diameter: 3.0,
            screw_post_inset: 5.0,
            vent_enabled: true,
            vent_slot_count: 6,
            cable_width: 12.0,
            cable_height: 6.0,
            cable_position: f64::NAN, // sentinel: defaults to inner_length / 2
            cable_enabled: true,
            defaulted: Vec::new(),
            warnings: Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Minimal flat-JSON parser (object with number / bool / string / null values)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
#[allow(dead_code)] // Str payload kept for completeness of the JSON value type
enum Value {
    Num(f64),
    Bool(bool),
    Str(String),
    Null,
}

struct JsonParser {
    chars: Vec<char>,
    pos: usize,
}

impl JsonParser {
    fn new(text: &str) -> Self {
        // Tolerate a UTF-8 BOM (common when a params file is saved by a
        // Windows editor) instead of failing with "expected '{'".
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        JsonParser {
            chars: text.chars().collect(),
            pos: 0,
        }
    }
    fn err(&self, msg: &str) -> String {
        format!("JSON parse error at character {}: {}", self.pos, msg)
    }
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }
    fn bump(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }
    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            self.pos += 1;
        }
    }
    fn expect(&mut self, want: char) -> Result<(), String> {
        self.skip_ws();
        if self.bump() == Some(want) {
            Ok(())
        } else {
            Err(self.err(&format!("expected '{}'", want)))
        }
    }
    fn parse_string(&mut self) -> Result<String, String> {
        self.skip_ws();
        if self.bump() != Some('"') {
            return Err(self.err("expected string"));
        }
        let mut out = String::new();
        loop {
            match self.bump() {
                None => return Err(self.err("unterminated string")),
                Some('"') => return Ok(out),
                Some('\\') => match self.bump() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('/') => out.push('/'),
                    Some('b') => out.push('\u{0008}'),
                    Some('f') => out.push('\u{000C}'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('u') => {
                        let mut code: u32 = 0;
                        for _ in 0..4 {
                            let c = self.bump().ok_or_else(|| self.err("bad \\u escape"))?;
                            let d = c.to_digit(16).ok_or_else(|| self.err("bad \\u escape"))?;
                            code = code * 16 + d;
                        }
                        out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                    }
                    _ => return Err(self.err("bad escape")),
                },
                Some(c) => out.push(c),
            }
        }
    }
    fn parse_value(&mut self) -> Result<Value, String> {
        self.skip_ws();
        match self.peek() {
            Some('"') => Ok(Value::Str(self.parse_string()?)),
            Some('t') => self.parse_literal("true", Value::Bool(true)),
            Some('f') => self.parse_literal("false", Value::Bool(false)),
            Some('n') => self.parse_literal("null", Value::Null),
            Some(c) if c == '-' || c.is_ascii_digit() => {
                let start = self.pos;
                while matches!(self.peek(), Some(c) if c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E'))
                {
                    self.pos += 1;
                }
                let text: String = self.chars[start..self.pos].iter().collect();
                let n: f64 = text
                    .parse()
                    .map_err(|_| self.err(&format!("bad number '{}'", text)))?;
                if !n.is_finite() {
                    return Err(self.err("number is not finite"));
                }
                Ok(Value::Num(n))
            }
            Some('{') | Some('[') => Err(self.err(
                "nested objects/arrays are not supported: parameters must be a flat JSON object",
            )),
            _ => Err(self.err("expected a value (number, bool, string or null)")),
        }
    }
    fn parse_literal(&mut self, lit: &str, value: Value) -> Result<Value, String> {
        for want in lit.chars() {
            if self.bump() != Some(want) {
                return Err(self.err(&format!("expected '{}'", lit)));
            }
        }
        Ok(value)
    }
    fn parse_flat_object(&mut self) -> Result<Vec<(String, Value)>, String> {
        let mut entries: Vec<(String, Value)> = Vec::new();
        self.expect('{')?;
        self.skip_ws();
        if self.peek() == Some('}') {
            self.bump();
        } else {
            loop {
                let key = self.parse_string()?;
                self.expect(':')?;
                let value = self.parse_value()?;
                if entries.iter().any(|(k, _)| *k == key) {
                    return Err(self.err(&format!("duplicate key '{}'", key)));
                }
                entries.push((key, value));
                self.skip_ws();
                match self.bump() {
                    Some(',') => continue,
                    Some('}') => break,
                    _ => return Err(self.err("expected ',' or '}'")),
                }
            }
        }
        self.skip_ws();
        if self.pos != self.chars.len() {
            return Err(self.err("trailing characters after JSON object"));
        }
        Ok(entries)
    }
}

/// Levenshtein edit distance, for "did you mean ...?" typo suggestions.
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur: Vec<usize> = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Closest known parameter name if `key` looks like a typo of one
/// (small edit distance, or one name is a prefix of the other).
fn closest_known_key<'a>(key: &str, known: &[&'a str]) -> Option<&'a str> {
    let mut best: Option<(usize, &str)> = None;
    for candidate in known {
        let dist = edit_distance(key, candidate);
        let prefix = candidate.starts_with(key) || key.starts_with(candidate);
        if (dist <= 3 || prefix) && best.is_none_or(|(bd, _)| dist < bd) {
            best = Some((dist, candidate));
        }
    }
    best.map(|(_, candidate)| candidate)
}

fn params_from_entries(entries: &[(String, Value)]) -> Result<Params, Vec<String>> {
    let mut p = Params::default();
    let mut errors: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();

    let num = |key: &str, slot: &mut f64, seen: &mut Vec<String>, errors: &mut Vec<String>| {
        if let Some((_, v)) = entries.iter().find(|(k, _)| k == key) {
            seen.push(key.to_string());
            match v {
                Value::Num(n) => *slot = *n,
                _ => errors.push(format!("parameter '{}' must be a number", key)),
            }
        }
    };
    num("inner_length", &mut p.inner_length, &mut seen, &mut errors);
    num("inner_width", &mut p.inner_width, &mut seen, &mut errors);
    num("inner_height", &mut p.inner_height, &mut seen, &mut errors);
    num(
        "wall_thickness",
        &mut p.wall_thickness,
        &mut seen,
        &mut errors,
    );
    num(
        "corner_radius",
        &mut p.corner_radius,
        &mut seen,
        &mut errors,
    );
    num(
        "screw_hole_diameter",
        &mut p.screw_hole_diameter,
        &mut seen,
        &mut errors,
    );
    num(
        "screw_post_inset",
        &mut p.screw_post_inset,
        &mut seen,
        &mut errors,
    );
    num("cable_width", &mut p.cable_width, &mut seen, &mut errors);
    num("cable_height", &mut p.cable_height, &mut seen, &mut errors);
    num(
        "cable_position",
        &mut p.cable_position,
        &mut seen,
        &mut errors,
    );

    let boolean = |key: &str, slot: &mut bool, seen: &mut Vec<String>, errors: &mut Vec<String>| {
        if let Some((_, v)) = entries.iter().find(|(k, _)| k == key) {
            seen.push(key.to_string());
            match v {
                Value::Bool(b) => *slot = *b,
                _ => errors.push(format!("parameter '{}' must be true or false", key)),
            }
        }
    };
    boolean("vent_enabled", &mut p.vent_enabled, &mut seen, &mut errors);
    boolean(
        "cable_enabled",
        &mut p.cable_enabled,
        &mut seen,
        &mut errors,
    );

    if let Some((_, v)) = entries.iter().find(|(k, _)| k == "vent_slot_count") {
        seen.push("vent_slot_count".to_string());
        match v {
            // Integral values are accepted in either spelling (8 or 8.0;
            // the parser stores numbers as f64, so the two are the same
            // value); a non-integer such as 8.5 is a parameter error.
            Value::Num(n) if n.fract() == 0.0 && n.abs() < 1e9 => {
                p.vent_slot_count = *n as i64;
            }
            Value::Num(n) => errors.push(format!(
                "parameter 'vent_slot_count' = {} must be an integer (8 or 8.0 are accepted, 8.5 is not)",
                fmt_num(*n)
            )),
            _ => errors.push(
                "parameter 'vent_slot_count' must be an integer (8 or 8.0 are accepted)"
                    .to_string(),
            ),
        }
    }

    const KNOWN: [&str; 13] = [
        "inner_length",
        "inner_width",
        "inner_height",
        "wall_thickness",
        "corner_radius",
        "screw_hole_diameter",
        "screw_post_inset",
        "vent_enabled",
        "vent_slot_count",
        "cable_width",
        "cable_height",
        "cable_position",
        "cable_enabled",
    ];
    // Core dimensions have no safe default: a missing core key is a
    // parameter error (exit 2, no files), never a silently defaulted
    // enclosure of a different size. All other keys may default and are
    // echoed in the report's defaulted_params.
    const REQUIRED: [&str; 4] = [
        "inner_length",
        "inner_width",
        "inner_height",
        "wall_thickness",
    ];
    for key in KNOWN {
        if !seen.iter().any(|k| k == key) {
            if REQUIRED.contains(&key) {
                errors.push(format!(
                    "missing required parameter '{}': core dimensions (inner_length, inner_width, inner_height, wall_thickness) must be given explicitly and are never defaulted",
                    key
                ));
            } else {
                p.defaulted.push(key.to_string());
            }
        }
    }
    for (key, _) in entries {
        // Keys starting with '_' (e.g. _comment) are metadata and are
        // silently ignored. Any other unknown key is a parameter error
        // (exit 2, no files): it is almost always a typo, and ignoring it
        // would silently generate a different enclosure than requested.
        if !KNOWN.contains(&key.as_str()) && !key.starts_with('_') {
            match closest_known_key(key, &KNOWN) {
                Some(suggestion) => errors.push(format!(
                    "unknown parameter '{}': not a known parameter - did you mean '{}'? (check the spelling; only keys starting with '_' are ignored metadata)",
                    key, suggestion
                )),
                None => errors.push(format!(
                    "unknown parameter '{}': not a known parameter (check the spelling; known parameters are: {}; only keys starting with '_' are ignored metadata)",
                    key,
                    KNOWN.join(", ")
                )),
            }
        }
    }
    // Parameters for a disabled feature are ignored by the geometry, but
    // they still appear in the report's params echo, which misleads a
    // reader into thinking the feature is on. Warn (report `warnings`
    // plus a `warning:` line on stderr) instead of staying silent.
    // Only explicitly given keys warn: disabling a feature on its own,
    // with the feature keys left to their defaults, is not a mistake,
    // and vent_slot_count = 0 already agrees with vents being off.
    if !p.vent_enabled && p.vent_slot_count != 0 && seen.iter().any(|k| k == "vent_slot_count") {
        p.warnings.push(format!(
            "vent_enabled is false but vent_slot_count = {} was given: no vent slots will be generated and the count is ignored; set vent_slot_count to 0 or remove it",
            p.vent_slot_count
        ));
    }
    if !p.cable_enabled {
        let given: Vec<&str> = ["cable_width", "cable_height", "cable_position"]
            .into_iter()
            .filter(|key| seen.iter().any(|k| k == key))
            .collect();
        if !given.is_empty() {
            p.warnings.push(format!(
                "cable_enabled is false but {} {} given: no cable opening will be generated and {} ignored; remove {} or set cable_enabled to true",
                given.join(", "),
                if given.len() == 1 { "was" } else { "were" },
                if given.len() == 1 {
                    "it is"
                } else {
                    "they are"
                },
                if given.len() == 1 { "it" } else { "them" }
            ));
        }
    }
    if p.cable_position.is_nan() {
        p.cable_position = p.inner_length / 2.0;
    }
    if errors.is_empty() {
        Ok(p)
    } else {
        Err(errors)
    }
}

// ---------------------------------------------------------------------------
// 2D polygon helpers
// ---------------------------------------------------------------------------

fn signed_area(poly: &[Pt]) -> f64 {
    let mut a = 0.0;
    for i in 0..poly.len() {
        let p = poly[i];
        let q = poly[(i + 1) % poly.len()];
        a += p.x * q.y - q.x * p.y;
    }
    a / 2.0
}

fn ensure_ccw(poly: &[Pt]) -> Vec<Pt> {
    if signed_area(poly) < 0.0 {
        poly.iter().rev().copied().collect()
    } else {
        poly.to_vec()
    }
}

fn ensure_cw(poly: &[Pt]) -> Vec<Pt> {
    if signed_area(poly) > 0.0 {
        poly.iter().rev().copied().collect()
    } else {
        poly.to_vec()
    }
}

fn dedup_consecutive(poly: Vec<Pt>) -> Vec<Pt> {
    let mut out: Vec<Pt> = Vec::new();
    for p in poly {
        if out.last().is_none_or(|q: &Pt| q.dist(p) > 1e-12) {
            out.push(p);
        }
    }
    while out.len() > 1 && out.first().unwrap().dist(*out.last().unwrap()) <= 1e-12 {
        out.pop();
    }
    out
}

/// CCW rounded rectangle. First point is (x0+r, y0), second (x1-r, y0)
/// (or the four corners CCW when r == 0). The cable-slot wall construction
/// relies on this ordering.
fn rounded_rect(x0: f64, y0: f64, x1: f64, y1: f64, r: f64) -> Vec<Pt> {
    if r <= 1e-9 {
        return vec![
            Pt::new(x0, y0),
            Pt::new(x1, y0),
            Pt::new(x1, y1),
            Pt::new(x0, y1),
        ];
    }
    let seg = ((r * 2.0).ceil() as usize).clamp(6, 24);
    let mut pts: Vec<Pt> = Vec::new();
    pts.push(Pt::new(x0 + r, y0));
    pts.push(Pt::new(x1 - r, y0));
    // corner arcs: SE, NE, NW, SW (CCW)
    let corners = [
        (x1 - r, y0 + r, -std::f64::consts::FRAC_PI_2),
        (x1 - r, y1 - r, 0.0),
        (x0 + r, y1 - r, std::f64::consts::FRAC_PI_2),
        (x0 + r, y0 + r, std::f64::consts::PI),
    ];
    for (ci, (cx, cy, a0)) in corners.iter().enumerate() {
        for i in 1..=seg {
            if ci == 3 && i == seg {
                break; // back at the start point
            }
            let a = a0 + std::f64::consts::FRAC_PI_2 * (i as f64) / (seg as f64);
            pts.push(Pt::new(cx + r * a.cos(), cy + r * a.sin()));
        }
        // straight-edge end point before the next arc
        match ci {
            0 => pts.push(Pt::new(x1, y1 - r)),
            1 => pts.push(Pt::new(x0 + r, y1)),
            2 => pts.push(Pt::new(x0, y0 + r)),
            _ => {}
        }
    }
    dedup_consecutive(pts)
}

fn circle_pts(center: Pt, radius: f64, seg: usize) -> Vec<Pt> {
    (0..seg)
        .map(|i| {
            let a = 2.0 * std::f64::consts::PI * (i as f64) / (seg as f64);
            Pt::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect()
}

/// CCW stadium (slot) centred at `center`, long axis along x.
fn stadium_pts(center: Pt, length: f64, width: f64) -> Vec<Pt> {
    let r = width / 2.0;
    let half_straight = (length / 2.0 - r).max(0.0);
    let seg = 12usize;
    let mut pts: Vec<Pt> = Vec::new();
    pts.push(Pt::new(center.x - half_straight, center.y - r));
    pts.push(Pt::new(center.x + half_straight, center.y - r));
    for i in 1..=seg {
        let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * (i as f64) / (seg as f64);
        pts.push(Pt::new(
            center.x + half_straight + r * a.cos(),
            center.y + r * a.sin(),
        ));
    }
    pts.push(Pt::new(center.x - half_straight, center.y + r));
    for i in 1..seg {
        let a = std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * (i as f64) / (seg as f64);
        pts.push(Pt::new(
            center.x - half_straight + r * a.cos(),
            center.y + r * a.sin(),
        ));
    }
    dedup_consecutive(pts)
}

/// Signed distance to a rounded rectangle (negative inside). Exact distance
/// to the boundary, so a disk of radius R around p lies inside the rounded
/// rectangle iff sdf(p) <= -R.
fn rounded_rect_sdf(p: Pt, center: Pt, half: Pt, r: f64) -> f64 {
    let qx = (p.x - center.x).abs() - (half.x - r);
    let qy = (p.y - center.y).abs() - (half.y - r);
    let ax = qx.max(0.0);
    let ay = qy.max(0.0);
    (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - r
}

fn point_in_polygon(p: Pt, poly: &[Pt]) -> bool {
    // even-odd ray cast; boundary points are treated as outside here
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if p.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

fn dist_point_segment(p: Pt, a: Pt, b: Pt) -> f64 {
    let ab = b.sub(a);
    let denom = ab.dot(ab);
    let t = if denom <= 0.0 {
        0.0
    } else {
        (p.sub(a).dot(ab) / denom).clamp(0.0, 1.0)
    };
    p.dist(Pt::new(a.x + ab.x * t, a.y + ab.y * t))
}

fn orient(a: Pt, b: Pt, c: Pt) -> f64 {
    b.sub(a).cross(c.sub(a))
}

fn point_on_segment(p: Pt, a: Pt, b: Pt) -> bool {
    orient(a, b, p).abs() <= 1e-10
        && p.x >= a.x.min(b.x) - 1e-10
        && p.x <= a.x.max(b.x) + 1e-10
        && p.y >= a.y.min(b.y) - 1e-10
        && p.y <= a.y.max(b.y) + 1e-10
}

/// True if segments ab and cd cross or touch (including collinear overlap).
fn segments_touch(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let o1 = orient(a, b, c);
    let o2 = orient(a, b, d);
    let o3 = orient(c, d, a);
    let o4 = orient(c, d, b);
    let eps = 1e-10;
    if ((o1 > eps && o2 < -eps) || (o1 < -eps && o2 > eps))
        && ((o3 > eps && o4 < -eps) || (o3 < -eps && o4 > eps))
    {
        return true;
    }
    (o1.abs() <= eps && point_on_segment(c, a, b))
        || (o2.abs() <= eps && point_on_segment(d, a, b))
        || (o3.abs() <= eps && point_on_segment(a, c, d))
        || (o4.abs() <= eps && point_on_segment(b, c, d))
}

// ---------------------------------------------------------------------------
// Ear-clipping triangulation of a CCW polygon with CW holes.
// Holes are bridged into the outer loop one at a time (shortest visible
// bridge), then the merged simple polygon is ear-clipped. O(n^3) worst
// case; n stays below ~600 for every layer this tool builds.
// ---------------------------------------------------------------------------

fn bridge_visible(h: Pt, p: Pt, merged: &[Pt], hole: &[Pt], other_holes: &[Vec<Pt>]) -> bool {
    let check_loop = |poly: &[Pt], endpoint: Pt| -> bool {
        let n = poly.len();
        for i in 0..n {
            let c = poly[i];
            let d = poly[(i + 1) % n];
            if c.dist(endpoint) <= 1e-12 || d.dist(endpoint) <= 1e-12 {
                // edge incident to the bridge endpoint: only reject if the
                // bridge overlaps it (other endpoint lies on the bridge)
                let other = if c.dist(endpoint) <= 1e-12 { d } else { c };
                if other.dist(endpoint) > 1e-12 && point_on_segment(other, h, p) {
                    return false;
                }
                continue;
            }
            if segments_touch(h, p, c, d) {
                return false;
            }
        }
        true
    };
    if !check_loop(merged, p) || !check_loop(hole, h) {
        return false;
    }
    for other in other_holes {
        let n = other.len();
        for i in 0..n {
            if segments_touch(h, p, other[i], other[(i + 1) % n]) {
                return false;
            }
        }
    }
    true
}

/// Simplify a loop by removing collinear vertices, recording the removed
/// chain points for every simplified edge so they can be fanned back in
/// after triangulation (demo triangulateFace / simplifyBoundary approach).
/// This guarantees every original boundary sub-edge appears in the face
/// triangulation and can pair exactly with the adjacent wall band.
fn simplify_boundary(loop_in: &[Pt]) -> (Vec<Pt>, Vec<BoundaryChain>) {
    let pts = loop_in;
    let mut idx: Vec<usize> = (0..pts.len()).collect();
    loop {
        if idx.len() <= 3 {
            break;
        }
        let n = idx.len();
        let mut removed = false;
        for i in 0..n {
            let a = pts[idx[(i + n - 1) % n]];
            let b = pts[idx[i]];
            let c = pts[idx[(i + 1) % n]];
            let cross = b.sub(a).cross(c.sub(b));
            let dot = b.sub(a).dot(c.sub(b));
            if cross.abs() <= 1e-9 && dot > 0.0 {
                idx.remove(i);
                removed = true;
                break;
            }
        }
        if !removed {
            break;
        }
    }
    let simple: Vec<Pt> = idx.iter().map(|&i| pts[i]).collect();
    let mut chains: Vec<BoundaryChain> = Vec::new();
    for i in 0..idx.len() {
        let i0 = idx[i];
        let i1 = idx[(i + 1) % idx.len()];
        let mut mid: Vec<Pt> = Vec::new();
        let mut j = (i0 + 1) % pts.len();
        while j != i1 {
            mid.push(pts[j]);
            j = (j + 1) % pts.len();
        }
        if !mid.is_empty() {
            chains.push((pts[i0], pts[i1], mid));
        }
    }
    (simple, chains)
}

fn pt_key(p: Pt) -> (i64, i64) {
    ((p.x * 1e6).round() as i64, (p.y * 1e6).round() as i64)
}

fn point_on_segment_interior(p: Pt, a: Pt, b: Pt) -> bool {
    if orient(a, b, p).abs() > 1e-9 {
        return false;
    }
    p.sub(a).dot(p.sub(b)) < -1e-9
}

/// Strict ear clipping (demo earClip): an ear is rejected when another
/// vertex lies strictly inside it or on its diagonal, so no T-junction or
/// duplicated directed edge can be produced. No vertex is ever dropped.
fn earclip_strict(poly: &[Pt]) -> Result<Vec<[Pt; 3]>, String> {
    let mut idx: Vec<usize> = (0..poly.len()).collect();
    let mut tris: Vec<[Pt; 3]> = Vec::new();
    let mut guard = 0usize;
    while idx.len() > 3 {
        guard += 1;
        if guard > poly.len() * poly.len() + 16 {
            return Err("internal error: ear clipping did not converge".to_string());
        }
        let n = idx.len();
        let mut clipped = false;
        for i in 0..n {
            let a = poly[idx[(i + n - 1) % n]];
            let b = poly[idx[i]];
            let c = poly[idx[(i + 1) % n]];
            if orient(a, b, c) <= 1e-10 {
                continue; // reflex or collinear
            }
            let mut blocked = false;
            for (j, &pj) in idx.iter().enumerate() {
                if j == i || j == (i + n - 1) % n || j == (i + 1) % n {
                    continue;
                }
                let q = poly[pj];
                if q.dist(a) <= 1e-9 || q.dist(b) <= 1e-9 || q.dist(c) <= 1e-9 {
                    continue; // duplicated bridge vertex
                }
                if orient(a, b, q) > 1e-10 && orient(b, c, q) > 1e-10 && orient(c, a, q) > 1e-10 {
                    blocked = true;
                    break;
                }
                if point_on_segment_interior(q, a, c) {
                    blocked = true;
                    break;
                }
            }
            if !blocked {
                tris.push([a, b, c]);
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            return Err("internal error: no ear found during triangulation".to_string());
        }
    }
    let (a, b, c) = (poly[idx[0]], poly[idx[1]], poly[idx[2]]);
    if orient(a, b, c) <= 1e-10 {
        return Err("internal error: degenerate final triangle".to_string());
    }
    tris.push([a, b, c]);
    Ok(tris)
}

/// Fan-split triangles whose edge is a simplified boundary edge, reinserting
/// the original collinear chain points (demo fanSplitBoundary).
fn fan_split_boundary(tris: Vec<[Pt; 3]>, chains: &[(Pt, Pt, Vec<Pt>)]) -> Vec<[Pt; 3]> {
    if chains.is_empty() {
        return tris;
    }
    let mut map: HashMap<EdgeKey, BoundaryChain> = HashMap::new();
    for (from, to, mid) in chains {
        let (k1, k2) = (pt_key(*from), pt_key(*to));
        let key = if k1 < k2 { (k1, k2) } else { (k2, k1) };
        map.insert(key, (*from, *to, mid.clone()));
    }
    let mut out = tris;
    let mut guard = 0usize;
    loop {
        guard += 1;
        if guard > 10000 {
            break;
        }
        let mut did_any = false;
        'outer: for i in 0..out.len() {
            let t = out[i];
            for e in 0..3 {
                let u = t[e];
                let v = t[(e + 1) % 3];
                let w = t[(e + 2) % 3];
                let (k1, k2) = (pt_key(u), pt_key(v));
                let key = if k1 < k2 { (k1, k2) } else { (k2, k1) };
                if let Some((from, _, mid)) = map.get(&key) {
                    let mut chain: Vec<Pt> = vec![u];
                    if pt_key(*from) == k1 {
                        chain.extend_from_slice(mid);
                    } else {
                        chain.extend(mid.iter().rev().copied());
                    }
                    chain.push(v);
                    let pieces: Vec<[Pt; 3]> = chain.windows(2).map(|s| [s[0], s[1], w]).collect();
                    out.splice(i..=i, pieces);
                    did_any = true;
                    break 'outer;
                }
            }
        }
        if !did_any {
            break;
        }
    }
    out
}

/// A face triangulation is accepted only if it tiles the region (area) and
/// preserves every boundary sub-edge exactly once in the boundary direction,
/// with every interior/bridge edge appearing once in each direction and no
/// directed edge repeated. This is what makes the stitched shell watertight
/// under undirected edge counting (tools/validate_stl.py): a hole-bridge
/// slit contributes one directed edge each way, i.e. undirected count 2.
fn face_triangulation_ok(tris: &[[Pt; 3]], outer_ccw: &[Pt], holes_cw: &[Vec<Pt>]) -> bool {
    let expected =
        signed_area(outer_ccw).abs() - holes_cw.iter().map(|h| signed_area(h).abs()).sum::<f64>();
    if expected <= 0.0 {
        return false;
    }
    let total: f64 = tris
        .iter()
        .map(|t| t[1].sub(t[0]).cross(t[2].sub(t[0])) / 2.0)
        .sum();
    if (total - expected).abs() > 1e-6 * expected {
        return false;
    }
    let mut boundary: std::collections::HashSet<((i64, i64), (i64, i64))> =
        std::collections::HashSet::new();
    let mut add_loop = |lp: &[Pt]| {
        for i in 0..lp.len() {
            boundary.insert((pt_key(lp[i]), pt_key(lp[(i + 1) % lp.len()])));
        }
    };
    add_loop(outer_ccw);
    for h in holes_cw {
        add_loop(h);
    }
    let mut directed: HashMap<EdgeKey, i64> = HashMap::new();
    for t in tris {
        if orient(t[0], t[1], t[2]) <= 1e-12 {
            return false;
        }
        for i in 0..3 {
            let e = (pt_key(t[i]), pt_key(t[(i + 1) % 3]));
            *directed.entry(e).or_insert(0) += 1;
        }
    }
    if directed.values().any(|&n| n != 1) {
        return false;
    }
    for e in &boundary {
        if directed.get(e).copied().unwrap_or(0) != 1 || directed.contains_key(&(e.1, e.0)) {
            return false;
        }
    }
    for e in directed.keys() {
        if !boundary.contains(e) && !directed.contains_key(&(e.1, e.0)) {
            return false;
        }
    }
    true
}

/// Relaxed ear clipping fallback: ears whose diagonal passes through
/// another vertex are allowed in a second pass. The result is only ever
/// accepted if face_triangulation_ok verifies exact boundary preservation
/// and directed-edge pairing, so a T-junction produced here is discarded.
fn earclip_relaxed(poly: &[Pt]) -> Result<Vec<[Pt; 3]>, String> {
    let mut idx: Vec<usize> = (0..poly.len()).collect();
    let mut tris: Vec<[Pt; 3]> = Vec::new();
    let mut guard = 0usize;
    while idx.len() > 3 {
        guard += 1;
        if guard > poly.len() * poly.len() + 16 {
            return Err("internal error: ear clipping did not converge".to_string());
        }
        let n = idx.len();
        let mut clipped = false;
        for strict in [true, false] {
            if clipped {
                break;
            }
            for i in 0..n {
                let a = poly[idx[(i + n - 1) % n]];
                let b = poly[idx[i]];
                let c = poly[idx[(i + 1) % n]];
                if orient(a, b, c) <= 1e-10 {
                    continue;
                }
                let mut blocked = false;
                for (j, &pj) in idx.iter().enumerate() {
                    if j == i || j == (i + n - 1) % n || j == (i + 1) % n {
                        continue;
                    }
                    let q = poly[pj];
                    if q.dist(a) <= 1e-9 || q.dist(b) <= 1e-9 || q.dist(c) <= 1e-9 {
                        continue;
                    }
                    if orient(a, b, q) > 1e-10 && orient(b, c, q) > 1e-10 && orient(c, a, q) > 1e-10
                    {
                        blocked = true;
                        break;
                    }
                    if strict && point_on_segment_interior(q, a, c) {
                        blocked = true;
                        break;
                    }
                }
                if !blocked {
                    tris.push([a, b, c]);
                    idx.remove(i);
                    clipped = true;
                    break;
                }
            }
        }
        if !clipped {
            return Err("internal error: no ear found during triangulation".to_string());
        }
    }
    let (a, b, c) = (poly[idx[0]], poly[idx[1]], poly[idx[2]]);
    if orient(a, b, c) <= 1e-10 {
        return Err("internal error: degenerate final triangle".to_string());
    }
    tris.push([a, b, c]);
    Ok(tris)
}

/// One bridging + ear-clipping attempt. `hole_order` permutes the order in
/// which holes are bridged; `bridge_rank` picks the rank-th shortest
/// visible bridge for each hole instead of the shortest. Different
/// attempts produce different slit polygons, which unsticks strict ear
/// clipping on faces with many holes (e.g. a lid ceiling carrying four
/// separated lip bars plus vent and screw holes).
fn triangulate_face_attempt(
    outer_s: &[Pt],
    holes_s: &[Vec<Pt>],
    chains: &[(Pt, Pt, Vec<Pt>)],
    hole_order: &[usize],
    bridge_rank: usize,
    relaxed: bool,
) -> Result<Vec<[Pt; 3]>, String> {
    let mut merged: Vec<Pt> = outer_s.to_vec();
    for (pos, &hole_idx) in hole_order.iter().enumerate() {
        let hole = &holes_s[hole_idx];
        let remaining: Vec<Vec<Pt>> = hole_order[pos + 1..]
            .iter()
            .map(|&i| holes_s[i].clone())
            .collect();
        // Candidate bridges sorted by distance (demo order), with a
        // deterministic tie-break on hole/merged vertex indices.
        let mut cands: Vec<(f64, usize, usize)> = Vec::new();
        for (hi, h) in hole.iter().enumerate() {
            for (vi, v) in merged.iter().enumerate() {
                cands.push((h.dist(*v), hi, vi));
            }
        }
        cands.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let mut visible: Vec<(usize, usize)> = Vec::new();
        for (_, hi, vi) in cands {
            if visible.len() > bridge_rank {
                break;
            }
            let h = hole[hi];
            let v = merged[vi];
            let mid = Pt::new((h.x + v.x) / 2.0, (h.y + v.y) / 2.0);
            if !point_in_polygon(mid, outer_s) {
                continue;
            }
            if holes_s.iter().any(|hh| point_in_polygon(mid, hh)) {
                continue;
            }
            if !bridge_visible(h, v, &merged, hole, &remaining) {
                continue;
            }
            visible.push((hi, vi));
        }
        let (hi, vi) = visible
            .get(bridge_rank)
            .or_else(|| visible.last())
            .copied()
            .ok_or_else(|| {
                "internal error: could not bridge a hole into the outer polygon".to_string()
            })?;
        let h = hole[hi];
        let v = merged[vi];
        let mut next: Vec<Pt> = Vec::with_capacity(merged.len() + hole.len() + 2);
        next.extend_from_slice(&merged[..=vi]);
        for k in 0..hole.len() {
            next.push(hole[(hi + k) % hole.len()]);
        }
        next.push(h);
        next.push(v);
        next.extend_from_slice(&merged[vi + 1..]);
        merged = next;
    }
    let tris = if relaxed {
        earclip_relaxed(&merged)?
    } else {
        earclip_strict(&merged)?
    };
    Ok(fan_split_boundary(tris, chains))
}

/// Triangulate a planar face: CCW outer loop with disjoint holes (any
/// winding on input). Holes are bridged into the outer loop (shortest
/// visible bridge first, demo triangulateFace) and the merged polygon is
/// strict-ear-clipped; collinear boundary points are simplified away first
/// and fanned back in, so every original boundary sub-edge is preserved
/// for exact pairing with adjacent wall bands. If an attempt stalls or
/// fails verification, further deterministic attempts (different hole
/// order / bridge choice / relaxed ear clipping) and finally the Delaunay
/// fallback are tried; every candidate must pass the same
/// boundary-preservation check before it is accepted.
fn triangulate_face(outer_in: &[Pt], holes_in: &[Vec<Pt>]) -> Result<Vec<[Pt; 3]>, String> {
    let outer = ensure_ccw(&dedup_consecutive(outer_in.to_vec()));
    let holes: Vec<Vec<Pt>> = holes_in
        .iter()
        .map(|h| ensure_cw(&dedup_consecutive(h.clone())))
        .collect();
    if outer.len() < 3 || holes.iter().any(|h| h.len() < 3) {
        return Err("internal error: degenerate face loop".to_string());
    }
    let (outer_s, mut chains) = simplify_boundary(&outer);
    let mut holes_s: Vec<Vec<Pt>> = Vec::new();
    for h in &holes {
        let (hs, hc) = simplify_boundary(h);
        holes_s.push(hs);
        chains.extend(hc);
    }

    let given: Vec<usize> = (0..holes_s.len()).collect();
    let reversed: Vec<usize> = given.iter().rev().copied().collect();
    let mut by_area = given.clone();
    by_area.sort_by(|&a, &b| {
        signed_area(&holes_s[b])
            .abs()
            .total_cmp(&signed_area(&holes_s[a]).abs())
            .then(a.cmp(&b))
    });
    let attempts: Vec<(&[usize], usize, bool)> = vec![
        (&given, 0, false),
        (&reversed, 0, false),
        (&by_area, 0, false),
        (&given, 1, false),
        (&given, 2, false),
        (&given, 0, true),
        (&reversed, 0, true),
        (&by_area, 1, true),
    ];
    let mut last_err = "internal error: face triangulation failed".to_string();
    for (order, rank, relaxed) in attempts {
        match triangulate_face_attempt(&outer_s, &holes_s, &chains, order, rank, relaxed) {
            Ok(tris) if face_triangulation_ok(&tris, &outer, &holes) => return Ok(tris),
            Ok(_) => {
                last_err =
                    "internal error: face triangulation failed boundary verification".to_string();
            }
            Err(e) => last_err = e,
        }
        if holes_s.is_empty() {
            break;
        }
    }
    if !holes_s.is_empty() {
        if let Ok(tris) = triangulate_delaunay(&outer_s, &holes_s) {
            let tris = fan_split_boundary(tris, &chains);
            if face_triangulation_ok(&tris, &outer, &holes) {
                return Ok(tris);
            }
        }
    }
    Err(last_err)
}

/// In-circle determinant: positive iff d lies inside the circumcircle of
/// the CCW triangle a,b,c.
fn incircle_det(a: Pt, b: Pt, c: Pt, d: Pt) -> (f64, f64) {
    let ad = a.sub(d);
    let bd = b.sub(d);
    let cd = c.sub(d);
    let t1 = ad.dot(ad) * (bd.x * cd.y - cd.x * bd.y);
    let t2 = bd.dot(bd) * (ad.x * cd.y - cd.x * ad.y);
    let t3 = cd.dot(cd) * (ad.x * bd.y - bd.x * ad.y);
    (t1 - t2 + t3, t1.abs() + t2.abs() + t3.abs())
}

/// Delaunay triangulation (Bowyer-Watson) of the outer+holes vertex set,
/// keeping triangles whose centroid lies in the material. Every hole this
/// tool builds is convex and the outer loop is convex, so hole boundary
/// edges are Delaunay edges and the kept triangles tile the material
/// exactly; the caller verifies total area before accepting the result.
/// Used as a fallback when ear clipping stalls on a bridged polygon.
fn triangulate_delaunay(outer: &[Pt], holes: &[Vec<Pt>]) -> Result<Vec<[Pt; 3]>, String> {
    let mut pts: Vec<Pt> = outer.to_vec();
    for h in holes {
        pts.extend_from_slice(h);
    }
    let n = pts.len();
    let (mut lo, mut hi) = (pts[0], pts[0]);
    for p in &pts {
        lo.x = lo.x.min(p.x);
        lo.y = lo.y.min(p.y);
        hi.x = hi.x.max(p.x);
        hi.y = hi.y.max(p.y);
    }
    let span = (hi.x - lo.x).max(hi.y - lo.y).max(1.0);
    let c = Pt::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
    let r = span * 20.0;
    pts.push(Pt::new(c.x - r, c.y - r * 0.5));
    pts.push(Pt::new(c.x + r, c.y - r * 0.5));
    pts.push(Pt::new(c.x, c.y + r));
    let mut tris: Vec<[usize; 3]> = vec![[n, n + 1, n + 2]];

    for pi in 0..n {
        let p = pts[pi];
        let mut bad: Vec<usize> = Vec::new();
        for (ti, t) in tris.iter().enumerate() {
            let (det, scale) = incircle_det(pts[t[0]], pts[t[1]], pts[t[2]], p);
            if det > 1e-10 * (scale + 1.0) {
                bad.push(ti);
            }
        }
        if bad.is_empty() {
            continue;
        }
        // Cavity boundary: directed edges of bad triangles whose reverse
        // edge is not also in a bad triangle.
        let mut boundary: Vec<(usize, usize)> = Vec::new();
        for &ti in &bad {
            let t = tris[ti];
            for i in 0..3 {
                let e = (t[i], t[(i + 1) % 3]);
                let shared = bad.iter().any(|&tj| {
                    let u = tris[tj];
                    (0..3).any(|k| u[k] == e.1 && u[(k + 1) % 3] == e.0)
                });
                if !shared {
                    boundary.push(e);
                }
            }
        }
        let bad_set: Vec<usize> = bad.clone();
        tris = tris
            .into_iter()
            .enumerate()
            .filter(|(ti, _)| !bad_set.contains(ti))
            .map(|(_, t)| t)
            .collect();
        for (a, b) in boundary {
            let area2 = pts[b].sub(pts[a]).cross(p.sub(pts[a]));
            if area2 > 1e-12 {
                tris.push([a, b, pi]);
            } else if area2 < -1e-12 {
                tris.push([b, a, pi]);
            }
        }
    }

    let mut out: Vec<[Pt; 3]> = Vec::new();
    for t in tris {
        if t.iter().any(|&i| i >= n) {
            continue;
        }
        let tri = [pts[t[0]], pts[t[1]], pts[t[2]]];
        let centroid = Pt::new(
            (tri[0].x + tri[1].x + tri[2].x) / 3.0,
            (tri[0].y + tri[1].y + tri[2].y) / 3.0,
        );
        if !point_in_polygon(centroid, outer) {
            continue;
        }
        if holes.iter().any(|h| point_in_polygon(centroid, h)) {
            continue;
        }
        let area2 = tri[1].sub(tri[0]).cross(tri[2].sub(tri[0]));
        if area2 > 1e-12 {
            out.push(tri);
        } else if area2 < -1e-12 {
            out.push([tri[0], tri[2], tri[1]]);
        }
    }
    if out.is_empty() {
        return Err("internal error: Delaunay fallback produced no triangles".to_string());
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Triangle mesh: one closed, consistently oriented manifold shell per part,
// built by directly stitching boundary faces (outer/inner walls, rim, floor,
// posts, lip, plate) along shared loops. No coincident contact faces and no
// multi-component union is left for a slicer to resolve.
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Mesh {
    tris: Vec<[V3; 3]>,
    /// Analytic volume of the same solid (polygon areas x heights).
    expected_volume: f64,
    /// Genus of the shell (through-holes): Euler chi = 2 - 2 * genus.
    genus: usize,
}

struct ShellStats {
    vertices: usize,
    edges: usize,
    boundary_edges: usize,
    non_manifold_edges: usize,
    directed_duplicates: usize,
    components: usize,
    euler: i64,
}

impl Mesh {
    fn tri(&mut self, a: V3, b: V3, c: V3) {
        self.tris.push([a, b, c]);
    }

    fn quad(&mut self, a: V3, b: V3, c: V3, d: V3) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }

    /// Planar face at height z: CCW outer loop with holes. `up` gives a +z
    /// normal, otherwise -z. Boundary sub-edges are preserved exactly.
    fn face(&mut self, outer: &[Pt], holes: &[Vec<Pt>], z: f64, up: bool) -> Result<(), String> {
        let tris = triangulate_face(outer, holes)?;
        for t in &tris {
            let a = V3::new(t[0].x, t[0].y, z);
            let b = V3::new(t[1].x, t[1].y, z);
            let c = V3::new(t[2].x, t[2].y, z);
            if up {
                self.tri(a, b, c);
            } else {
                self.tri(a, c, b);
            }
        }
        Ok(())
    }

    /// Fan disk over a convex CCW loop (base bottom, blind-hole bottoms).
    fn fan_disk(&mut self, center: Pt, loop_ccw: &[Pt], z: f64, up: bool) {
        let c = V3::new(center.x, center.y, z);
        let n = loop_ccw.len();
        for i in 0..n {
            let a = loop_ccw[i];
            let b = loop_ccw[(i + 1) % n];
            let a3 = V3::new(a.x, a.y, z);
            let b3 = V3::new(b.x, b.y, z);
            if up {
                self.tri(c, a3, b3);
            } else {
                self.tri(c, b3, a3);
            }
        }
    }

    /// Vertical wall band over a loop traversed as given: for a CCW loop the
    /// normal points outward, for a CW loop toward the enclosed void (lip
    /// inner wall). `skip` optionally omits one segment (cable opening).
    fn prism_wall(&mut self, lp: &[Pt], z0: f64, z1: f64, skip: Option<usize>) {
        let n = lp.len();
        for i in 0..n {
            if skip == Some(i) {
                continue;
            }
            let a = lp[i];
            let b = lp[(i + 1) % n];
            self.quad(
                V3::new(a.x, a.y, z0),
                V3::new(b.x, b.y, z0),
                V3::new(b.x, b.y, z1),
                V3::new(a.x, a.y, z1),
            );
        }
    }

    /// Vertical wall band over a CCW loop with the normal pointing into the
    /// enclosed void (cavity wall, screw/vent hole walls).
    fn inner_wall(&mut self, lp: &[Pt], z0: f64, z1: f64, skip: Option<usize>) {
        let n = lp.len();
        for i in 0..n {
            if skip == Some(i) {
                continue;
            }
            let a = lp[i];
            let b = lp[(i + 1) % n];
            self.quad(
                V3::new(a.x, a.y, z0),
                V3::new(a.x, a.y, z1),
                V3::new(b.x, b.y, z1),
                V3::new(b.x, b.y, z0),
            );
        }
    }

    fn volume(&self) -> f64 {
        // divergence theorem: V = sum dot(a, cross(b, c)) / 6
        let mut v = 0.0;
        for t in &self.tris {
            v += t[0].dot(t[1].cross(t[2])) / 6.0;
        }
        v
    }

    fn bbox(&self) -> (V3, V3) {
        let mut lo = V3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut hi = V3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for t in &self.tris {
            for v in t {
                lo.x = lo.x.min(v.x);
                lo.y = lo.y.min(v.y);
                lo.z = lo.z.min(v.z);
                hi.x = hi.x.max(v.x);
                hi.y = hi.y.max(v.y);
                hi.z = hi.z.max(v.z);
            }
        }
        (lo, hi)
    }

    fn degenerate_count(&self) -> usize {
        self.tris
            .iter()
            .filter(|t| t[1].sub(t[0]).cross(t[2].sub(t[0])).len() <= 1e-12)
            .count()
    }

    /// Global single-shell statistics over the whole mesh (vertices keyed at
    /// the 6-decimal STL print precision, as in tools/validate_stl.py):
    /// boundary edges (undirected count 1), non-manifold edges (count >= 3),
    /// directed-edge duplicates (same direction twice = winding clash),
    /// edge-connected components, and Euler characteristic V - E + F.
    fn shell_stats(&self) -> ShellStats {
        fn key(v: V3) -> (i64, i64, i64) {
            (
                (v.x * 1e6).round() as i64,
                (v.y * 1e6).round() as i64,
                (v.z * 1e6).round() as i64,
            )
        }
        type Key = (i64, i64, i64);
        let mut directed: HashMap<(Key, Key), i64> = HashMap::new();
        let mut undirected: HashMap<(Key, Key), Vec<usize>> = HashMap::new();
        let mut vertices: std::collections::HashSet<Key> = std::collections::HashSet::new();
        for (ti, t) in self.tris.iter().enumerate() {
            for i in 0..3 {
                let a = key(t[i]);
                let b = key(t[(i + 1) % 3]);
                vertices.insert(a);
                *directed.entry((a, b)).or_insert(0) += 1;
                let e = if a < b { (a, b) } else { (b, a) };
                undirected.entry(e).or_default().push(ti);
            }
        }
        let boundary_edges = undirected.values().filter(|r| r.len() == 1).count();
        let non_manifold_edges = undirected.values().filter(|r| r.len() >= 3).count();
        let directed_duplicates = directed.values().filter(|&&n| n > 1).count();

        // Edge-connected components (union-find over shared undirected edges).
        let mut parent: Vec<usize> = (0..self.tris.len()).collect();
        fn find(parent: &mut [usize], mut x: usize) -> usize {
            while parent[x] != x {
                parent[x] = parent[parent[x]];
                x = parent[x];
            }
            x
        }
        for refs in undirected.values() {
            for &other in &refs[1..] {
                let ra = find(&mut parent, refs[0]);
                let rb = find(&mut parent, other);
                if ra != rb {
                    parent[ra] = rb;
                }
            }
        }
        let components = (0..self.tris.len())
            .filter(|&i| find(&mut parent, i) == i)
            .count();

        ShellStats {
            vertices: vertices.len(),
            edges: undirected.len(),
            boundary_edges,
            non_manifold_edges,
            directed_duplicates,
            components,
            euler: vertices.len() as i64 - undirected.len() as i64 + self.tris.len() as i64,
        }
    }
}

// ---------------------------------------------------------------------------
// Derived geometry + validation
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Check {
    name: String,
    pass: bool,
    detail: String,
}

struct Derived {
    outer_length: f64,
    outer_width: f64,
    inner_radius: f64,
    post_radius: f64,
    post_centers: [Pt; 4], // SW, SE, NE, NW in outer coordinates
    post_wall_clearance: f64,
    lip_height: f64,
    lip_wall: f64,
    lip_clearance: f64,
    lip_bars: Vec<(String, Vec<Pt>)>,
    vent_slot_length: f64,
    vent_slot_width: f64,
    vent_centers: Vec<Pt>,
    vent_screw_ligament: f64, // min material between vent slot and screw hole
    cable_x0: f64,
    cable_x1: f64,
    base_height: f64,
    lid_height: f64,
}

const LIP_WALL: f64 = 1.4;
const LIP_CLEARANCE: f64 = 0.3; // lip outer surface to cavity wall
const POST_NOTCH_CLEARANCE: f64 = 0.4; // lip notch radius = post radius + this
const VENT_SLOT_WIDTH: f64 = 3.0;
const VENT_PITCH: f64 = 5.0;
const CIRCLE_SEG: usize = 32;

/// The lid locating lip is a ring made of four bars (front/back/left/right).
/// Each bar end is trimmed by a notch arc around the nearest screw post, so
/// the lip never interferes with the posts however small the post-to-wall
/// gap is; with a large gap the bars meet and form a complete ring.
fn build_lip_bars(
    p: &Params,
    inner_radius: f64,
    post_radius: f64,
) -> Result<Vec<(String, Vec<Pt>)>, String> {
    let t = p.wall_thickness;
    let l = p.inner_length;
    let w = p.inner_width;
    let inset = p.screw_post_inset;
    let rn = post_radius + POST_NOTCH_CLEARANCE;
    let ro = (inner_radius - LIP_CLEARANCE).max(0.0);
    let x0 = t + LIP_CLEARANCE;
    let x1 = t + l - LIP_CLEARANCE;
    let y0 = t + LIP_CLEARANCE;
    let y1 = t + w - LIP_CLEARANCE;
    let lw = LIP_WALL;
    let posts = [
        Pt::new(t + inset, t + inset),
        Pt::new(t + l - inset, t + inset),
        Pt::new(t + l - inset, t + w - inset),
        Pt::new(t + inset, t + w - inset),
    ];

    // Left/right boundary x of the lip outer rounded rectangle at height y.
    let outer_left_x = |y: f64| -> f64 {
        if ro > 0.0 && y < y0 + ro {
            let dy = y - (y0 + ro);
            (x0 + ro) - (ro * ro - dy * dy).max(0.0).sqrt()
        } else if ro > 0.0 && y > y1 - ro {
            let dy = y - (y1 - ro);
            (x0 + ro) - (ro * ro - dy * dy).max(0.0).sqrt()
        } else {
            x0
        }
    };
    let outer_right_x = |y: f64| -> f64 {
        if ro > 0.0 && y < y0 + ro {
            let dy = y - (y0 + ro);
            (x1 - ro) + (ro * ro - dy * dy).max(0.0).sqrt()
        } else if ro > 0.0 && y > y1 - ro {
            let dy = y - (y1 - ro);
            (x1 - ro) + (ro * ro - dy * dy).max(0.0).sqrt()
        } else {
            x1
        }
    };
    let outer_bottom_y = |x: f64| -> f64 {
        if ro > 0.0 && x < x0 + ro {
            let dx = x - (x0 + ro);
            (y0 + ro) - (ro * ro - dx * dx).max(0.0).sqrt()
        } else if ro > 0.0 && x > x1 - ro {
            let dx = x - (x1 - ro);
            (y0 + ro) - (ro * ro - dx * dx).max(0.0).sqrt()
        } else {
            y0
        }
    };
    let outer_top_y = |x: f64| -> f64 {
        if ro > 0.0 && x < x0 + ro {
            let dx = x - (x0 + ro);
            (y1 - ro) + (ro * ro - dx * dx).max(0.0).sqrt()
        } else if ro > 0.0 && x > x1 - ro {
            let dx = x - (x1 - ro);
            (y1 - ro) + (ro * ro - dx * dx).max(0.0).sqrt()
        } else {
            y1
        }
    };
    // Notch circle boundary: x to the right / left of a post centre at y.
    let notch_right_x = |c: Pt, y: f64| -> f64 {
        let dy = y - c.y;
        if dy.abs() < rn {
            c.x + (rn * rn - dy * dy).sqrt()
        } else {
            f64::NEG_INFINITY
        }
    };
    let notch_left_x = |c: Pt, y: f64| -> f64 {
        let dy = y - c.y;
        if dy.abs() < rn {
            c.x - (rn * rn - dy * dy).sqrt()
        } else {
            f64::INFINITY
        }
    };
    let notch_top_y = |c: Pt, x: f64| -> f64 {
        let dx = x - c.x;
        if dx.abs() < rn {
            c.y + (rn * rn - dx * dx).sqrt()
        } else {
            f64::NEG_INFINITY
        }
    };
    let notch_bottom_y = |c: Pt, x: f64| -> f64 {
        let dx = x - c.x;
        if dx.abs() < rn {
            c.y - (rn * rn - dx * dx).sqrt()
        } else {
            f64::INFINITY
        }
    };

    // Chebyshev-clustered samples resolve the arc ends of each bar.
    let samples = |a: f64, b: f64| -> Vec<f64> {
        let n = 24usize;
        (0..=n)
            .map(|i| {
                let s = i as f64 / n as f64;
                a + (b - a) * (0.5 - 0.5 * (std::f64::consts::PI * s).cos())
            })
            .collect()
    };

    let mut bars: Vec<(String, Vec<Pt>)> = Vec::new();

    // Front (posts SW/SE) and back (NW/NE) bars.
    for (name, ya, yb, pl, pr) in [
        ("lip_front", y0, y0 + lw, posts[0], posts[1]),
        ("lip_back", y1 - lw, y1, posts[3], posts[2]),
    ] {
        let ys = samples(ya, yb);
        let mut left: Vec<Pt> = Vec::new();
        let mut right: Vec<Pt> = Vec::new();
        for &y in &ys {
            let xl = outer_left_x(y).max(notch_right_x(pl, y));
            let xr = outer_right_x(y).min(notch_left_x(pr, y));
            if xr - xl < 1.0 {
                return Err(format!(
                    "lid locating lip bar '{}' would vanish (length {:.2} mm): inner_length too small for the screw posts, reduce screw_post_inset or screw_hole_diameter",
                    name,
                    xr - xl
                ));
            }
            left.push(Pt::new(xl, y));
            right.push(Pt::new(xr, y));
        }
        let mut poly = left;
        poly.extend(right.iter().rev().copied());
        bars.push((name.to_string(), dedup_consecutive(poly)));
    }

    // Left (SW/NW) and right (SE/NE) bars, between the front/back bars.
    for (name, xa, xb, pf, pb) in [
        ("lip_left", x0, x0 + lw, posts[0], posts[3]),
        ("lip_right", x1 - lw, x1, posts[1], posts[2]),
    ] {
        let xs = samples(xa, xb);
        let mut bottom: Vec<Pt> = Vec::new();
        let mut top: Vec<Pt> = Vec::new();
        for &x in &xs {
            let yb = (y0 + lw).max(outer_bottom_y(x)).max(notch_top_y(pf, x));
            let yt = (y1 - lw).min(outer_top_y(x)).min(notch_bottom_y(pb, x));
            if yt - yb < 1.0 {
                return Err(format!(
                    "lid locating lip bar '{}' would vanish (length {:.2} mm): inner_width too small for the screw posts, reduce screw_post_inset or screw_hole_diameter",
                    name,
                    yt - yb
                ));
            }
            bottom.push(Pt::new(x, yb));
            top.push(Pt::new(x, yt));
        }
        let mut poly = bottom;
        poly.extend(top.iter().rev().copied());
        bars.push((name.to_string(), dedup_consecutive(poly)));
    }

    Ok(bars)
}

fn validate(p: &Params) -> Result<(Derived, Vec<Check>), Vec<String>> {
    let mut errors: Vec<String> = Vec::new();
    let mut checks: Vec<Check> = Vec::new();
    let range = |name: &str, value: f64, lo: f64, hi: f64, errors: &mut Vec<String>| {
        if !(value >= lo && value <= hi) {
            errors.push(format!(
                "parameter '{}' = {} is out of range [{}, {}] mm",
                name,
                fmt_num(value),
                fmt_num(lo),
                fmt_num(hi)
            ));
        }
    };
    range("inner_length", p.inner_length, 20.0, 300.0, &mut errors);
    range("inner_width", p.inner_width, 20.0, 300.0, &mut errors);
    range("inner_height", p.inner_height, 8.0, 300.0, &mut errors);
    range("wall_thickness", p.wall_thickness, 1.2, 6.0, &mut errors);
    range(
        "corner_radius",
        p.corner_radius,
        0.0,
        p.inner_length.min(p.inner_width) / 2.0,
        &mut errors,
    );
    // Acceptance spec: 0 < corner_radius < wall_thickness is invalid
    // because the inner corner radius (corner_radius - wall_thickness)
    // would be negative. corner_radius must be exactly 0 (sharp corner)
    // or at least the wall thickness.
    if p.corner_radius > 0.0 && p.corner_radius < p.wall_thickness {
        errors.push(format!(
            "parameter 'corner_radius' = {} mm is smaller than wall_thickness = {} mm: the inner corner radius (corner_radius - wall_thickness = {} mm) would be negative; use corner_radius = 0 for sharp corners or corner_radius >= {} mm",
            fmt_num(p.corner_radius),
            fmt_num(p.wall_thickness),
            fmt_num(p.corner_radius - p.wall_thickness),
            fmt_num(p.wall_thickness)
        ));
    }
    range(
        "screw_hole_diameter",
        p.screw_hole_diameter,
        1.5,
        6.0,
        &mut errors,
    );
    range(
        "screw_post_inset",
        p.screw_post_inset,
        0.1,
        p.inner_length.min(p.inner_width) / 2.0,
        &mut errors,
    );
    // Like the cable dimensions below, the slot count is only range
    // checked when the feature is enabled: with vents disabled the
    // count is ignored (and warned about in params_from_entries), so
    // an out-of-range count must not reject an otherwise valid box.
    if p.vent_enabled && !(0..=24).contains(&p.vent_slot_count) {
        errors.push(format!(
            "parameter 'vent_slot_count' = {} is out of range [0, 24]",
            p.vent_slot_count
        ));
    }
    if p.vent_enabled && p.vent_slot_count == 0 {
        errors.push(
            "vent_enabled is true but vent_slot_count is 0; set a count >= 1 or disable vents"
                .to_string(),
        );
    }
    if p.cable_enabled {
        range(
            "cable_width",
            p.cable_width,
            3.0,
            p.inner_length,
            &mut errors,
        );
        range(
            "cable_height",
            p.cable_height,
            2.0,
            p.inner_height,
            &mut errors,
        );
        range(
            "cable_position",
            p.cable_position,
            0.0,
            p.inner_length,
            &mut errors,
        );
    }
    if !errors.is_empty() {
        return Err(errors);
    }

    let t = p.wall_thickness;
    let l = p.inner_length;
    let w = p.inner_width;
    let h = p.inner_height;
    let outer_length = l + 2.0 * t;
    let outer_width = w + 2.0 * t;
    let inner_radius = (p.corner_radius - t).max(0.0);
    // Fixed acceptance-line definition: post outer radius = hole/2 + 1.2.
    let post_radius = p.screw_hole_diameter / 2.0 + 1.2;
    let inset = p.screw_post_inset;
    let post_centers = [
        Pt::new(t + inset, t + inset),
        Pt::new(t + l - inset, t + inset),
        Pt::new(t + l - inset, t + w - inset),
        Pt::new(t + inset, t + w - inset),
    ];

    let check = |name: &str,
                 pass: bool,
                 detail: String,
                 fail_msg: String,
                 errors: &mut Vec<String>,
                 checks: &mut Vec<Check>| {
        checks.push(Check {
            name: name.to_string(),
            pass,
            detail,
        });
        if !pass {
            errors.push(fail_msg);
        }
    };

    // Screw posts vs cavity walls (exact via rounded-rect SDF).
    let cavity_center = Pt::new(t + l / 2.0, t + w / 2.0);
    let cavity_half = Pt::new(l / 2.0, w / 2.0);
    let post_wall_clearance = post_centers
        .iter()
        .map(|c| -rounded_rect_sdf(*c, cavity_center, cavity_half, inner_radius) - post_radius)
        .fold(f64::INFINITY, f64::min);
    check(
        "screw_post_wall_clearance",
        post_wall_clearance >= 0.3 - 1e-9,
        format!(
            "post outer radius {:.3} mm (hole/2 + 1.2), min clearance to inner wall {:.3} mm (must be >= 0.3)",
            post_radius, post_wall_clearance
        ),
        format!(
            "screw posts are too close to the inner wall: post outer radius {:.3} mm (hole/2 + 1.2) needs screw_post_inset >= {:.3} mm at this corner_radius for 0.3 mm clearance (current inset {:.3} mm, clearance {:.3} mm)",
            post_radius,
            inset + (0.3 - post_wall_clearance),
            inset,
            post_wall_clearance
        ),
        &mut errors,
        &mut checks,
    );

    // Screw posts vs each other.
    let post_gap_x = (l - 2.0 * inset) - 2.0 * post_radius;
    let post_gap_y = (w - 2.0 * inset) - 2.0 * post_radius;
    check(
        "screw_post_spacing",
        post_gap_x >= 2.0 && post_gap_y >= 2.0,
        format!(
            "gap between post outer cylinders {:.3} mm (length) / {:.3} mm (width), must be >= 2",
            post_gap_x, post_gap_y
        ),
        format!(
            "screw posts are too close together (gap {:.3} / {:.3} mm, need >= 2): reduce screw_post_inset or screw_hole_diameter",
            post_gap_x, post_gap_y
        ),
        &mut errors,
        &mut checks,
    );

    // Screw holes in the lid plate vs the plate boundary.
    let lid_center = Pt::new(outer_length / 2.0, outer_width / 2.0);
    let lid_half = Pt::new(outer_length / 2.0, outer_width / 2.0);
    let hole_ligament = post_centers
        .iter()
        .map(|c| {
            -rounded_rect_sdf(*c, lid_center, lid_half, p.corner_radius)
                - p.screw_hole_diameter / 2.0
        })
        .fold(f64::INFINITY, f64::min);
    check(
        "lid_screw_hole_ligament",
        hole_ligament >= 0.8,
        format!(
            "min material from lid screw hole to plate edge {:.3} mm (must be >= 0.8)",
            hole_ligament
        ),
        format!(
            "lid screw holes break out of the lid plate edge (ligament {:.3} mm, need >= 0.8): reduce corner_radius or increase screw_post_inset",
            hole_ligament
        ),
        &mut errors,
        &mut checks,
    );

    // Cable opening in the front wall.
    let cable_center_x = t + p.cable_position;
    let cable_x0 = cable_center_x - p.cable_width / 2.0;
    let cable_x1 = cable_center_x + p.cable_width / 2.0;
    if p.cable_enabled {
        let margin = (p.corner_radius + 0.5).max(t + 1.0);
        let within = cable_x0 >= margin && cable_x1 <= outer_length - margin;
        check(
            "cable_opening_within_front_wall",
            within,
            format!(
                "opening x [{:.3}, {:.3}] mm, front-wall straight section [{:.3}, {:.3}] mm",
                cable_x0,
                cable_x1,
                margin,
                outer_length - margin
            ),
            format!(
                "cable opening x [{:.3}, {:.3}] mm exceeds the front-wall straight section [{:.3}, {:.3}] mm: reduce cable_width, move cable_position, or reduce corner_radius",
                cable_x0,
                cable_x1,
                margin,
                outer_length - margin
            ),
            &mut errors,
            &mut checks,
        );
        let lintel = h - p.cable_height;
        check(
            "cable_opening_lintel",
            lintel >= 1.5,
            format!(
                "opening height {:.3} mm from floor top, lintel above it {:.3} mm (must be >= 1.5)",
                p.cable_height, lintel
            ),
            format!(
                "cable_height {:.3} mm leaves only {:.3} mm of lintel under the lid (need >= 1.5): reduce cable_height or increase inner_height",
                p.cable_height, lintel
            ),
            &mut errors,
            &mut checks,
        );
    } else {
        checks.push(Check {
            name: "cable_opening_within_front_wall".to_string(),
            pass: true,
            detail: "cable opening disabled".to_string(),
        });
    }

    // Vent slots in the lid plate.
    let vent_slot_length = l * 0.55;
    let mut vent_centers: Vec<Pt> = Vec::new();
    let mut vent_screw_ligament = f64::INFINITY;
    if p.vent_enabled {
        let count = p.vent_slot_count as usize;
        let span = (count as f64 - 1.0) * VENT_PITCH + VENT_SLOT_WIDTH;
        let fits = span <= w - 8.0;
        check(
            "vent_slots_fit_lid",
            fits,
            format!(
                "{} slots {:.3} x {:.3} mm, pitch {:.3} mm, total span {:.3} mm (max {:.3})",
                count, vent_slot_length, VENT_SLOT_WIDTH, VENT_PITCH, span, w - 8.0
            ),
            format!(
                "vent slots do not fit: {} slots span {:.3} mm across the width, max {:.3} mm: reduce vent_slot_count or increase inner_width",
                count,
                span,
                w - 8.0
            ),
            &mut errors,
            &mut checks,
        );
        for i in 0..count {
            let y = t + w / 2.0 + (i as f64 - (count as f64 - 1.0) / 2.0) * VENT_PITCH;
            vent_centers.push(Pt::new(t + l / 2.0, y));
        }
        // Min material between any slot and any screw hole.
        let half_straight = (vent_slot_length / 2.0 - VENT_SLOT_WIDTH / 2.0).max(0.0);
        for c in &vent_centers {
            let a = Pt::new(c.x - half_straight, c.y);
            let b = Pt::new(c.x + half_straight, c.y);
            for hole in &post_centers {
                let lig = dist_point_segment(*hole, a, b)
                    - VENT_SLOT_WIDTH / 2.0
                    - p.screw_hole_diameter / 2.0;
                vent_screw_ligament = vent_screw_ligament.min(lig);
            }
        }
        check(
            "vent_slot_screw_hole_ligament",
            vent_screw_ligament >= 1.0,
            format!(
                "min material between vent slot and screw hole {:.3} mm (must be >= 1.0)",
                vent_screw_ligament
            ),
            format!(
                "vent slots press on the screw holes (ligament {:.3} mm, need >= 1.0): reduce vent_slot_count or screw_post_inset",
                vent_screw_ligament
            ),
            &mut errors,
            &mut checks,
        );
    } else {
        checks.push(Check {
            name: "vent_slots_fit_lid".to_string(),
            pass: true,
            detail: "vents disabled".to_string(),
        });
    }

    // Lid locating lip.
    let lip_height = (h * 0.25).clamp(2.0, 5.0);
    let lip_bars = match build_lip_bars(p, inner_radius, post_radius) {
        Ok(bars) => bars,
        Err(e) => {
            errors.push(e);
            Vec::new()
        }
    };
    if !lip_bars.is_empty() {
        // Lip vs posts: min distance from post centres to lip bar edges.
        let mut lip_post_gap = f64::INFINITY;
        for (_, bar) in &lip_bars {
            for i in 0..bar.len() {
                let a = bar[i];
                let b = bar[(i + 1) % bar.len()];
                for c in &post_centers {
                    lip_post_gap = lip_post_gap.min(dist_point_segment(*c, a, b) - post_radius);
                }
            }
        }
        check(
            "lid_lip_post_clearance",
            lip_post_gap >= 0.3,
            format!(
                "min clearance between locating lip and screw posts {:.3} mm (notch design {:.3})",
                lip_post_gap, POST_NOTCH_CLEARANCE
            ),
            format!(
                "lid locating lip interferes with the screw posts (clearance {:.3} mm)",
                lip_post_gap
            ),
            &mut errors,
            &mut checks,
        );
        // Lip vertices must lie inside the cavity (it fits into the base).
        let worst_sdf = lip_bars
            .iter()
            .flat_map(|(_, bar)| bar.iter())
            .map(|v| rounded_rect_sdf(*v, cavity_center, cavity_half, inner_radius))
            .fold(f64::NEG_INFINITY, f64::max);
        check(
            "lid_lip_fits_cavity",
            worst_sdf <= 1e-9,
            format!(
                "lip outer surface is {:.3} mm inside the cavity wall (design clearance)",
                LIP_CLEARANCE
            ),
            "lid locating lip does not fit inside the cavity".to_string(),
            &mut errors,
            &mut checks,
        );
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    Ok((
        Derived {
            outer_length,
            outer_width,
            inner_radius,
            post_radius,
            post_centers,
            post_wall_clearance,
            lip_height,
            lip_wall: LIP_WALL,
            lip_clearance: LIP_CLEARANCE,
            lip_bars,
            vent_slot_length,
            vent_slot_width: VENT_SLOT_WIDTH,
            vent_centers,
            vent_screw_ligament,
            cable_x0,
            cable_x1,
            base_height: t + h,
            lid_height: lip_height + t,
        },
        checks,
    ))
}

// ---------------------------------------------------------------------------
// Build base + lid meshes
// ---------------------------------------------------------------------------

fn build_meshes(p: &Params, d: &Derived) -> Result<(Mesh, Mesh), String> {
    let t = p.wall_thickness;
    let l = p.inner_length;
    let w = p.inner_width;
    let h = p.inner_height;
    let outer_plain = rounded_rect(0.0, 0.0, d.outer_length, d.outer_width, p.corner_radius);
    let inner_plain = rounded_rect(t, t, t + l, t + w, d.inner_radius);

    // Insert the cable-opening jamb points into the front straight edge
    // (segment 0 of rounded_rect) of both loops, so wall bands, jambs,
    // lintel underside and floor sill all share identical sub-edges.
    // The slot segment is index 1 in both loops when the opening is enabled.
    let (outer, inner, slot_seg) = if p.cable_enabled {
        let mut o = vec![
            outer_plain[0],
            Pt::new(d.cable_x0, 0.0),
            Pt::new(d.cable_x1, 0.0),
        ];
        o.extend_from_slice(&outer_plain[1..]);
        let mut i = vec![
            inner_plain[0],
            Pt::new(d.cable_x0, t),
            Pt::new(d.cable_x1, t),
        ];
        i.extend_from_slice(&inner_plain[1..]);
        (o, i, Some(1usize))
    } else {
        (outer_plain.clone(), inner_plain.clone(), None)
    };
    let outer_area = signed_area(&outer).abs();
    let inner_area = signed_area(&inner).abs();

    // ---- base: single shell ---------------------------------------------
    // Boundary: bottom fan, outer wall bands (slot segment omitted in the
    // cable band), inner wall bands, top rim annulus, cavity floor with the
    // four post outer circles as holes (detouring to the outer front edge
    // across the cable sill), cable jambs + lintel underside, and per post
    // outer wall / top annulus / blind-hole wall / hole bottom disk.
    let mut base = Mesh {
        genus: if p.cable_enabled { 1 } else { 0 },
        ..Default::default()
    };
    let cable_top = t + p.cable_height;
    let base_top = t + h;

    base.fan_disk(
        Pt::new(d.outer_length / 2.0, d.outer_width / 2.0),
        &outer,
        0.0,
        false,
    );
    if p.cable_enabled {
        base.prism_wall(&outer, 0.0, t, None);
        base.prism_wall(&outer, t, cable_top, slot_seg);
        base.prism_wall(&outer, cable_top, base_top, None);
        base.inner_wall(&inner, t, cable_top, slot_seg);
        base.inner_wall(&inner, cable_top, base_top, None);
    } else {
        base.prism_wall(&outer, 0.0, base_top, None);
        base.inner_wall(&inner, t, base_top, None);
    }
    base.face(&outer, std::slice::from_ref(&inner), base_top, true)
        .map_err(|e| format!("{} (base top rim)", e))?;

    let post_outers: Vec<Vec<Pt>> = d
        .post_centers
        .iter()
        .map(|c| circle_pts(*c, d.post_radius, CIRCLE_SEG))
        .collect();
    let post_holes: Vec<Vec<Pt>> = d
        .post_centers
        .iter()
        .map(|c| circle_pts(*c, p.screw_hole_diameter / 2.0, CIRCLE_SEG))
        .collect();
    let floor_outer: Vec<Pt> = if p.cable_enabled {
        // Inner loop with the slot segment replaced by the sill detour
        // (xs,t) -> (xs,0) -> (xe,0) -> (xe,t).
        let mut f = vec![
            inner[0],
            inner[1],
            Pt::new(d.cable_x0, 0.0),
            Pt::new(d.cable_x1, 0.0),
            inner[2],
        ];
        f.extend_from_slice(&inner[3..]);
        f
    } else {
        inner.clone()
    };
    base.face(&floor_outer, &post_outers, t, true)
        .map_err(|e| format!("{} (base cavity floor)", e))?;

    if p.cable_enabled {
        let (xs, xe) = (d.cable_x0, d.cable_x1);
        // Left jamb (normal +x, into the opening) and right jamb (-x).
        base.quad(
            V3::new(xs, 0.0, t),
            V3::new(xs, t, t),
            V3::new(xs, t, cable_top),
            V3::new(xs, 0.0, cable_top),
        );
        base.quad(
            V3::new(xe, t, t),
            V3::new(xe, 0.0, t),
            V3::new(xe, 0.0, cable_top),
            V3::new(xe, t, cable_top),
        );
        // Lintel underside (normal -z) over the opening.
        base.quad(
            V3::new(xs, 0.0, cable_top),
            V3::new(xs, t, cable_top),
            V3::new(xe, t, cable_top),
            V3::new(xe, 0.0, cable_top),
        );
    }

    for (idx, center) in d.post_centers.iter().enumerate() {
        let po = &post_outers[idx];
        let ph = &post_holes[idx];
        base.prism_wall(po, t, base_top, None);
        // Post top annulus between the corresponding outer/hole vertices.
        for i in 0..CIRCLE_SEG {
            let j = (i + 1) % CIRCLE_SEG;
            base.quad(
                V3::new(po[i].x, po[i].y, base_top),
                V3::new(po[j].x, po[j].y, base_top),
                V3::new(ph[j].x, ph[j].y, base_top),
                V3::new(ph[i].x, ph[i].y, base_top),
            );
        }
        // Blind hole: wall down to the floor top, disk bottom there, so the
        // enclosure floor stays closed (same solid as before).
        base.inner_wall(ph, t, base_top, None);
        base.fan_disk(*center, ph, t, true);
    }

    let post_area = signed_area(&post_outers[0]).abs();
    let hole_area = signed_area(&post_holes[0]).abs();
    base.expected_volume = outer_area * t + (outer_area - inner_area) * h
        - if p.cable_enabled {
            (d.cable_x1 - d.cable_x0) * t * p.cable_height
        } else {
            0.0
        }
        + 4.0 * (post_area - hole_area) * h;

    // ---- lid: single shell ----------------------------------------------
    // Boundary: plate top face (vent + screw holes), plate side wall, hole
    // walls through the plate, plate ceiling with the lip cross-section(s)
    // cut out (no coincident lip-top/ceiling contact face), lip walls and
    // lip bottom face. Where the four lip bars meet at the corners they are
    // merged into one ring (outer loop assembled from the bar chains, inner
    // loop the exact inner rectangle); where the corner radius or the post
    // notches separate them, the four bar cross-sections are cut out of the
    // ceiling individually. Either way the lid is one connected shell.
    let mut lid = Mesh {
        genus: 4 + d.vent_centers.len(),
        ..Default::default()
    };
    let plate_bottom = d.lip_height;
    let plate_top = d.lip_height + t;

    let mut plate_holes: Vec<Vec<Pt>> = Vec::new();
    for c in &d.vent_centers {
        plate_holes.push(stadium_pts(*c, d.vent_slot_length, d.vent_slot_width));
    }
    for c in &d.post_centers {
        plate_holes.push(circle_pts(*c, p.screw_hole_diameter / 2.0, CIRCLE_SEG));
    }
    let plate_hole_area: f64 = plate_holes.iter().map(|hh| signed_area(hh).abs()).sum();

    // Lip bar chains. build_lip_bars emits 25+25 sampled points per bar:
    // front/back = [left chain bottom->top, right chain top->bottom],
    // left/right = [bottom chain left->right, top chain right->left].
    let bars = &d.lip_bars;
    let lip_x0 = t + d.lip_clearance;
    let lip_x1 = t + l - d.lip_clearance;
    let lip_y0 = t + d.lip_clearance;
    let lip_y1 = t + w - d.lip_clearance;
    let lw = d.lip_wall;
    let ring = bars.len() == 4
        && bars.iter().all(|(_, b)| b.len() == 50)
        && bars[0].1[24].x <= lip_x0 + lw + 1e-9   // front top-left reaches left bar
        && bars[0].1[25].x >= lip_x1 - lw - 1e-9   // front top-right reaches right bar
        && bars[1].1[0].x <= lip_x0 + lw + 1e-9    // back bottom-left
        && bars[1].1[49].x >= lip_x1 - lw - 1e-9   // back bottom-right
        && bars[2].1[24].y <= lip_y0 + lw + 1e-9   // left bottom-right reaches front bar
        && bars[2].1[25].y >= lip_y1 - lw - 1e-9   // left top-right reaches back bar
        && bars[3].1[0].y <= lip_y0 + lw + 1e-9    // right bottom-left
        && bars[3].1[49].y >= lip_y1 - lw - 1e-9; // right top-left

    let lip_volume: f64 = if ring {
        let front = &bars[0].1;
        let back = &bars[1].1;
        let left = &bars[2].1;
        let right = &bars[3].1;
        // Chains in the directions needed for the CCW outer loop.
        let f_l: Vec<Pt> = front[0..25].to_vec(); // bottom -> top
        let f_r: Vec<Pt> = front[25..50].iter().rev().copied().collect(); // bottom -> top
        let b_l: Vec<Pt> = back[0..25].to_vec(); // bottom -> top
        let b_r: Vec<Pt> = back[25..50].iter().rev().copied().collect(); // bottom -> top
        let l_b: Vec<Pt> = left[0..25].to_vec(); // left -> right
        let l_t: Vec<Pt> = left[25..50].iter().rev().copied().collect(); // left -> right
        let r_b: Vec<Pt> = right[0..25].to_vec(); // left -> right
        let r_t: Vec<Pt> = right[25..50].iter().rev().copied().collect(); // left -> right

        // Assemble the ring outer loop CCW. At each corner one bar chain
        // ends exactly on the other bar's boundary curve; the other chain's
        // sampled segment straddling that point is replaced by a direct
        // segment to the next sampled point, a sub-sample sliver difference
        // from the old four-bar union (volume change is negligible and the
        // analytic volume below uses this same loop).
        let mut lip_outer: Vec<Pt> = Vec::new();
        let push = |pt: Pt, acc: &mut Vec<Pt>| {
            if acc.last().is_none_or(|q: &Pt| q.dist(pt) > 1e-4) {
                acc.push(pt);
            }
        };
        push(f_l[0], &mut lip_outer);
        push(f_r[0], &mut lip_outer); // front bottom edge
        for pt in &f_r[1..] {
            push(*pt, &mut lip_outer); // SE corner arc, up to (xr, lip_y0+lw)
        }
        for pt in r_b.iter().filter(|pt| pt.x > f_r[24].x + 1e-9) {
            push(*pt, &mut lip_outer); // SE arc continued on the right bar
        }
        push(r_t[24], &mut lip_outer); // right edge
        for pt in r_t.iter().rev().filter(|pt| pt.x > b_r[0].x + 1e-9) {
            push(*pt, &mut lip_outer); // NE arc on the right bar
        }
        for pt in &b_r {
            push(*pt, &mut lip_outer); // NE arc continued, up to back top edge
        }
        push(b_l[24], &mut lip_outer); // back top edge
        for pt in b_l[..24].iter().rev() {
            push(*pt, &mut lip_outer); // NW arc down to (xl, lip_y1-lw)
        }
        for pt in l_t.iter().rev().filter(|pt| pt.x < b_l[0].x - 1e-9) {
            push(*pt, &mut lip_outer); // NW arc continued on the left bar
        }
        push(l_b[0], &mut lip_outer); // left edge
        for pt in l_b.iter().filter(|pt| pt.x < f_l[24].x - 1e-9) {
            push(*pt, &mut lip_outer); // SW arc on the left bar
        }
        for pt in f_l[1..].iter().rev() {
            push(*pt, &mut lip_outer); // SW arc continued, down the front bar
        }
        while lip_outer.len() > 1
            && lip_outer.first().unwrap().dist(*lip_outer.last().unwrap()) <= 1e-4
        {
            lip_outer.pop();
        }
        if signed_area(&lip_outer) <= 0.0 {
            return Err("internal error: lip ring outer loop is not CCW".to_string());
        }
        let lip_inner = vec![
            Pt::new(lip_x0 + lw, lip_y0 + lw),
            Pt::new(lip_x1 - lw, lip_y0 + lw),
            Pt::new(lip_x1 - lw, lip_y1 - lw),
            Pt::new(lip_x0 + lw, lip_y1 - lw),
        ];
        // Ceiling: outside the lip ring, plus the region inside the ring
        // carrying the vent/screw holes.
        lid.face(&outer_plain, &[lip_outer.clone()], plate_bottom, false)
            .map_err(|e| format!("{} (lid ceiling outside lip)", e))?;
        lid.face(&lip_inner, &plate_holes, plate_bottom, false)
            .map_err(|e| format!("{} (lid ceiling inside lip)", e))?;
        // Lip bottom annulus and walls.
        lid.face(&lip_outer, std::slice::from_ref(&lip_inner), 0.0, false)
            .map_err(|e| format!("{} (lid lip bottom)", e))?;
        lid.prism_wall(&lip_outer, 0.0, plate_bottom, None);
        let lip_inner_cw: Vec<Pt> = lip_inner.iter().rev().copied().collect();
        lid.prism_wall(&lip_inner_cw, 0.0, plate_bottom, None);
        (signed_area(&lip_outer).abs() - signed_area(&lip_inner).abs()) * d.lip_height
    } else {
        // Bars separated at the corners: cut each bar cross-section out of
        // the ceiling and stitch each bar's walls/bottom to it.
        let bar_loops: Vec<Vec<Pt>> = bars
            .iter()
            .map(|(_, b)| ensure_ccw(&dedup_consecutive(b.clone())))
            .collect();
        let mut ceiling_holes: Vec<Vec<Pt>> = bar_loops.clone();
        ceiling_holes.extend(plate_holes.iter().cloned());
        lid.face(&outer_plain, &ceiling_holes, plate_bottom, false)
            .map_err(|e| format!("{} (lid ceiling)", e))?;
        let mut area = 0.0;
        for bar in &bar_loops {
            lid.face(bar, &[], 0.0, false)
                .map_err(|e| format!("{} (lid lip bar bottom)", e))?;
            lid.prism_wall(bar, 0.0, plate_bottom, None);
            area += signed_area(bar).abs();
        }
        area * d.lip_height
    };

    lid.face(&outer_plain, &plate_holes, plate_top, true)
        .map_err(|e| format!("{} (lid plate top)", e))?;
    lid.prism_wall(&outer_plain, plate_bottom, plate_top, None);
    for hole in &plate_holes {
        lid.inner_wall(hole, plate_bottom, plate_top, None);
    }
    lid.expected_volume = (outer_area - plate_hole_area) * t + lip_volume;

    Ok((base, lid))
}

/// Internal acceptance checks on the built meshes: each part must be one
/// closed, consistently oriented manifold shell (global edge pairing,
/// single edge-connected component, Euler characteristic for its genus),
/// with volume matching the analytic volume of the same solid.
fn mesh_checks(label: &str, mesh: &Mesh, expected_bbox_hi: V3, checks: &mut Vec<Check>) {
    let volume = mesh.volume();
    checks.push(Check {
        name: format!("{}_volume_positive", label),
        pass: volume > 0.0,
        detail: format!("volume {:.3} mm^3 (divergence theorem)", volume),
    });
    let rel = if mesh.expected_volume > 0.0 {
        (volume - mesh.expected_volume).abs() / mesh.expected_volume
    } else {
        f64::INFINITY
    };
    checks.push(Check {
        name: format!("{}_volume_matches_analytic", label),
        pass: volume > 0.0 && rel <= 1e-6,
        detail: format!(
            "single shell volume {:.3} mm^3 (analytic {:.3}, rel. diff {:.2e})",
            volume, mesh.expected_volume, rel
        ),
    });
    let stats = mesh.shell_stats();
    checks.push(Check {
        name: format!("{}_single_manifold_shell", label),
        pass: stats.boundary_edges == 0
            && stats.non_manifold_edges == 0
            && stats.directed_duplicates == 0
            && stats.components == 1,
        detail: format!(
            "1 shell, {} edge-connected component(s), {} boundary edges, {} non-manifold edges, {} directed-edge duplicates (0/0/0/1 = closed, outward normals)",
            stats.components,
            stats.boundary_edges,
            stats.non_manifold_edges,
            stats.directed_duplicates
        ),
    });
    let expected_euler = 2 - 2 * mesh.genus as i64;
    checks.push(Check {
        name: format!("{}_euler_characteristic", label),
        pass: stats.euler == expected_euler,
        detail: format!(
            "chi = V-E+F = {}-{}+{} = {} (expected {} for genus {})",
            stats.vertices,
            stats.edges,
            mesh.tris.len(),
            stats.euler,
            expected_euler,
            mesh.genus
        ),
    });
    let degenerate = mesh.degenerate_count();
    checks.push(Check {
        name: format!("{}_no_degenerate_triangles", label),
        pass: degenerate == 0,
        detail: format!(
            "{} degenerate triangles out of {}",
            degenerate,
            mesh.tris.len()
        ),
    });
    let (lo, hi) = mesh.bbox();
    let bbox_ok = lo.x.abs() < 1e-9
        && lo.y.abs() < 1e-9
        && lo.z.abs() < 1e-9
        && (hi.x - expected_bbox_hi.x).abs() < 1e-9
        && (hi.y - expected_bbox_hi.y).abs() < 1e-9
        && (hi.z - expected_bbox_hi.z).abs() < 1e-9;
    checks.push(Check {
        name: format!("{}_bounding_box", label),
        pass: bbox_ok,
        detail: format!(
            "bbox [{:.3}, {:.3}, {:.3}] .. [{:.3}, {:.3}, {:.3}] mm",
            lo.x, lo.y, lo.z, hi.x, hi.y, hi.z
        ),
    });
}

// ---------------------------------------------------------------------------
// Formatting helpers (deterministic)
// ---------------------------------------------------------------------------

/// JSON number: fixed 6 decimals, trailing zeros trimmed, -0 normalised.
fn fmt_num(v: f64) -> String {
    if !v.is_finite() {
        return "null".to_string();
    }
    let s = format!("{:.6}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s == "-0" || s.is_empty() {
        "0".to_string()
    } else {
        s
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn json_str(s: &str) -> String {
    format!("\"{}\"", json_escape(s))
}

fn json_str_array(items: &[String]) -> String {
    let inner: Vec<String> = items.iter().map(|s| json_str(s)).collect();
    format!("[{}]", inner.join(", "))
}

fn stl_string(name: &str, mesh: &Mesh) -> String {
    let mut out = String::new();
    out.push_str(&format!("solid {}\n", name));
    for t in &mesh.tris {
        let n = t[1].sub(t[0]).cross(t[2].sub(t[0]));
        let len = n.len();
        let (nx, ny, nz) = if len > 0.0 {
            (n.x / len, n.y / len, n.z / len)
        } else {
            (0.0, 0.0, 0.0)
        };
        out.push_str(&format!(
            "  facet normal {:.6} {:.6} {:.6}\n    outer loop\n",
            nx, ny, nz
        ));
        for v in t {
            out.push_str(&format!("      vertex {:.6} {:.6} {:.6}\n", v.x, v.y, v.z));
        }
        out.push_str("    endloop\n  endfacet\n");
    }
    out.push_str(&format!("endsolid {}\n", name));
    out
}

// ---------------------------------------------------------------------------
// Acceptance reports (JSON + human-readable text)
// ---------------------------------------------------------------------------

struct Outputs {
    base_stl: String,
    lid_stl: String,
    report_json: String,
    report_txt: String,
    pass: bool,
}

fn assumptions(p: &Params) -> Vec<String> {
    let mut v = vec![
        "units are millimetres; origin at the outer SW-bottom corner of each part".to_string(),
        "cable_position is the opening centre along inner_length (x), measured from the left inner wall; centred = inner_length/2; the opening is in the long front wall".to_string(),
        "cable opening bottom sits on the floor top; a full wall-ring lintel remains above it".to_string(),
        "screw posts are annular cylinders with a real through hole over the post height, blind at the floor top (floor stays closed); lid screw holes go through the lid plate".to_string(),
        "screw post outer radius = screw_hole_diameter/2 + 1.2 mm; post-to-inner-wall clearance must be >= 0.3 mm".to_string(),
        "lid locating lip is a four-bar ring inside the cavity (0.3 mm wall clearance), bar ends notched around the screw posts; where the bars meet at the corners they are merged into a single ring".to_string(),
        "each part is a single closed manifold shell (one edge-connected component, zero boundary and non-manifold edges, outward normals); no slicer-side union of touching components is required".to_string(),
    ];
    if !p.vent_enabled {
        v.push("vents disabled: lid plate has only the four screw holes".to_string());
    }
    if !p.cable_enabled {
        v.push(
            "cable opening disabled: the wall ring is complete, with no front-wall opening"
                .to_string(),
        );
    }
    v
}

fn mesh_json(label: &str, mesh: &Mesh) -> String {
    let (lo, hi) = mesh.bbox();
    format!(
        "\"{}\": {{\"triangles\": {}, \"volume_mm3\": {}, \"bbox_min_mm\": [{}, {}, {}], \"bbox_max_mm\": [{}, {}, {}], \"components\": [{{\"name\": {}, \"triangles\": {}, \"volume_mm3\": {}}}]}}",
        label,
        mesh.tris.len(),
        fmt_num(mesh.volume()),
        fmt_num(lo.x),
        fmt_num(lo.y),
        fmt_num(lo.z),
        fmt_num(hi.x),
        fmt_num(hi.y),
        fmt_num(hi.z),
        json_str(&format!("{}_single_shell", label)),
        mesh.tris.len(),
        fmt_num(mesh.volume())
    )
}

fn build_outputs(
    p: &Params,
    d: &Derived,
    base: &Mesh,
    lid: &Mesh,
    checks: &[Check],
    out_prefix: &str,
) -> Outputs {
    let pass = checks.iter().all(|c| c.pass);
    let files = [
        format!("{}-base.stl", out_prefix),
        format!("{}-lid.stl", out_prefix),
        format!("{}-report.json", out_prefix),
        format!("{}-report.txt", out_prefix),
    ];
    let holes: Vec<String> = d
        .post_centers
        .iter()
        .map(|c| format!("{{\"x\": {}, \"y\": {}}}", fmt_num(c.x), fmt_num(c.y)))
        .collect();
    let vent_centers: Vec<String> = d
        .vent_centers
        .iter()
        .map(|c| format!("{{\"x\": {}, \"y\": {}}}", fmt_num(c.x), fmt_num(c.y)))
        .collect();
    let checks_json: Vec<String> = checks
        .iter()
        .map(|c| {
            format!(
                "{{\"name\": {}, \"pass\": {}, \"detail\": {}}}",
                json_str(&c.name),
                c.pass,
                json_str(&c.detail)
            )
        })
        .collect();

    let report_json = format!(
        concat!(
            "{{\n",
            "  \"tool\": \"enclofit\",\n",
            "  \"version\": {},\n",
            "  \"units\": \"mm\",\n",
            "  \"pass\": {},\n",
            "  \"params\": {{\"inner_length\": {}, \"inner_width\": {}, \"inner_height\": {}, \"wall_thickness\": {}, \"corner_radius\": {}, \"screw_hole_diameter\": {}, \"screw_post_inset\": {}, \"vent_enabled\": {}, \"vent_slot_count\": {}, \"cable_width\": {}, \"cable_height\": {}, \"cable_position\": {}, \"cable_enabled\": {}}},\n",
            "  \"defaulted_params\": {},\n",
            "  \"warnings\": {},\n",
            "  \"derived\": {{\"outer_length\": {}, \"outer_width\": {}, \"base_height\": {}, \"lid_height\": {}, \"assembled_height\": {}, \"inner_corner_radius\": {}, \"screw_post_outer_radius\": {}, \"screw_post_wall_clearance\": {}, \"screw_hole_centers\": [{}], \"lid_lip_height\": {}, \"lid_lip_wall\": {}, \"lid_lip_clearance\": {}, \"vent_slot_length\": {}, \"vent_slot_width\": {}, \"vent_slot_centers\": [{}], \"vent_screw_ligament\": {}, \"cable_opening_x\": [{}, {}], \"cable_opening_z\": [{}, {}]}},\n",
            "  {},\n",
            "  {},\n",
            "  \"checks\": [{}],\n",
            "  \"assumptions\": {},\n",
            "  \"files\": {}\n",
            "}}\n"
        ),
        json_str(VERSION),
        pass,
        fmt_num(p.inner_length),
        fmt_num(p.inner_width),
        fmt_num(p.inner_height),
        fmt_num(p.wall_thickness),
        fmt_num(p.corner_radius),
        fmt_num(p.screw_hole_diameter),
        fmt_num(p.screw_post_inset),
        p.vent_enabled,
        p.vent_slot_count,
        fmt_num(p.cable_width),
        fmt_num(p.cable_height),
        fmt_num(p.cable_position),
        p.cable_enabled,
        json_str_array(&p.defaulted),
        json_str_array(&p.warnings),
        fmt_num(d.outer_length),
        fmt_num(d.outer_width),
        fmt_num(d.base_height),
        fmt_num(d.lid_height),
        fmt_num(d.base_height + p.wall_thickness),
        fmt_num(d.inner_radius),
        fmt_num(d.post_radius),
        fmt_num(d.post_wall_clearance),
        holes.join(", "),
        fmt_num(d.lip_height),
        fmt_num(d.lip_wall),
        fmt_num(d.lip_clearance),
        fmt_num(if p.vent_enabled { d.vent_slot_length } else { 0.0 }),
        fmt_num(if p.vent_enabled { d.vent_slot_width } else { 0.0 }),
        vent_centers.join(", "),
        fmt_num(d.vent_screw_ligament),
        fmt_num(d.cable_x0),
        fmt_num(d.cable_x1),
        fmt_num(p.wall_thickness),
        fmt_num(p.wall_thickness + if p.cable_enabled { p.cable_height } else { 0.0 }),
        mesh_json("base", base),
        mesh_json("lid", lid),
        checks_json.join(", "),
        json_str_array(&assumptions(p)),
        json_str_array(&files),
    );

    // Human-readable report.
    let mut txt = String::new();
    txt.push_str(&format!(
        "enclofit {} acceptance report\n{}\n\n",
        VERSION,
        if pass { "RESULT: PASS" } else { "RESULT: FAIL" }
    ));
    txt.push_str("Parameters (mm):\n");
    txt.push_str(&format!(
        "  inner cavity      {:.3} x {:.3} x {:.3} (L x W x H)\n",
        p.inner_length, p.inner_width, p.inner_height
    ));
    txt.push_str(&format!(
        "  wall thickness    {:.3}\n  corner radius     {:.3} (inner {:.3})\n",
        p.wall_thickness, p.corner_radius, d.inner_radius
    ));
    txt.push_str(&format!(
        "  screw hole        diameter {:.3}, post outer radius {:.3}, post inset {:.3}, post-wall clearance {:.3}\n",
        p.screw_hole_diameter, d.post_radius, p.screw_post_inset, d.post_wall_clearance
    ));
    txt.push_str("  screw hole centres (x, y):");
    for c in &d.post_centers {
        txt.push_str(&format!(" ({:.3}, {:.3})", c.x, c.y));
    }
    txt.push('\n');
    if p.vent_enabled {
        txt.push_str(&format!(
            "  vents             {} slots {:.3} x {:.3} mm in the lid plate\n",
            p.vent_slot_count, d.vent_slot_length, d.vent_slot_width
        ));
    } else {
        txt.push_str("  vents             disabled\n");
    }
    if p.cable_enabled {
        txt.push_str(&format!(
            "  cable opening     {:.3} wide x {:.3} high, centre {:.3} from left inner wall, x [{:.3}, {:.3}], z [{:.3}, {:.3}] (front wall)\n",
            p.cable_width,
            p.cable_height,
            p.cable_position,
            d.cable_x0,
            d.cable_x1,
            p.wall_thickness,
            p.wall_thickness + p.cable_height
        ));
    } else {
        txt.push_str("  cable opening     disabled\n");
    }
    if !p.defaulted.is_empty() {
        txt.push_str(&format!("  defaulted params  {}\n", p.defaulted.join(", ")));
    }
    for w in &p.warnings {
        txt.push_str(&format!("  warning           {}\n", w));
    }
    txt.push_str("\nParts:\n");
    for (label, mesh) in [("base", base), ("lid", lid)] {
        let (lo, hi) = mesh.bbox();
        txt.push_str(&format!(
            "  {:<5} {} triangles, volume {:.3} mm^3, bbox [{:.3}, {:.3}, {:.3}] .. [{:.3}, {:.3}, {:.3}] mm\n",
            label,
            mesh.tris.len(),
            mesh.volume(),
            lo.x,
            lo.y,
            lo.z,
            hi.x,
            hi.y,
            hi.z
        ));
        txt.push_str(&format!(
            "        {:<18} {:>5} triangles, {:>10.3} mm^3 (single manifold shell)\n",
            format!("{}_single_shell", label),
            mesh.tris.len(),
            mesh.volume()
        ));
    }
    txt.push_str(&format!(
        "  assembled height  {:.3} mm (base {:.3} + lid plate {:.3}; lip {:.3} sits inside the cavity)\n",
        d.base_height + p.wall_thickness,
        d.base_height,
        p.wall_thickness,
        d.lip_height
    ));
    txt.push_str("\nChecks:\n");
    for c in checks {
        txt.push_str(&format!(
            "  [{}] {} - {}\n",
            if c.pass { "PASS" } else { "FAIL" },
            c.name,
            c.detail
        ));
    }
    txt.push_str("\nAssumptions:\n");
    for a in assumptions(p) {
        txt.push_str(&format!("  - {}\n", a));
    }
    txt.push_str("\nFiles:\n");
    for f in &files {
        txt.push_str(&format!("  {}\n", f));
    }

    Outputs {
        base_stl: stl_string("enclofit-base", base),
        lid_stl: stl_string("enclofit-lid", lid),
        report_json,
        report_txt: txt,
        pass,
    }
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn usage() -> String {
    format!(
        "enclofit {VERSION} - parametric electronics enclosure (base + lid), mm, zero dependencies\n\
         \n\
         USAGE:\n\
         \x20 enclofit --params <params.json> --out <prefix>\n\
         \x20 enclofit --help\n\
         \x20 enclofit --version\n\
         \n\
         OUTPUT (deterministic; parent directories are created):\n\
         \x20 <prefix>-base.stl / <prefix>-lid.stl   ASCII STL, outward normals\n\
         \x20 <prefix>-report.json                   machine-readable acceptance report\n\
         \x20 <prefix>-report.txt                    human-readable acceptance report\n\
         \n\
         PARAMS (flat JSON object; keys starting with '_' such as _comment are\n\
         ignored metadata; any other unknown key is an error, exit 2):\n\
         \x20 REQUIRED (no defaults; missing = error, exit 2, no files written):\n\
         \x20   inner_length 20..300, inner_width 20..300, inner_height 8..300,\n\
         \x20   wall_thickness 1.2..6\n\
         \x20 Optional keys use defaults when missing, echoed as defaulted_params\n\
         \x20 in the report:\n\
         \x20 corner_radius 0 (sharp) or wall_thickness..min(inner_length,inner_width)/2\n\
         \x20   (0 < corner_radius < wall_thickness is an error: inner radius < 0)\n\
         \x20 screw_hole_diameter 1.5..6, screw_post_inset (post centre from cavity corner;\n\
         \x20   post outer radius = hole/2+1.2, post-to-wall clearance must be >= 0.3)\n\
         \x20 vent_enabled bool, vent_slot_count integer 1..24 when vents are enabled\n\x20   (8 or 8.0 accepted; ignored with a warning when vents are disabled;\n\
         \x20   a non-integer such as 8.5 is an error; slots in the lid plate)\n\
         \x20 cable_enabled bool, cable_width, cable_height,\n\
         \x20 cable_position (opening centre along inner_length from the left inner wall,\n\
         \x20   opening in the long front wall; centred = inner_length/2)\n\
         \x20 Giving a disabled feature's parameters (e.g. vent_slot_count with\n\
         \x20 vent_enabled=false) warns on stderr and in the report's warnings;\n\
         \x20 the feature is still not generated. A UTF-8 BOM is tolerated.\n\
         \n\
         EXAMPLE:\n\
         \x20 enclofit --params examples/raspberry-pi.json --out out/raspberry-pi\n\
         \n\
         EXIT CODES: 0 success/help, 2 usage or parameter error (no files written),\n\
         \x20           1 I/O or internal geometry error\n"
    )
}

fn write_outputs(out_prefix: &str, outputs: &Outputs) -> Result<Vec<PathBuf>, String> {
    let files: Vec<(PathBuf, &str)> = vec![
        (
            PathBuf::from(format!("{}-base.stl", out_prefix)),
            &outputs.base_stl,
        ),
        (
            PathBuf::from(format!("{}-lid.stl", out_prefix)),
            &outputs.lid_stl,
        ),
        (
            PathBuf::from(format!("{}-report.json", out_prefix)),
            &outputs.report_json,
        ),
        (
            PathBuf::from(format!("{}-report.txt", out_prefix)),
            &outputs.report_txt,
        ),
    ];
    if let Some(parent) = files[0].0.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                format!(
                    "cannot create output directory '{}': {}",
                    parent.display(),
                    e
                )
            })?;
        }
    }
    // Write to temp files first, then rename, so a failure leaves no
    // half-written output set behind.
    let pid = std::process::id();
    let mut temps: Vec<PathBuf> = Vec::new();
    for (path, content) in &files {
        let tmp = PathBuf::from(format!("{}.tmp-{}", path.display(), pid));
        if let Err(e) = fs::write(&tmp, content) {
            for t in &temps {
                let _ = fs::remove_file(t);
            }
            return Err(format!("cannot write '{}': {}", path.display(), e));
        }
        temps.push(tmp);
    }
    let mut written: Vec<PathBuf> = Vec::new();
    for (tmp, (path, _)) in temps.iter().zip(files.iter()) {
        if let Err(e) = fs::rename(tmp, path) {
            return Err(format!("cannot write '{}': {}", path.display(), e));
        }
        written.push(path.clone());
    }
    Ok(written)
}

#[derive(Debug, PartialEq)]
enum CliAction {
    Help,
    Version,
    Generate {
        params_path: String,
        out_prefix: String,
    },
}

/// Parse the command line. Ambiguous invocations are usage errors
/// (exit 2, no files) rather than silently doing something else:
/// a repeated flag does not overwrite the first value, an empty or
/// flag-looking value does not become a path, and `--help` /
/// `--version` must stand alone. Unknown flags get a typo suggestion.
fn parse_cli(args: &[String]) -> Result<CliAction, String> {
    const FLAGS: [&str; 4] = ["--params", "--out", "--help", "--version"];
    let mut params_path: Option<String> = None;
    let mut out_prefix: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let (flag, inline_value) = match arg.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f.to_string(), Some(v.to_string())),
            _ => (arg.clone(), None),
        };
        match flag.as_str() {
            "--help" | "-h" | "help" | "--version" | "-V" => {
                if args.len() != 1 || inline_value.is_some() {
                    return Err(format!("'{}' must be used on its own", flag));
                }
                return Ok(if matches!(flag.as_str(), "--version" | "-V") {
                    CliAction::Version
                } else {
                    CliAction::Help
                });
            }
            "--params" | "--out" => {
                let slot = if flag == "--params" {
                    &mut params_path
                } else {
                    &mut out_prefix
                };
                if slot.is_some() {
                    return Err(format!(
                        "argument '{}' given more than once; pass it exactly once",
                        flag
                    ));
                }
                let value = match inline_value {
                    Some(v) if !v.is_empty() => v,
                    Some(_) => return Err(format!("argument '{}' needs a non-empty value", flag)),
                    None => match args.get(i + 1) {
                        // A following flag means the value was forgotten;
                        // paths starting with '--' can use --flag=<path>.
                        Some(v) if !v.starts_with("--") && !v.is_empty() => {
                            i += 1;
                            v.clone()
                        }
                        _ => return Err(format!("argument '{}' needs a value", flag)),
                    },
                };
                *slot = Some(value);
            }
            _ => {
                return Err(match closest_known_key(&flag, &FLAGS) {
                    Some(suggestion) => format!(
                        "unknown argument '{}' - did you mean '{}'?",
                        arg, suggestion
                    ),
                    None => format!("unknown argument '{}'", arg),
                });
            }
        }
        i += 1;
    }
    match (params_path, out_prefix) {
        (Some(params_path), Some(out_prefix)) => Ok(CliAction::Generate {
            params_path,
            out_prefix,
        }),
        (None, Some(_)) => Err("missing required argument '--params <params.json>'".to_string()),
        (Some(_), None) => Err("missing required argument '--out <prefix>'".to_string()),
        (None, None) => Err(
            "missing required arguments '--params <params.json>' and '--out <prefix>'".to_string(),
        ),
    }
}

fn run(args: &[String]) -> i32 {
    let (params_path, out_prefix) = match parse_cli(args) {
        Ok(CliAction::Help) => {
            print!("{}", usage());
            return 0;
        }
        Ok(CliAction::Version) => {
            println!("enclofit {}", VERSION);
            return 0;
        }
        Ok(CliAction::Generate {
            params_path,
            out_prefix,
        }) => (params_path, out_prefix),
        Err(msg) => {
            eprintln!("error: {}\n\n{}", msg, usage());
            return 2;
        }
    };

    let text = match fs::read_to_string(Path::new(&params_path)) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error: cannot read params file '{}': {}", params_path, e);
            return 1;
        }
    };
    let entries = match JsonParser::new(&text).parse_flat_object() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("error: {}: {}", params_path, e);
            return 2;
        }
    };
    let params = match params_from_entries(&entries) {
        Ok(p) => p,
        Err(errors) => {
            for e in &errors {
                eprintln!("error: {}", e);
            }
            eprintln!("no files generated");
            return 2;
        }
    };
    for w in &params.warnings {
        eprintln!("warning: {}", w);
    }
    let (derived, mut checks) = match validate(&params) {
        Ok(v) => v,
        Err(errors) => {
            for e in &errors {
                eprintln!("error: {}", e);
            }
            eprintln!("no files generated");
            return 2;
        }
    };
    let (base, lid) = match build_meshes(&params, &derived) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {}", e);
            return 1;
        }
    };
    mesh_checks(
        "base",
        &base,
        V3::new(
            derived.outer_length,
            derived.outer_width,
            derived.base_height,
        ),
        &mut checks,
    );
    mesh_checks(
        "lid",
        &lid,
        V3::new(
            derived.outer_length,
            derived.outer_width,
            derived.lid_height,
        ),
        &mut checks,
    );
    let outputs = build_outputs(&params, &derived, &base, &lid, &checks, &out_prefix);
    if !outputs.pass {
        for c in checks.iter().filter(|c| !c.pass) {
            eprintln!("error: acceptance check failed: {} - {}", c.name, c.detail);
        }
        eprintln!("no files generated");
        return 1;
    }
    match write_outputs(&out_prefix, &outputs) {
        Ok(written) => {
            println!(
                "PASS base {} triangles {:.3} mm^3, lid {} triangles {:.3} mm^3",
                base.tris.len(),
                base.volume(),
                lid.tris.len(),
                lid.volume()
            );
            for path in &written {
                println!("wrote {}", path.display());
            }
            0
        }
        Err(e) => {
            eprintln!("error: {}", e);
            1
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    exit(run(&args));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(
        inner_length: f64,
        inner_width: f64,
        inner_height: f64,
        wall_thickness: f64,
        corner_radius: f64,
        screw_hole_diameter: f64,
        screw_post_inset: f64,
        vent_enabled: bool,
        vent_slot_count: i64,
        cable_enabled: bool,
        cable_width: f64,
        cable_height: f64,
    ) -> Params {
        Params {
            inner_length,
            inner_width,
            inner_height,
            wall_thickness,
            corner_radius,
            screw_hole_diameter,
            screw_post_inset,
            vent_enabled,
            vent_slot_count,
            cable_width,
            cable_height,
            cable_position: inner_length / 2.0,
            cable_enabled,
            defaulted: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn assert_single_shell(mesh: &Mesh, label: &str) {
        let stats = mesh.shell_stats();
        assert_eq!(stats.boundary_edges, 0, "{} boundary edges", label);
        assert_eq!(stats.non_manifold_edges, 0, "{} non-manifold edges", label);
        assert_eq!(
            stats.directed_duplicates, 0,
            "{} directed duplicates",
            label
        );
        assert_eq!(stats.components, 1, "{} components", label);
        assert_eq!(
            stats.euler,
            2 - 2 * mesh.genus as i64,
            "{} Euler characteristic",
            label
        );
        assert_eq!(mesh.degenerate_count(), 0, "{} degenerate", label);
        let volume = mesh.volume();
        assert!(volume > 0.0, "{} volume positive", label);
        let rel = (volume - mesh.expected_volume).abs() / mesh.expected_volume;
        assert!(rel <= 1e-6, "{} volume vs analytic rel {}", label, rel);
    }

    fn build_and_check(p: &Params) -> (Mesh, Mesh) {
        let (derived, _checks) = validate(p).expect("params should validate");
        let (base, lid) = build_meshes(p, &derived).expect("meshes should build");
        assert_single_shell(&base, "base");
        assert_single_shell(&lid, "lid");
        (base, lid)
    }

    #[test]
    fn raspberry_pi_like_single_shells() {
        let p = params(
            90.0, 62.0, 28.0, 2.0, 4.0, 3.0, 6.0, true, 8, true, 12.0, 8.0,
        );
        let (base, lid) = build_and_check(&p);
        assert_eq!(base.genus, 1); // cable opening
        assert_eq!(lid.genus, 12); // 4 screw holes + 8 vent slots
    }

    #[test]
    fn esp32_like_no_vents_single_shells() {
        let p = params(
            58.0, 38.0, 20.0, 1.6, 3.0, 2.5, 5.0, false, 0, true, 10.0, 6.0,
        );
        build_and_check(&p);
    }

    #[test]
    fn large_box_like_single_shells() {
        let p = params(
            160.0, 110.0, 55.0, 3.0, 6.0, 4.0, 8.0, true, 12, true, 20.0, 12.0,
        );
        build_and_check(&p);
    }

    #[test]
    fn no_cable_no_vents_sharp_corners() {
        let p = params(
            80.0, 60.0, 30.0, 2.0, 0.0, 3.0, 5.0, false, 0, false, 12.0, 6.0,
        );
        let (base, lid) = build_and_check(&p);
        assert_eq!(base.genus, 0);
        assert_eq!(lid.genus, 4);
    }

    #[test]
    fn large_corner_radius_separates_lip_bars() {
        // Inner corner radius 10 mm: the lip ring outer arc cuts the
        // corners, so the four bars are separated and must be stitched
        // into the ceiling individually.
        let p = params(
            90.0, 62.0, 28.0, 2.0, 12.0, 3.0, 6.0, true, 8, true, 12.0, 8.0,
        );
        build_and_check(&p);
    }

    #[test]
    fn corner_radius_8_lid_ceiling_many_holes() {
        // Regression: separated lip bars + 8 vents + 4 screw holes in one
        // ceiling face stalled strict ear clipping with the first bridge
        // strategy; a later deterministic attempt must succeed.
        let p = params(
            90.0, 62.0, 28.0, 2.0, 8.0, 3.0, 6.0, true, 8, true, 12.0, 8.0,
        );
        build_and_check(&p);
    }

    #[test]
    fn small_post_inset_notches_separate_lip_bars() {
        // Post inset close to the clearance limit: notch arcs trim the bar
        // ends apart at the corners.
        let p = params(
            80.0, 60.0, 30.0, 2.0, 2.0, 3.0, 3.2, true, 6, true, 12.0, 6.0,
        );
        build_and_check(&p);
    }

    #[test]
    fn deterministic_output() {
        let p = params(
            90.0, 62.0, 28.0, 2.0, 4.0, 3.0, 6.0, true, 8, true, 12.0, 8.0,
        );
        let (derived, _) = validate(&p).unwrap();
        let (base1, lid1) = build_meshes(&p, &derived).unwrap();
        let (base2, lid2) = build_meshes(&p, &derived).unwrap();
        assert_eq!(base1.tris, base2.tris);
        assert_eq!(lid1.tris, lid2.tris);
    }

    #[test]
    fn arduino_uno_like_single_shells() {
        // Mirrors examples/arduino-uno.json.
        let p = params(
            74.0, 59.0, 32.0, 2.0, 4.0, 3.0, 6.0, true, 6, true, 14.0, 8.0,
        );
        let (base, lid) = build_and_check(&p);
        assert_eq!(base.genus, 1); // cable opening
        assert_eq!(lid.genus, 10); // 4 screw holes + 6 vent slots
    }

    #[test]
    fn raspberry_pi_zero_2_w_like_single_shells() {
        // Mirrors examples/raspberry-pi-zero-2-w.json.
        let p = params(
            71.0, 36.0, 20.0, 1.8, 3.5, 2.5, 5.0, true, 4, true, 14.0, 7.0,
        );
        let (base, lid) = build_and_check(&p);
        assert_eq!(base.genus, 1); // cable opening
        assert_eq!(lid.genus, 8); // 4 screw holes + 4 vent slots
    }

    #[test]
    fn raspberry_pi_pico_like_single_shells() {
        // Mirrors examples/raspberry-pi-pico.json.
        let p = params(
            57.0, 27.0, 18.0, 1.6, 3.0, 2.5, 5.0, true, 3, true, 10.0, 6.0,
        );
        let (base, lid) = build_and_check(&p);
        assert_eq!(base.genus, 1); // cable opening
        assert_eq!(lid.genus, 7); // 4 screw holes + 3 vent slots
    }

    fn cli(args: &[&str]) -> Result<CliAction, String> {
        parse_cli(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn cli_accepts_generate_help_version() {
        assert_eq!(
            cli(&["--params", "a.json", "--out=out/a"]),
            Ok(CliAction::Generate {
                params_path: "a.json".to_string(),
                out_prefix: "out/a".to_string(),
            })
        );
        assert_eq!(cli(&["--help"]), Ok(CliAction::Help));
        assert_eq!(cli(&["--version"]), Ok(CliAction::Version));
    }

    #[test]
    fn cli_rejects_ambiguous_invocations() {
        // Repeated flag must not silently overwrite the first value.
        assert!(cli(&["--params", "a.json", "--params", "b.json", "--out", "o"]).is_err());
        // Empty inline value and a forgotten value before the next flag.
        assert!(cli(&["--params=", "--out", "o"]).is_err());
        assert!(cli(&["--params", "--out", "o"]).is_err());
        assert!(cli(&["--params", "a.json"]).is_err());
        assert!(cli(&["--help", "--params", "a.json"]).is_err());
        // Typo suggestion for an unknown flag.
        let err = cli(&["--param", "a.json", "--out", "o"]).unwrap_err();
        assert!(err.contains("did you mean '--params'"), "{}", err);
    }

    fn entries(json: &str) -> Vec<(String, Value)> {
        JsonParser::new(json)
            .parse_flat_object()
            .expect("test JSON should parse")
    }

    #[test]
    fn disabled_feature_params_warn_instead_of_silent_echo() {
        let p = params_from_entries(&entries(
            r#"{"inner_length":80,"inner_width":60,"inner_height":30,"wall_thickness":2,
                "vent_enabled":false,"vent_slot_count":8,
                "cable_enabled":false,"cable_width":20}"#,
        ))
        .expect("params should parse");
        assert_eq!(p.warnings.len(), 2, "{:?}", p.warnings);
        assert!(
            p.warnings[0].contains("vent_slot_count = 8"),
            "{}",
            p.warnings[0]
        );
        assert!(p.warnings[1].contains("cable_width"), "{}", p.warnings[1]);
    }

    #[test]
    fn disabled_vent_out_of_range_count_warns_and_is_ignored() {
        // Regression: the slot count used to be range checked even with
        // vents disabled, so vent_slot_count=99 warned "ignored" and
        // then still rejected the box, unlike the cable dimensions.
        for count in [99, -3] {
            let json = format!(
                r#"{{"inner_length":80,"inner_width":60,"inner_height":30,"wall_thickness":2,
                    "vent_enabled":false,"vent_slot_count":{}}}"#,
                count
            );
            let p = params_from_entries(&entries(&json)).expect("params should parse");
            assert_eq!(p.warnings.len(), 1, "{:?}", p.warnings);
            let (_base, lid) = build_and_check(&p);
            assert_eq!(lid.genus, 4); // 4 screw holes, no vent slots
        }
        // The same count with vents enabled is still rejected.
        let p = params(
            80.0, 60.0, 30.0, 2.0, 4.0, 3.0, 6.0, true, 99, true, 12.0, 6.0,
        );
        assert!(validate(&p).is_err());
    }

    #[test]
    fn disabling_a_feature_alone_does_not_warn() {
        // Feature keys left to defaults, or a count that already agrees
        // with the feature being off, are not mistakes.
        for json in [
            r#"{"inner_length":80,"inner_width":60,"inner_height":30,"wall_thickness":2,
                "vent_enabled":false,"cable_enabled":false}"#,
            r#"{"inner_length":80,"inner_width":60,"inner_height":30,"wall_thickness":2,
                "vent_enabled":false,"vent_slot_count":0}"#,
            r#"{"inner_length":80,"inner_width":60,"inner_height":30,"wall_thickness":2}"#,
        ] {
            let p = params_from_entries(&entries(json)).expect("params should parse");
            assert!(p.warnings.is_empty(), "{} -> {:?}", json, p.warnings);
        }
    }

    #[test]
    fn utf8_bom_params_file_parses() {
        let p = params_from_entries(&entries(
            "\u{feff}{\"inner_length\":80,\"inner_width\":60,\"inner_height\":30,\"wall_thickness\":2}",
        ))
        .expect("BOM params should parse");
        assert_eq!(p.inner_length, 80.0);
    }

    #[test]
    fn invalid_wall_rejected_by_validation() {
        let p = params(
            80.0, 55.0, 30.0, 0.5, 3.0, 3.0, 6.0, false, 0, false, 10.0, 6.0,
        );
        assert!(validate(&p).is_err());
    }
}
