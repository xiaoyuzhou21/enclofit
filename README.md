# Enclofit — parametric electronics enclosure generator

> **改两个数字，按你的板子尺寸生成外壳。**
> **Change two numbers, generate a case sized to your board.**

> ⚠️ **状态：v0.1.0 首版。** 二进制与 crate 名为 `enclofit`。命令行接口以 `enclofit --help` 的实际输出为准。本文不包含任何用户数、星标数数据；体积/耗时为本机实测（见文末）。尚未真打印、未做真机验证，不宣称 print-ready。
>
> ⚠️ **Status: v0.1.0 first release.** The binary and crate are named `enclofit`; `enclofit --help` is the source of truth. No user/star claims are made; size/timing figures are local measurements (see below). Not yet physically printed or device-verified; not claimed print-ready.

---

## 中文

### 这是什么

一个**窄垂直**的参数化生成器：只做一类零件，把它做对。

当前唯一承诺、且经过自动验收的零件族是：

- **电子外壳：底盒 + 上盖**（electronics enclosure: base box + lid）

你给出电路板（或被装物体）的长、宽（就是标题里那“两个数字”），再按需调整高度、壁厚、间隙等参数，工具生成 STL，并自动验收生成结果。当前几何实况：CLI 导出的底盒与上盖各是**真单壳直构的单一闭合流形壳**（单边连通分量、边界边 0、非流形边 0，不靠切片器 union；2026-12-26 整合复测见下文与 [`docs/slicing.md`](docs/slicing.md)）。但**尚未真打印、未做实物装配验证**，不宣称已验证打印配合/强度，也不宣称 print-ready；打印前仍请在切片软件按自家打印机复核，盖板建议翻面打印。

### 这不是什么

- ❌ 不是通用 CAD，不替代 FreeCAD / Fusion / OpenSCAD 的完整建模能力。
- ❌ 不是 text-to-CAD：不接受一句话描述生成任意零件。
- ❌ 不承诺任意形状。超出已验证零件族的几何，不在当前范围内。
- ⏳ STEP 导出是**第二期**计划；当前只导出 STL。

范围窄是刻意的：零件族越窄，参数域越能被完整约束和自动验证，生成失败（尺寸悄悄不对、壁太薄、盖子扣不上）就越少。

### 功能

- 参数化生成电子外壳底盒与上盖（ASCII STL，每件为单一闭合流形壳/水密网格；未真打印验证配合与强度）。
- 参数域校验：超出安全范围的参数（如壁厚过薄、圆角大于壁厚允许值）会被拒绝并说明原因，而不是生成一个坏模型。
- 自动验收：参数校验 + 生成后网格断言（见下文），任一不过则以非零状态码退出且不生成文件，不静默产出坏文件。
- 演示页：浏览器里拖动滑杆改参数、实时预览（见 `demo/index.html`）。
- 示例参数预设：见 `examples/`。

### 双入口：人用 / AI 用

本工具按 agent-first 设计，同一套结构化参数、两个入口：

- **人用**：手机（或桌面）浏览器打开演示页 `demo/index.html`，拖动滑杆改参数、实时预览外壳形状；也可直接在演示页导出浏览器端生成的 STL（不经 CLI 验收报告覆盖，打印前请在切片软件复核），或用 CLI 生成带验收报告的文件。
- **AI 用**：AI agent 先读 [`SKILL.md`](SKILL.md)，把参数写成结构化 JSON 参数文件，一条命令调用 CLI 生成，并按验收报告与退出码判断成败、按 stderr 逐条错误说明修正重试（错误行以 `error:` 开头，没有 `fix:` 前缀）。接口为 CLI + JSON + `SKILL.md`；当前不提供 MCP 封装（适合时再考虑，不预先承诺）。

### 参数表

参数写在 JSON 文件里（见 `examples/`），单位毫米（mm）。`_` 开头的键（如 `_comment`）是元数据，会被忽略。

