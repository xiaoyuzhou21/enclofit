#!/usr/bin/env node
// Offline check for demo/index.html: extract the pure-geometry section
// (everything before the DOM/UI state) and assert that, for every preset
// and a parameter sweep, both parts pass the same mesh acceptance the
// page shows next to the export buttons (watertight single shell:
// 0 boundary / 0 non-manifold / 0 directed-duplicate edges, one
// component, positive volume). No dependencies; run: node tools/demo_check.js
"use strict";
const fs = require("fs");
const path = require("path");
const vm = require("vm");

const html = fs.readFileSync(path.join(__dirname, "..", "demo", "index.html"), "utf8");
const script = html.match(/<script>([\s\S]*)<\/script>/);
if (!script) throw new Error("demo/index.html: no <script> block found");
const cut = script[1].indexOf("/* ================= 界面状态");
if (cut < 0) throw new Error("demo/index.html: UI-state marker not found");
const ctx = {};
vm.createContext(ctx);
vm.runInContext(
  script[1].slice(0, cut) +
    "\n;this.__api={PRESETS,validate,buildBaseSTL,buildLidSTL,meshStats,meshSummaryText};",
  ctx
);
const api = ctx.__api;

let checked = 0;
let skipped = 0;
function check(label, p) {
  if (!api.validate(p).ok) {
    skipped++;
    return;
  }
  for (const [part, build] of [["base", api.buildBaseSTL], ["lid", api.buildLidSTL]]) {
    const stats = api.meshStats(build(p));
    if (!stats.watertight) {
      throw new Error(
        `${label} ${part}: not watertight ` +
          `(boundary=${stats.boundaryEdges}, non-manifold=${stats.nonManifoldEdges}, ` +
          `directed-duplicates=${stats.directedDuplicates}, components=${stats.components}, ` +
          `volumeMm3=${stats.volumeMm3})`
      );
    }
    const text = api.meshSummaryText(part, stats);
    if (!text.includes("边界边 0") || !text.includes("非流形边 0")) {
      throw new Error(`${label} ${part}: summary text missing zero counts: ${text}`);
    }
  }
  checked++;
}

// Every preset button in the markup must have a PRESETS entry and vice
// versa, so a preset cannot ship as a dead button (or unreachable data).
const buttonPresets = [...html.matchAll(/class="preset" data-preset="([^"]+)"/g)].map((m) => m[1]).sort();
const dataPresets = Object.keys(api.PRESETS).sort();
if (JSON.stringify(buttonPresets) !== JSON.stringify(dataPresets)) {
  throw new Error(
    `demo preset buttons ${JSON.stringify(buttonPresets)} != PRESETS ${JSON.stringify(dataPresets)}`
  );
}

// Every demo preset must match its CLI example (examples/*.json) on all
// parameters the page exposes, so the same board name cannot mean a
// different box in the browser than on the CLI. Post inset, cable height
// and vent-slot count are derived by the page and are not compared.
const PRESET_EXAMPLES = {
  pi: "raspberry-pi.json",
  esp32: "esp32.json",
  uno: "arduino-uno.json",
  zero: "raspberry-pi-zero-2-w.json",
  pico: "raspberry-pi-pico.json",
  nano: "arduino-nano.json",
  big: "large-box.json",
};
const SHARED_FIELDS = [
  ["innerL", "inner_length"],
  ["innerW", "inner_width"],
  ["innerH", "inner_height"],
  ["wall", "wall_thickness"],
  ["radius", "corner_radius"],
  ["screw", "screw_hole_diameter"],
  ["vent", "vent_enabled"],
  ["cable", "cable_enabled"],
  ["cableW", "cable_width"],
];
for (const [name, file] of Object.entries(PRESET_EXAMPLES)) {
  const preset = api.PRESETS[name];
  if (!preset) throw new Error(`preset:${name} missing from PRESETS`);
  const example = JSON.parse(
    fs.readFileSync(path.join(__dirname, "..", "examples", file), "utf8")
  );
  for (const [demoKey, cliKey] of SHARED_FIELDS) {
    if (preset[demoKey] !== example[cliKey]) {
      throw new Error(
        `preset:${name} ${demoKey}=${preset[demoKey]} != examples/${file} ${cliKey}=${example[cliKey]}`
      );
    }
  }
}
if (Object.keys(PRESET_EXAMPLES).length !== Object.keys(api.PRESETS).length) {
  throw new Error("every demo preset needs a CLI example parity entry");
}

for (const [name, p] of Object.entries(api.PRESETS)) {
  // Presets are advertised as one-tap starting points: an invalid preset
  // (export disabled on tap) is a failure, not a skip.
  if (!api.validate(p).ok) throw new Error(`preset:${name} does not validate`);
  check(`preset:${name}`, { ...p });
}

// Curated sweep (each set builds both parts, ~0.5 s): feature toggles,
// wall/radius extremes and size corners. Invalid combos are skipped
// (the page disables export for them); valid ones must be watertight.
const base = { ...api.PRESETS.pi };
for (const vent of [true, false])
  for (const cable of [true, false])
    check(`toggle:vent=${vent},cable=${cable}`, { ...base, vent, cable });
for (const [label, patch] of [
  ["thin-wall", { wall: 1.2 }],
  ["thick-wall", { wall: 4.0 }],
  ["sharp-corner", { radius: 0 }],
  ["big-radius", { radius: 6 }],
  ["small", { innerL: 40, innerW: 30, innerH: 12, cableW: 8 }],
  ["tall", { innerH: 60 }],
  ["wide", { innerL: 160, innerW: 120, innerH: 45, wall: 3.0, radius: 6, screw: 4.0, cableW: 24 }],
  ["big-screw", { screw: 5.0, wall: 2.6 }],
]) check(label, { ...base, ...patch });

console.log(`demo_check: ${checked} parameter sets watertight (base+lid), ${skipped} invalid skipped`);
if (checked === 0) throw new Error("demo_check: nothing was checked");
