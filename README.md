🌐 **语言 / Language：[简体中文](README.zh-CN.md) | [English](README.md)**

# Enclofit — parametric electronics enclosure generator

> 🎲 **硬件玩具 / 独立趣味项目**：这是个独立的趣味项目，与主线工具叙事切割，不并入主线工具线。
> **Hardware toy / standalone fun project:** a standalone side project, separate from the mainline tool narrative.

> **Change two numbers, generate a case sized to your board.**

[![CI](https://img.shields.io/github/actions/workflow/status/xiaoyuzhou21/enclofit/ci.yml?branch=main&label=CI)](https://github.com/xiaoyuzhou21/enclofit/actions)
[![Release](https://img.shields.io/github/v/release/xiaoyuzhou21/enclofit)](https://github.com/xiaoyuzhou21/enclofit/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**~462 KiB · zero dependencies · 21 acceptance checks · ~0.02 s per run.** Install: grab a [release binary](https://github.com/xiaoyuzhou21/enclofit/releases) (Linux/macOS/Windows), or `git clone https://github.com/xiaoyuzhou21/enclofit && cd enclofit && cargo build --release`

> ⚠️ **Status: v0.1.10.** The binary and crate are named `enclofit`; `enclofit --help` is the source of truth. No user/star claims are made; size/timing figures are local measurements (see below). Not yet physically printed or device-verified; not claimed print-ready.

---


**No command line?** Grab the [desktop app](https://github.com/xiaoyuzhou21/enclofit/releases/tag/app-v0.1.10): fill in the form, click, get enclosure STLs (macOS .dmg for both archs / Windows setup.exe / Linux .deb + AppImage, unsigned — see release notes for first-open steps). The tar.gz/zip below is the CLI build for terminals and AI agents.

## Install (one line / let your AI do it / manual)

macOS / Linux, one line (detects OS/arch, verifies SHA256, installs to `~/.local/bin`, no sudo):

```sh
curl -fsSL https://raw.githubusercontent.com/xiaoyuzhou21/enclofit/main/install.sh | sh
```

Windows PowerShell:

```powershell
irm https://raw.githubusercontent.com/xiaoyuzhou21/enclofit/main/install.ps1 | iex
```

> Wary of `curl | sh`? Fair. The script is short — read [install.sh](install.sh) first, or grab the package for your OS from [Releases](https://github.com/xiaoyuzhou21/enclofit/releases) and check it against `SHA256SUMS.txt`. Verify with `enclofit --version`.

**Let your AI install it** — paste this one sentence to your AI agent:

> Please install enclofit for me: download the build for my OS from the latest Release at https://github.com/xiaoyuzhou21/enclofit, verify its SHA256, put it on my PATH, run `enclofit --version` to verify, then tell me how to use it (in one line: generate a parametric electronics enclosure STL from JSON params: `enclofit --help`).

With a Rust toolchain, install from [crates.io](https://crates.io/crates/enclofit): `cargo install enclofit`

## What this is

A **narrow, vertical** parametric generator: it makes one family of parts, and tries to make it correctly.

The only part family currently promised — and covered by automated acceptance checks — is:

- **Electronics enclosure: base box + lid**

Give it the length and width of your board (the "two numbers" in the tagline), adjust height, wall thickness, clearance, and so on as needed, and it generates STL files with an automated acceptance report. Current geometry, stated plainly: each CLI part (base and lid) is **directly constructed as a single closed manifold shell** (one edge-connected component, zero boundary and non-manifold edges; no slicer-side union required — integrated re-test 2026-12-26, see below and [`docs/slicing.md`](docs/slicing.md)). It is **not yet verified on a real printer or by physical assembly**, so fit and strength are unverified and we do not claim print-ready. Check the model in your slicer for your printer before printing; print the lid flipped.

## What this is not

- ❌ Not a general-purpose CAD tool; it does not replace FreeCAD / Fusion / OpenSCAD.
- ❌ Not text-to-CAD: it does not turn a sentence into an arbitrary part.
- ❌ No promise of arbitrary shapes. Geometry outside the verified part family is out of scope.
- ⏳ STEP export is planned for **phase two**; STL only for now.

The narrow scope is deliberate: the narrower the part family, the more completely its parameter domain can be constrained and automatically verified, and the fewer silent failures (wrong dimensions, walls too thin, a lid that won't fit).

## Features

- Parametric generation of an enclosure base box and lid (ASCII STL; each part is a single closed manifold / watertight mesh; print fit and strength not yet verified).
- Parameter-domain validation: out-of-range parameters (e.g. walls too thin, corner radius larger than the wall allows) are rejected with an explanation instead of producing a broken model.
- Automated acceptance: parameter validation plus post-generation mesh assertions (see below); on any failure the tool exits non-zero and writes no files, rather than silently emitting a bad model.
- Demo page: drag sliders in the browser, preview live, and optionally export a browser-generated STL; the page shows a per-part mesh summary (watertight, boundary/non-manifold edges, volume) next to the export buttons and refuses a part that fails it (still not the CLI acceptance report; see `demo/index.html`).
- Example parameter presets: see `examples/`.
- Bilingual interface （中文 / English): `--lang zh|en` anywhere on the command line wins; without it the locale decides (`LC_ALL` > `LC_MESSAGES` > `LANG`, containing `zh` means Chinese). Help, reports and errors follow it; JSON report field names stay English. The demo page is Chinese by default with an English toggle.

## Two entry points: humans / AI agents

Designed agent-first: one set of structured parameters, two entry points.

- **For humans**: open the demo page `demo/index.html` in a phone (or desktop) browser, drag sliders to change parameters and preview the enclosure live; you can also export a browser-generated STL there (with a per-part watertight/boundary-edge/volume summary by the export buttons; not the CLI acceptance report), or generate files with an acceptance report via the CLI.
- **For AI agents**: the agent reads [`SKILL.md`](SKILL.md), writes the parameters as a structured JSON file, runs one CLI command, and judges success by the acceptance report and exit code, retrying per the per-line `error:` messages on stderr (there is no `fix:` prefix). The interface is CLI + JSON + `SKILL.md`; no MCP wrapper is provided at this time (to be considered if and when it fits — not promised).

## Parameters

Parameters live in a JSON file (see `examples/`), in millimetres. Keys starting with `_` (e.g. `_comment`) are metadata and ignored. Required (no defaults): `inner_length` (20–300), `inner_width` (20–300), `inner_height` (8–300), `wall_thickness` (1.2–6). Optional with defaults: `corner_radius` (4.0; 0 = sharp, or ≥ wall and ≤ min(inner_length, inner_width)/2), `screw_hole_diameter` (3.0), `screw_post_inset` (5.0), `vent_enabled` (**true**), `vent_slot_count` (**6**, 1–24 when vents are enabled; ignored with a warning when disabled), `cable_enabled` (**true**), `cable_width` (12), `cable_height` (6), `cable_position` (inner_length/2; centre along inner length). ⚠️ With only the four required keys, vents and the cable opening are **on by default** — set `"vent_enabled": false, "cable_enabled": false` to turn them off. Giving a disabled feature's parameters anyway (e.g. `vent_slot_count` with `vent_enabled: false`) still generates without that feature, but now warns on stderr and in the report's `warnings` instead of silently echoing them; a UTF-8 BOM in the params file is tolerated. Full schema in [`SKILL.md`](SKILL.md).

## Install / download

Prebuilt binaries for Linux, macOS and Windows are attached to each
[GitHub Release](https://github.com/xiaoyuzhou21/enclofit/releases)
(current: v0.1.10). Each archive contains the `enclofit` binary
(`enclofit.exe` on Windows), this README, the Chinese README, the MIT
license and the `examples/` parameter files. Verify downloads against
`SHA256SUMS.txt` on the same release (`sha256sum -c SHA256SUMS.txt`).

| Platform | Asset |
|---|---|
| Linux x86_64 | `enclofit-v0.1.10-linux-x86_64.tar.gz` |
| Linux arm64 | `enclofit-v0.1.10-linux-arm64.tar.gz` |
| macOS Apple Silicon (arm64) | `enclofit-v0.1.10-macos-arm64.tar.gz` |
| macOS Intel (x86_64) | `enclofit-v0.1.10-macos-x86_64.tar.gz` |
| Windows x86_64 | `enclofit-v0.1.10-windows-x86_64.zip` |
| Demo page (offline, any browser) | `enclofit-demo.html` |
| Example parameters + generated STLs | `enclofit-examples.tar.gz` |

```bash
tar -xzf enclofit-v0.1.10-macos-arm64.tar.gz   # or your platform's archive
./enclofit --help
./enclofit --params examples/raspberry-pi.json --out out/raspberry-pi
```

The macOS/Windows binaries are not code-signed or notarized: on macOS,
right-click → Open the first time (or
`xattr -d com.apple.quarantine ./enclofit`); on Windows, SmartScreen may
ask for confirmation. Prefer building from source? `cargo build --release`
(zero dependencies). Every platform binary is built and smoke-tested
(`--help` + example generation) in CI before upload — but the generated
parts are still **not yet physically printed or assembly-verified** (see
status note at the top).

## CLI usage

```bash
cargo build --release
./target/release/enclofit --params examples/raspberry-pi.json --out out/raspberry-pi
./target/release/enclofit --help
```

Exit codes: 0 success (`--help`/`-h` and `--version`/`-V` too); 2 usage / JSON parse / parameter validation error (no files generated); 1 I/O error, internal geometry error, or mesh acceptance failure (also no files). `--params=<path>` / `--out=<prefix>` forms are accepted. Language: add `--lang zh` or `--lang en` anywhere (e.g. `enclofit --lang zh --help`); without it, `LC_ALL` > `LC_MESSAGES` > `LANG` decides (containing `zh` = Chinese, otherwise English). Help, the text report, warnings and errors follow the language; JSON report field names stay English.

## Demo page

`demo/index.html` is a static demo page, Chinese by default with an English toggle in the top-right corner (opens directly in a phone browser) with one-tap presets (Raspberry Pi, ESP32, Arduino Uno, Pi Zero 2 W, Pi Pico / Pico 2, Arduino Nano, large box) that match the CLI examples in `examples/*.json` on every parameter the page exposes (cavity, wall, corner radius, screw hole, vent/cable toggles, cable width; post inset, cable height and vent-slot count are derived by the page, and CI checks the parity): drag sliders for length, width, height, etc., preview the enclosure live, and optionally export a browser-generated STL. Next to the export buttons the page shows each part's mesh summary — watertight single shell, boundary/non-manifold edge counts and volume, computed in the browser with the same definitions as the CLI — and a part that fails is not downloaded. That summary is not the CLI acceptance report; for files with the full report, use the CLI.

## Automated acceptance

"Looks right" is not enough. Parameters are validated before generation, and the meshes are asserted afterwards; every assertion lands in the report's `checks` array (21 checks with vents and cable opening enabled; 20 if either feature is disabled, 19 if both are — a disabled feature collapses to a single `pass: true` check with a "disabled" detail):

1. **Interference & clearance**: post-to-inner-wall clearance ≥0.3, post spacing ≥2, lid screw-hole edge ligament ≥0.8, vent span fits with slot-to-screw-hole ligament ≥1.0, cable opening inside the front-wall straight section with ≥1.5 lintel above it, lip-to-post clearance ≥0.3, lip fits the cavity (0.3 wall clearance, fixed derived value).
2. **Model integrity** (6 checks each for base and lid, prefixed `base_`/`lid_`): `<part>_volume_positive`, `<part>_volume_matches_analytic` (single-shell volume vs analytic volume, relative error ≤1e-6), `<part>_single_manifold_shell` (one edge-connected component; zero boundary, non-manifold and duplicate directed edges), `<part>_euler_characteristic` (χ=V−E+F matches the genus expectation), `<part>_no_degenerate_triangles`, and `<part>_bounding_box` (matching the derived outer dimensions; outer length = inner length + 2 × wall thickness, likewise width). The report's `base.components`/`lid.components` each hold exactly one entry: `base_single_shell` / `lid_single_shell`.
3. **Parameter domain**: single-parameter ranges, unknown keys, and missing required keys are rejected before generation (exit 2). Cavity and wall dimensions are constructed from the parameters and covered indirectly by the bounding-box/volume/clearance assertions, not measured face by face.

Integrated re-test, 2026-12-26: all six example STLs pass `tools/validate_stl.py` (0 boundary edges, 0 non-manifold edges, watertight; χ = 0 for every base and −6/−22/−30 for the esp32/raspberry-pi/large-box lids), PrusaSlicer 2.8.1 `--info` reports `manifold=yes`, `number_of_parts=1` for all six, and the single-shell STLs have been really sliced (data and commands in [`docs/slicing.md`](docs/slicing.md); flipping the lid removes its supports). The parameter sweep `tools/sweep_check.py` passes 230 legal + 26 illegal cases (single-manifold base+lid in 230/230 legal cases; illegal cases exit 2 with zero files), and `cargo test` is 12/12. This proves mesh topology and slicing estimates only: **no real print and no physical assembly verification yet** — fit, strength and warping are unverified, and there is no print-ready claim.

If any assertion fails, generation is reported as failed with the reason — instead of handing you a bad STL to discover at print time. New part families must ship with their own acceptance assertions; see [CONTRIBUTING.md](CONTRIBUTING.md).

## Examples

```bash
./target/release/enclofit --params examples/esp32.json --out out/esp32
./target/release/enclofit --params examples/arduino-uno.json --out out/arduino-uno
./target/release/enclofit --params examples/raspberry-pi-zero-2-w.json --out out/raspberry-pi-zero-2-w
./target/release/enclofit --params examples/raspberry-pi-pico.json --out out/raspberry-pi-pico
./target/release/enclofit --params examples/arduino-nano.json --out out/arduino-nano
./target/release/enclofit --params examples/large-box.json --out out/large-box
./target/release/enclofit --params examples/invalid-wall.json --out out/invalid-wall  # wall 0.5: rejected, exit 2, no files
```

Example dimensions are not a fit promise for any specific board; regenerate with your measured dimensions before printing.

## Roadmap

- **Phase one (current)**: enclosure base + lid, STL export, parameter-domain validation, automated acceptance, demo page.
- **Phase two**: STEP export.
- **Later (candidates, not promised)**: new part families added one at a time as "new template + new acceptance assertions" (see Contributing). A family counts as supported only once its assertions cover it.

## Contributing

**A new part family = a new template.** Want brackets, storage boxes, or other parts? Follow [CONTRIBUTING.md](CONTRIBUTING.md) and submit a template together with its acceptance assertions — templates without assertions will not be merged. Documentation fixes, examples, and demo improvements are equally welcome.

## Size & speed (measured)

- Binary size: 472,912 B (~462 KiB, Linux x86_64, `cargo build --release`, opt-z + LTO + strip, zero dependencies).
- Generation time: ~0.02 s per run (measured locally, acceptance included, Raspberry Pi example parameters).

## Companion tools / 同系列工具

> This project and its companion tools share one set of standards (agent-first: structured parameters / CLI / JSON / `SKILL.md`, tiny measured size, one command to get started, MIT).

- **[pipefit](https://github.com/xiaoyuzhou21/pipefit)** — is your CLI agent-friendly? 16 checks, 100 points, 10 seconds.
- **[unpackvet](https://github.com/xiaoyuzhou21/unpackvet)** — vet a ZIP/TAR archive before you extract it: path traversal, zip bombs, GBK filename mojibake.
- **[sendvet](https://github.com/xiaoyuzhou21/sendvet)** — vet an Office file (docx/xlsx/pptx) for hidden content before you send it.
- **[allowvet](https://github.com/xiaoyuzhou21/allowvet)** — cross-agent allowlist audit: 24 dangerous commands simulated against Claude Code / Codex / Cursor permission rules, blast radius scored.

## License

MIT; see [LICENSE](LICENSE). `Copyright (c) 2026 Alejandro`.