| JSON 键 | 说明 | 示例 |
|---|---|---|
| `inner_length` / `inner_width` / `inner_height` | 内腔长/宽/高（净尺寸，必填；20–300 / 20–300 / 8–300） | `90` / `62` / `28` |
| `wall_thickness` | 壁厚（必填，1.2–6） | `2.0` |
| `corner_radius` | 外圆角半径（默认 4.0；`0`=直角，或 ≥壁厚且 ≤min(内长,内宽)/2） | `4.0` |
| `screw_hole_diameter` / `screw_post_inset` | 螺丝孔径（默认 3.0，1.5–6）/ 螺丝柱中心距相邻两内壁面的距离（默认 5.0） | `3.0` / `6.0` |
| `vent_enabled` / `vent_slot_count` | 盖面散热槽开关 / 槽数（**默认 `true` / 6**，槽数 0–24） | `true` / `8` |
| `cable_enabled` / `cable_width` / `cable_height` / `cable_position` | 线缆口开关/宽/高/中心沿内长位置（**默认 `true` / 12 / 6 / 内长/2**，居中=内长/2） | `true` / `12` / `8` / `45` |

> ⚠️ 只给必填四项时，散热槽与线缆口**默认开启**。不想要就显式写 `"vent_enabled": false, "cable_enabled": false`。完整默认值与合法范围见 [`SKILL.md`](SKILL.md) 参数表。

### CLI 用法

```bash
cargo build --release
./target/release/enclofit --params examples/raspberry-pi.json --out out/raspberry-pi
# 生成 out/raspberry-pi-base.stl、-lid.stl、-report.json、-report.txt
./target/release/enclofit --help
```

退出码：0 成功（`--help`/`-h`、`--version`/`-V` 亦为 0）；2 用法/JSON 解析/参数校验错误（不生成文件）；1 I/O 错误、内部几何错误或网格验收失败（同样不生成文件）。非法参数逐条以 `error:` 打到 stderr 并给出修正方向。`--params`/`--out` 也接受 `--params=<path>` 写法。

### 演示页

`demo/index.html` 是静态演示页（手机浏览器可直接打开）：拖动滑杆调整长、宽、高度等参数，实时预览外壳形状，也可导出浏览器端生成的 STL；该导出不经 CLI 验收报告覆盖。需要带验收报告的文件时用 CLI 生成。

### 自动验收说明

生成不是“看起来像”就算数。每次生成前先做参数域与跨参数校验，生成后再对网格逐条断言，全部写进验收报告的 `checks` 数组（散热+线缆全开启时共 21 项；散热或线缆任一禁用时 20 项、两者都禁用时 19 项，禁用功能只保留一项 `pass: true` 并注明已禁用）。实际断言包括：

1. **干涉与间隙**：螺丝柱-内壁间隙 ≥0.3、柱间间隙 ≥2、盖面螺丝孔边距 ≥0.8、散热槽跨度适配且槽-螺丝孔韧带 ≥1.0、线缆口不出前墙直段且上方韧带 ≥1.5、定位唇-螺丝柱间隙 ≥0.3、定位唇入腔（唇外表面与内腔壁间隙 0.3，派生固定值）。
2. **模型完整性**（底盒/上盖各 6 项，`base`/`lid` 前缀）：`<part>_volume_positive`、`<part>_volume_matches_analytic`（单壳体积与解析体积对表，相对误差 ≤1e-6）、`<part>_single_manifold_shell`（单边连通分量、边界边/非流形边/同向重复边均为 0）、`<part>_euler_characteristic`（χ=V−E+F 与亏格期望一致）、`<part>_no_degenerate_triangles`、`<part>_bounding_box`（与派生外形尺寸一致；外长 = 内长 + 2 × 壁厚，外宽同理）。报告 `base.components`/`lid.components` 各只有一项：`base_single_shell` / `lid_single_shell`。
3. **参数域**：内腔/壁厚等单参数范围与未知键、缺必填项在生成前拦截（exit 2）。注意：内腔净尺寸与壁厚本身是按参数构造的，验收靠包围盒/体积/间隙断言间接覆盖，并非对内腔逐面实测。

