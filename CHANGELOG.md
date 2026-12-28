# Changelog

## v0.1.10 — 2026-12-28

- 新增板卡预设 `examples/arduino-nano.json`（Arduino Nano 类，板身
  45×18 mm 为公开机械尺寸常见口径；内腔 51×24×16 mm、壁厚 1.6 mm、
  圆角 3 mm、螺丝孔径 2.5 mm、3 散热槽、10×6 mm 线缆口居中于长边
  前壁）。USB 口在短边一端，线缆口不与之对位；插着 USB 线合盖需按
  插头实测改参数。单流形单元测试与 CI 冒烟覆盖。
- 演示页新增一键 Arduino Nano 预设（同内腔；螺丝柱内缩、线缆口高度
  与散热槽数量由页面推导，精确参数以 CLI 示例为准），
  `tools/demo_check.js` 预设/示例逐项一致断言同步扩围。
- New board preset `examples/arduino-nano.json` (Arduino Nano class,
  45x18 mm board per the common published mechanical dimensions;
  cavity 51x24x16 mm, wall 1.6 mm, corner radius 3 mm, screw hole
  2.5 mm, 3 vent slots, 10x6 mm cable opening centred on the long
  front wall). The USB port sits on the short end, so the opening
  does not line up with it; closing the lid with a USB plug inserted
  needs parameters re-measured for that plug. Covered by a
  single-shell unit test, the CI smoke test, a matching demo preset
  and the demo preset/example parity assertion.
- Still not physically printed or device-verified; not claimed
  print-ready. 仍未真打印、未做真机验证，不宣称 print-ready。

## v0.1.9 — 2026-12-28

- 界面中文化：新增 `--lang zh|en`（任意位置，显式优先），未指定时跟随
  locale（`LC_ALL` > `LC_MESSAGES` > `LANG`，含 `zh` 为中文，否则英文）；
  `--help`、人类可读报告、警告与全部错误信息中英双语全覆盖，JSON 报告
  字段名保持英文。演示页中文默认、右上角可切换英文；README 语言行醒目，
  Release 说明与 workflow 模板双语（中文在前）。
- Bilingual interface: new `--lang zh|en` anywhere on the command line
  (explicit wins), otherwise the locale decides (`LC_ALL` >
  `LC_MESSAGES` > `LANG`, containing `zh` means Chinese). Help, the
  human report, warnings and all errors are fully bilingual; JSON
  report field names stay English. Demo page is Chinese by default
  with an English toggle; release notes are bilingual, Chinese first.
- Still not physically printed or device-verified; not claimed
  print-ready. 仍未真打印、未做真机验证，不宣称 print-ready。

## v0.1.8 — 2026-12-28

- Fix: `vent_slot_count` is now range-checked only when vents are
  enabled, matching the cable dimensions. Previously an out-of-range
  count with `vent_enabled: false` (e.g. 99 or -3) warned that the
  count was ignored and then still rejected the box with exit 2,
  contradicting the disabled-feature behaviour documented since
  v0.1.2. Now it warns on stderr and in the report's `warnings`,
  generates without vent slots, and exits 0; the same count with
  vents enabled is still rejected. Covered by a unit test (lid genus
  stays 4, i.e. screw holes only) and two new directed cases in
  `tools/sweep_check.py`.
- Still not physically printed or device-verified; not claimed
  print-ready.

## v0.1.7 — 2026-12-28

- New board preset `examples/raspberry-pi-pico.json` (Raspberry Pi
  Pico / Pico 2 class, 51x21 mm board per the official datasheet;
  Pico W / Pico 2 W share the footprint; cavity 57x27x18 mm, wall
  1.6 mm, corner radius 3 mm, screw hole 2.5 mm, 3 vent slots,
  10x6 mm cable opening centred on the long front wall). The opening
  does not line up with the micro-USB port on the short end — it is
  for power/signal wires leaving through the long wall; closing the
  lid with a USB plug inserted needs parameters re-measured for that
  plug. Covered by a single-shell unit test and the CI smoke test.
- Demo page: matching one-tap Pi Pico / Pico 2 preset (same cavity;
  post inset, cable height and vent-slot count are derived by the
  page, so for exact CLI parameters use the CLI example), checked by
  the `tools/demo_check.js` preset/example parity assertion. The
  preset grid is now an even 3x2, so the large-box preset no longer
  spans the full width.
- Still not physically printed or device-verified; not claimed
  print-ready.

## v0.1.6 — 2026-12-27

- Demo page presets now match the CLI examples: the Raspberry Pi
  (90x62x28 mm cavity, radius 4, 12 mm cable opening), ESP32
  (58x38x20 mm, wall 1.6, vents off) and large-box (160x110x55 mm,
  wall 3, radius 6) one-tap presets previously meant a different box
  in the browser than `examples/raspberry-pi.json` / `esp32.json` /
  `large-box.json` on the CLI. All five presets now agree with their
  CLI example on every parameter the page exposes (cavity, wall,
  corner radius, screw hole, vent/cable toggles, cable width); post
  inset, cable height and vent-slot count are still derived by the
  page, so for exact CLI parameters use the CLI example.