2026-12-26 整合复测：三组示例六个 STL 过 `tools/validate_stl.py` 全 PASS（边界边 0、非流形边 0、水密；χ 底盒均为 0，上盖 esp32/raspberry-pi/large-box 分别为 −6/−22/−30），PrusaSlicer 2.8.1 `--info` 六件均为 `manifold=yes`、`number_of_parts=1`，并已实切单壳版 STL（数据与命令见 [`docs/slicing.md`](docs/slicing.md)；盖板翻面后支撑消失）。参数扫测 `tools/sweep_check.py` 230 组合法 + 26 组非法全过（合法组底/盖单流形 230/230，非法组 exit 2 且零文件），`cargo test` 9/9。以上只证明网格拓扑与切片估算；**未真打印、未实物装配验证**，打印配合、强度、翘曲均未验证，不宣称 print-ready。

任何一条断言失败，生成即被判定失败并报告原因，而不是把坏 STL 交给你去打印时才发现。新增零件族时必须同步新增对应的验收断言，见 [CONTRIBUTING.md](CONTRIBUTING.md)。

### 示例

```bash
./target/release/enclofit --params examples/esp32.json --out out/esp32
./target/release/enclofit --params examples/large-box.json --out out/large-box
./target/release/enclofit --params examples/invalid-wall.json --out out/invalid-wall  # 壁厚 0.5，预期被拦截、退出码 2、不生成文件
```

示例尺寸非针对具体开发板的适配承诺，打印前按实物尺寸改参数重新生成。

### 路线图

- **第一期（当前）**：电子外壳底盒 + 上盖、STL 导出、参数域校验、自动验收、演示页。
- **第二期**：STEP 导出。
- **之后（候选，未承诺）**：新的零件族以“新模板 + 新验收断言”的方式逐个加入（见贡献入口）；每个新零件族在通过验收断言覆盖之前不算“已支持”。

### 贡献

**新零件族 = 新模板。** 想让它支持支架、收纳盒或其他零件？请按 [CONTRIBUTING.md](CONTRIBUTING.md) 的流程提交一个新模板，并附带该零件族的验收断言——没有断言的模板不会被合并。文档修正、示例补充、演示页改进同样欢迎。

### 体积与速度（实测）

- 二进制体积：472,912 B（约 462 KiB，Linux x86_64，`cargo build --release`，opt-z+LTO+strip，零依赖）。
- 生成耗时：约 0.02 s/次（本机实测，含验收，树莓派示例参数）。

### 同系列工具 / Companion tools

> 本项目与同系列工具共享同一套标准（agent-first：结构化参数 / CLI / JSON / `SKILL.md`、极小体积实测、一条命令上手、MIT）。同系列的 **pipefit**（agent CLI 体检）已发布；**unpackvet**（解压前体检）coming soon。

- 同系列：**[pipefit](https://github.com/xiaoyuzhou21/pipefit)** — agent CLI 体检工具
- 同系列：**unpackvet** — 压缩包解压前体检工具（coming soon）

### 许可

MIT 许可，见 [LICENSE](LICENSE)。`Copyright (c) 2026 Alejandro`。

---

## English

### What this is

A **narrow, vertical** parametric generator: it makes one family of parts, and tries to make it correctly.

The only part family currently promised — and covered by automated acceptance checks — is:

- **Electronics enclosure: base box + lid**

Give it the length and width of your board (the "two numbers" in the tagline), adjust height, wall thickness, clearance, and so on as needed, and it generates STL files with an automated acceptance report. Current geometry, stated plainly: each CLI part (base and lid) is **directly constructed as a single closed manifold shell** (one edge-connected component, zero boundary and non-manifold edges; no slicer-side union required — integrated re-test 2026-12-26, see below and [`docs/slicing.md`](docs/slicing.md)). It is **not yet verified on a real printer or by physical assembly**, so fit and strength are unverified and we do not claim print-ready. Check the model in your slicer for your printer before printing; print the lid flipped.

### What this is not

- ❌ Not a general-purpose CAD tool; it does not replace FreeCAD / Fusion / OpenSCAD.
- ❌ Not text-to-CAD: it does not turn a sentence into an arbitrary part.
- ❌ No promise of arbitrary shapes. Geometry outside the verified part family is out of scope.
- ⏳ STEP export is planned for **phase two**; STL only for now.

The narrow scope is deliberate: the narrower the part family, the more completely its parameter domain can be constrained and automatically verified, and the fewer silent failures (wrong dimensions, walls too thin, a lid that won't fit).

### Features

- Parametric generation of an enclosure base box and lid (ASCII STL; each part is a single closed manifold / watertight mesh; print fit and strength not yet verified).
- Parameter-domain validation: out-of-range parameters (e.g. walls too thin, corner radius larger than the wall allows) are rejected with an explanation instead of producing a broken model.
- Automated acceptance: parameter validation plus post-generation mesh assertions (see below); on any failure the tool exits non-zero and writes no files, rather than silently emitting a bad model.
- Demo page: drag sliders in the browser, preview live, and optionally export a browser-generated STL (not covered by the CLI acceptance report; see `demo/index.html`).
- Example parameter presets: see `examples/`.

### Two entry points: humans / AI agents

Designed agent-first: one set of structured parameters, two entry points.

- **For humans**: open the demo page `demo/index.html` in a phone (or desktop) browser, drag sliders to change parameters and preview the enclosure live; you can also export a browser-generated STL there (not covered by the CLI acceptance report), or generate files with an acceptance report via the CLI.
- **For AI agents**: the agent reads [`SKILL.md`](SKILL.md), writes the parameters as a structured JSON file, runs one CLI command, and judges success by the acceptance report and exit code, retrying per the per-line `error:` messages on stderr (there is no `fix:` prefix). The interface is CLI + JSON + `SKILL.md`; no MCP wrapper is provided at this time (to be considered if and when it fits — not promised).

### Parameters

Parameters live in a JSON file (see `examples/`), in millimetres. Keys starting with `_` (e.g. `_comment`) are metadata and ignored. Required (no defaults): `inner_length` (20–300), `inner_width` (20–300), `inner_height` (8–300), `wall_thickness` (1.2–6). Optional with defaults: `corner_radius` (4.0; 0 = sharp, or ≥ wall and ≤ min(inner_length, inner_width)/2), `screw_hole_diameter` (3.0), `screw_post_inset` (5.0), `vent_enabled` (**true**), `vent_slot_count` (**6**, 0–24), `cable_enabled` (**true**), `cable_width` (12), `cable_height` (6), `cable_position` (inner_length/2; centre along inner length). ⚠️ With only the four required keys, vents and the cable opening are **on by default** — set `"vent_enabled": false, "cable_enabled": false` to turn them off. Full schema in [`SKILL.md`](SKILL.md).

### CLI usage

```bash
cargo build --release
./target/release/enclofit --params examples/raspberry-pi.json --out out/raspberry-pi
./target/release/enclofit --help
```

Exit codes: 0 success (`--help`/`-h` and `--version`/`-V` too); 2 usage / JSON parse / parameter validation error (no files generated); 1 I/O error, internal geometry error, or mesh acceptance failure (also no files). `--params=<path>` / `--out=<prefix>` forms are accepted.

### Demo page

`demo/index.html` is a static demo page (opens directly in a phone browser): drag sliders for length, width, height, etc., preview the enclosure live, and optionally export a browser-generated STL (not covered by the CLI acceptance report). For files with an acceptance report, use the CLI.

### Automated acceptance

"Looks right" is not enough. Parameters are validated before generation, and the meshes are asserted afterwards; every assertion lands in the report's `checks` array (21 checks with vents and cable opening enabled; 20 if either feature is disabled, 19 if both are — a disabled feature collapses to a single `pass: true` check with a "disabled" detail):

1. **Interference & clearance**: post-to-inner-wall clearance ≥0.3, post spacing ≥2, lid screw-hole edge ligament ≥0.8, vent span fits with slot-to-screw-hole ligament ≥1.0, cable opening inside the front-wall straight section with ≥1.5 lintel above it, lip-to-post clearance ≥0.3, lip fits the cavity (0.3 wall clearance, fixed derived value).
2. **Model integrity** (6 checks each for base and lid, prefixed `base_`/`lid_`): `<part>_volume_positive`, `<part>_volume_matches_analytic` (single-shell volume vs analytic volume, relative error ≤1e-6), `<part>_single_manifold_shell` (one edge-connected component; zero boundary, non-manifold and duplicate directed edges), `<part>_euler_characteristic` (χ=V−E+F matches the genus expectation), `<part>_no_degenerate_triangles`, and `<part>_bounding_box` (matching the derived outer dimensions; outer length = inner length + 2 × wall thickness, likewise width). The report's `base.components`/`lid.components` each hold exactly one entry: `base_single_shell` / `lid_single_shell`.
3. **Parameter domain**: single-parameter ranges, unknown keys, and missing required keys are rejected before generation (exit 2). Cavity and wall dimensions are constructed from the parameters and covered indirectly by the bounding-box/volume/clearance assertions, not measured face by face.

Integrated re-test, 2026-12-26: all six example STLs pass `tools/validate_stl.py` (0 boundary edges, 0 non-manifold edges, watertight; χ = 0 for every base and −6/−22/−30 for the esp32/raspberry-pi/large-box lids), PrusaSlicer 2.8.1 `--info` reports `manifold=yes`, `number_of_parts=1` for all six, and the single-shell STLs have been really sliced (data and commands in [`docs/slicing.md`](docs/slicing.md); flipping the lid removes its supports). The parameter sweep `tools/sweep_check.py` passes 230 legal + 26 illegal cases (single-manifold base+lid in 230/230 legal cases; illegal cases exit 2 with zero files), and `cargo test` is 9/9. This proves mesh topology and slicing estimates only: **no real print and no physical assembly verification yet** — fit, strength and warping are unverified, and there is no print-ready claim.

If any assertion fails, generation is reported as failed with the reason — instead of handing you a bad STL to discover at print time. New part families must ship with their own acceptance assertions; see [CONTRIBUTING.md](CONTRIBUTING.md).

### Examples

```bash
./target/release/enclofit --params examples/esp32.json --out out/esp32
./target/release/enclofit --params examples/large-box.json --out out/large-box
./target/release/enclofit --params examples/invalid-wall.json --out out/invalid-wall  # wall 0.5: rejected, exit 2, no files
```

Example dimensions are not a fit promise for any specific board; regenerate with your measured dimensions before printing.

### Roadmap

- **Phase one (current)**: enclosure base + lid, STL export, parameter-domain validation, automated acceptance, demo page.
- **Phase two**: STEP export.
- **Later (candidates, not promised)**: new part families added one at a time as "new template + new acceptance assertions" (see Contributing). A family counts as supported only once its assertions cover it.

### Contributing

**A new part family = a new template.** Want brackets, storage boxes, or other parts? Follow [CONTRIBUTING.md](CONTRIBUTING.md) and submit a template together with its acceptance assertions — templates without assertions will not be merged. Documentation fixes, examples, and demo improvements are equally welcome.

### Size & speed (measured)

- Binary size: 472,912 B (~462 KiB, Linux x86_64, `cargo build --release`, opt-z + LTO + strip, zero dependencies).
- Generation time: ~0.02 s per run (measured locally, acceptance included, Raspberry Pi example parameters).

### Companion tools / 同系列工具

> This project and its companion tools share one set of standards (agent-first: structured parameters / CLI / JSON / `SKILL.md`, tiny measured size, one command to get started, MIT). **pipefit** (agent CLI health check) is released; **unpackvet** (pre-extraction archive check) is coming soon.

- Companion: **[pipefit](https://github.com/xiaoyuzhou21/pipefit)** — agent CLI health-check tool
- Companion: **unpackvet** — pre-extraction archive checker (coming soon)

### License

MIT; see [LICENSE](LICENSE). `Copyright (c) 2026 Alejandro`.