- `tools/demo_check.js` (CI) now asserts that preset/example parity
  field by field, so the two cannot silently drift apart again;
  17 parameter sets watertight.
- Still not physically printed or device-verified; not claimed
  print-ready.

## v0.1.5 — 2026-12-27

- New board preset `examples/raspberry-pi-zero-2-w.json` (Raspberry Pi
  Zero 2 W class, 65x30 mm board per the official product page/brief;
  cavity 71x36x20 mm, wall 1.8 mm, corner radius 3.5 mm, screw hole
  2.5 mm, 4 vent slots, 14x7 mm cable opening centred on the long
  front wall — not aligned to any one connector), covered by a
  single-shell unit test and the CI smoke test.
- Demo page: matching one-tap Pi Zero 2 W preset (same cavity; as with
  the other demo presets, post inset and cable height are derived by
  the page, so for exact CLI parameters use the CLI example); the
  large-box preset now spans the full preset-grid width.
  `tools/demo_check.js` covers it via the preset/button parity check.
- Still not physically printed or device-verified; not claimed
  print-ready.

## v0.1.4 — 2026-12-27

- Demo page: new one-tap Arduino Uno preset (cavity 74x59x32 mm, wall
  2 mm, corner radius 4 mm, screw hole 3 mm, 14 mm cable opening),
  matching the cavity of `examples/arduino-uno.json`; the preset grid
  is now 2x2. As with the other demo presets, post inset and cable
  height are derived by the page, so for exact CLI parameters use the
  CLI example.
- `tools/demo_check.js` (CI) now also asserts that preset buttons and
  `PRESETS` entries match one-to-one and that every preset validates
  (previously an invalid preset would have been silently skipped);
  16 parameter sets watertight.
- Still not physically printed or device-verified; not claimed
  print-ready.

## v0.1.3 — 2026-12-27

- Demo page (`demo/index.html`, issue #2): each export button now has a
  per-part mesh acceptance summary next to it — watertight single shell,
  boundary/non-manifold edge counts, volume and triangle count —
  computed in the browser with the same definitions as the CLI
  (vertices quantized at STL print precision). The summary recomputes
  debounced after slider changes, a part that fails is not downloaded,
  and the export click re-verifies the exact mesh being downloaded.
- New `tools/demo_check.js` (no dependencies) runs in CI: all demo
  presets plus a curated parameter sweep must be watertight for both
  parts.
- Still not physically printed or device-verified; not claimed
  print-ready. The demo summary is not the CLI acceptance report.

## v0.1.2 — 2026-12-27

- Parameters for a disabled feature no longer pass silently: giving
  `vent_slot_count` (non-zero) with `vent_enabled: false`, or any of
  `cable_width`/`cable_height`/`cable_position` with
  `cable_enabled: false`, now warns on stderr (`warning: ...`) and in
  the report's `warnings` array (previously always empty), since the
  values were echoed in `params` while the feature was not generated.
  Disabling a feature on its own, or `vent_slot_count: 0`, does not
  warn. Exit code stays 0 and geometry is unchanged.
- A UTF-8 BOM at the start of the params file (common from Windows
  editors) is tolerated instead of failing with "expected '{'".
- Still not physically printed or device-verified; not claimed
  print-ready.

## v0.1.1 — 2026-12-27

- CLI argument parsing is stricter: a repeated `--params`/`--out` is a
  usage error instead of silently overwriting the first value, empty
  values and a forgotten value before the next flag are rejected,
  `--help`/`--version` must stand alone, and unknown flags suggest the
  closest known flag (e.g. `--param` → `--params`). All usage errors
  exit 2 and write no files. `--version` is now listed in `--help`.
- New board preset `examples/arduino-uno.json` (Uno-class cavity
  74×59×32 mm, sizing basis in its `_comment`), covered by a
  single-shell unit test and the CI smoke test.
- Still not physically printed or device-verified; not claimed
  print-ready.

## v0.1.0 — 2026-12-26

First public release.

- Parametric electronics enclosure generator: base box + lid with locating
  lip, screw posts/holes, optional vent slots and cable opening.
- Each part is exported as a single closed manifold STL shell
  (0 boundary edges, 0 non-manifold edges), verified across a
  230-combination parameter sweep; 26 invalid combinations are rejected
  with exit code 2 and no files written.
- JSON parameter input, JSON/text acceptance report, exit codes 0/1/2.
- `SKILL.md` agent interface and a single-file offline demo page.
- Sliced successfully with PrusaSlicer 2.8.1 (all parts `manifold=yes`,
  `number_of_parts=1`); see `docs/slicing.md`.
- Not yet physically printed or device-verified; not claimed print-ready.
