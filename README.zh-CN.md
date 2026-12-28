🌐 **语言 / Language：[简体中文](README.zh-CN.md) | [English](README.md)**

# Enclofit — 参数化电子外壳生成器

> 🎲 **硬件玩具 / 独立趣味项目**：这是个独立的趣味项目，与主线工具叙事切割，不并入主线工具线。

> **改两个数字，按你的板子尺寸生成外壳。**

[![CI](https://img.shields.io/github/actions/workflow/status/xiaoyuzhou21/enclofit/ci.yml?branch=main&label=CI)](https://github.com/xiaoyuzhou21/enclofit/actions)
[![Release](https://img.shields.io/github/v/release/xiaoyuzhou21/enclofit)](https://github.com/xiaoyuzhou21/enclofit/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**约 462 KiB · 零依赖 · 21 项验收检查 · 约 0.02 秒/次。** 安装：下载 [Release 二进制](https://github.com/xiaoyuzhou21/enclofit/releases)（Linux/macOS/Windows），或 `git clone https://github.com/xiaoyuzhou21/enclofit && cd enclofit && cargo build --release`

> ⚠️ **状态：v0.1.10。** 二进制与 crate 名为 `enclofit`。命令行接口以 `enclofit --help` 的实际输出为准。本文不包含任何用户数、星标数数据；体积/耗时为本机实测（见文末）。尚未真打印、未做真机验证，不宣称 print-ready。

---


**不想用命令行？** 有[桌面 App](https://github.com/xiaoyuzhou21/enclofit/releases/tag/app-v0.1.10)：填参数点一下生成外壳 STL（macOS 双架构 .dmg / Windows setup.exe / Linux .deb 与 AppImage，未签名，首次打开方式见 Release 说明）。下面的 tar.gz/zip 是命令行版，给终端和 AI agent 用。

## 安装（一键 / 让 AI 装 / 手动）

macOS / Linux 一行搞定（自动识别系统、校验 SHA256、装到 `~/.local/bin`，不用 sudo）：

```sh
curl -fsSL https://raw.githubusercontent.com/xiaoyuzhou21/enclofit/main/install.sh | sh
```

Windows PowerShell：

```powershell
irm https://raw.githubusercontent.com/xiaoyuzhou21/enclofit/main/install.ps1 | iex
```

> 不放心 `curl | sh` 很正常：脚本很短，先打开 [install.sh](install.sh) 看完再跑，或者到 [Releases](https://github.com/xiaoyuzhou21/enclofit/releases) 手动下载对应系统的包并核对 `SHA256SUMS.txt`。装好后运行 `enclofit --version` 验证。

**让 AI 帮你装**——把这一句话复制给你的 AI agent：

> 请帮我安装 enclofit：从 https://github.com/xiaoyuzhou21/enclofit 的最新 Release 下载适合我系统的版本，校验 SHA256，装到 PATH 并运行 `enclofit --version` 验证，装好告诉我怎么用（一句话：按 JSON 参数生成电子外壳 STL：`enclofit --help`）。

有 Rust 工具链也可以从 [crates.io](https://crates.io/crates/enclofit) 装：`cargo install enclofit`

## 这是什么

一个**窄垂直**的参数化生成器：只做一类零件，把它做对。

当前唯一承诺、且经过自动验收的零件族是：

- **电子外壳：底盒 + 上盖**（electronics enclosure: base box + lid）

你给出电路板（或被装物体）的长、宽（就是标题里那“两个数字”），再按需调整高度、壁厚、间隙等参数，工具生成 STL，并自动验收生成结果。当前几何实况：CLI 导出的底盒与上盖各是**真单壳直构的单一闭合流形壳**（单边连通分量、边界边 0、非流形边 0，不靠切片器 union；2026-12-26 整合复测见下文与 [`docs/slicing.md`](docs/slicing.md)）。但**尚未真打印、未做实物装配验证**，不宣称已验证打印配合/强度，也不宣称 print-ready；打印前仍请在切片软件按自家打印机复核，盖板建议翻面打印。

## 这不是什么

- ❌ 不是通用 CAD，不替代 FreeCAD / Fusion / OpenSCAD 的完整建模能力。
- ❌ 不是 text-to-CAD：不接受一句话描述生成任意零件。
- ❌ 不承诺任意形状。超出已验证零件族的几何，不在当前范围内。
- ⏳ STEP 导出是**第二期**计划；当前只导出 STL。

范围窄是刻意的：零件族越窄，参数域越能被完整约束和自动验证，生成失败（尺寸悄悄不对、壁太薄、盖子扣不上）就越少。

## 功能

- 参数化生成电子外壳底盒与上盖（ASCII STL，每件为单一闭合流形壳/水密网格；未真打印验证配合与强度）。
- 参数域校验：超出安全范围的参数（如壁厚过薄、圆角大于壁厚允许值）会被拒绝并说明原因，而不是生成一个坏模型。
- 自动验收：参数校验 + 生成后网格断言（见下文），任一不过则以非零状态码退出且不生成文件，不静默产出坏文件。
- 演示页：浏览器里拖动滑杆改参数、实时预览，导出按钮旁逐件显示网格验收摘要（水密、边界/非流形边、体积），未通过不下载（见 `demo/index.html`）。
- 示例参数预设：见 `examples/`。
- 中英双语界面：命令行任意位置加 `--lang zh|en` 显式指定优先；未指定时跟随系统语言环境（`LC_ALL` > `LC_MESSAGES` > `LANG`，含 `zh` 为中文，否则英文）。帮助、报告与错误信息随语言切换；JSON 报告字段名保持英文。演示页中文默认，右上角可切换英文。

## 双入口：人用 / AI 用

本工具按 agent-first 设计，同一套结构化参数、两个入口：

- **人用**：手机（或桌面）浏览器打开演示页 `demo/index.html`，拖动滑杆改参数、实时预览外壳形状；也可直接在演示页导出浏览器端生成的 STL（导出按钮旁有逐件水密/边界边/体积摘要，未通过不下载；不经 CLI 验收报告覆盖，打印前请在切片软件复核），或用 CLI 生成带验收报告的文件。
- **AI 用**：AI agent 先读 [`SKILL.md`](SKILL.md)，把参数写成结构化 JSON 参数文件，一条命令调用 CLI 生成，并按验收报告与退出码判断成败、按 stderr 逐条错误说明修正重试（错误行以 `error:` 开头，没有 `fix:` 前缀）。接口为 CLI + JSON + `SKILL.md`；当前不提供 MCP 封装（适合时再考虑，不预先承诺）。

## 参数表

参数写在 JSON 文件里（见 `examples/`），单位毫米（mm）。`_` 开头的键（如 `_comment`）是元数据，会被忽略。

| JSON 键 | 说明 | 示例 |
|---|---|---|
| `inner_length` / `inner_width` / `inner_height` | 内腔长/宽/高（净尺寸，必填；20–300 / 20–300 / 8–300） | `90` / `62` / `28` |
| `wall_thickness` | 壁厚（必填，1.2–6） | `2.0` |
| `corner_radius` | 外圆角半径（默认 4.0；`0`=直角，或 ≥壁厚且 ≤min(内长,内宽)/2） | `4.0` |
| `screw_hole_diameter` / `screw_post_inset` | 螺丝孔径（默认 3.0，1.5–6）/ 螺丝柱中心距相邻两内壁面的距离（默认 5.0） | `3.0` / `6.0` |
| `vent_enabled` / `vent_slot_count` | 盖面散热槽开关 / 槽数（**默认 `true` / 6**，槽数启用时 1–24，关闭时忽略并警告） | `true` / `8` |
| `cable_enabled` / `cable_width` / `cable_height` / `cable_position` | 线缆口开关/宽/高/中心沿内长位置（**默认 `true` / 12 / 6 / 内长/2**，居中=内长/2） | `true` / `12` / `8` / `45` |

> ⚠️ 只给必填四项时，散热槽与线缆口**默认开启**。不想要就显式写 `"vent_enabled": false, "cable_enabled": false`。功能已关闭却又填了该功能的参数（如 `vent_enabled: false` 还给 `vent_slot_count`）仍按关闭生成，但会在 stderr 和报告 `warnings` 里警告，不再静默回显误导；参数文件带 UTF-8 BOM 也可正常读取。完整默认值与合法范围见 [`SKILL.md`](SKILL.md) 参数表。

## 安装 / 下载

Linux、macOS、Windows 的预编译二进制都附在每个
[GitHub Release](https://github.com/xiaoyuzhou21/enclofit/releases)
里（当前 v0.1.10）。每个压缩包内含 `enclofit` 二进制（Windows 为
`enclofit.exe`）、中英文 README、MIT 许可证与 `examples/` 示例参数。
下载后可用同一 Release 的 `SHA256SUMS.txt` 校验
（`sha256sum -c SHA256SUMS.txt`）。

| 平台 | 资产 |
|---|---|
| Linux x86_64 | `enclofit-v0.1.10-linux-x86_64.tar.gz` |
| Linux arm64 | `enclofit-v0.1.10-linux-arm64.tar.gz` |
| macOS Apple Silicon（arm64） | `enclofit-v0.1.10-macos-arm64.tar.gz` |
| macOS Intel（x86_64） | `enclofit-v0.1.10-macos-x86_64.tar.gz` |
| Windows x86_64 | `enclofit-v0.1.10-windows-x86_64.zip` |
| 演示页（离线，任意浏览器） | `enclofit-demo.html` |
| 示例参数 + 已生成 STL | `enclofit-examples.tar.gz` |

```bash
tar -xzf enclofit-v0.1.10-macos-arm64.tar.gz   # 或你平台对应的包
./enclofit --help
./enclofit --params examples/raspberry-pi.json --out out/raspberry-pi
```

macOS/Windows 二进制未做代码签名/公证：macOS 首次运行请右键 → 打开
（或 `xattr -d com.apple.quarantine ./enclofit`）；Windows 上 SmartScreen
可能弹窗确认。也可以源码构建：`cargo build --release`（零依赖）。
各平台二进制上传前都在 CI 真跑 test 与冒烟（`--help` + 示例生成）——但
生成的零件仍**尚未真打印、未做实物装配验证**（见文首状态说明）。

## CLI 用法

```bash
cargo build --release
./target/release/enclofit --params examples/raspberry-pi.json --out out/raspberry-pi
# 生成 out/raspberry-pi-base.stl、-lid.stl、-report.json、-report.txt
./target/release/enclofit --help
```

退出码：0 成功（`--help`/`-h`、`--version`/`-V` 亦为 0）；2 用法/JSON 解析/参数校验错误（不生成文件）；1 I/O 错误、内部几何错误或网格验收失败（同样不生成文件）。非法参数逐条打到 stderr 并给出修正方向（中文模式以 `错误:` 开头，英文模式以 `error:` 开头）。`--params`/`--out` 也接受 `--params=<path>` 写法。语言：在任意位置加 `--lang zh` 或 `--lang en`（如 `enclofit --lang zh --help`）；未指定时按 `LC_ALL` > `LC_MESSAGES` > `LANG` 跟随系统语言环境（含 `zh` 为中文，否则英文）。帮助、文本报告、警告与错误随语言切换；JSON 报告字段名保持英文。

## 演示页

`demo/index.html` 是静态演示页，中文默认、右上角可切换英文（手机浏览器可直接打开），带一键预设（树莓派、ESP32、Arduino Uno、Pi Zero 2 W、Pi Pico / Pico 2、Arduino Nano、大盒），在演示页暴露的全部参数（内腔、壁厚、圆角、螺丝孔径、散热/线缆开关、线缆口宽度）上与 CLI 示例 `examples/*.json` 一致（螺丝柱内缩、线缆口高度、散热槽数量由页面自动确定，CI 逐项比对防漂移）：拖动滑杆调整长、宽、高度等参数，实时预览外壳形状，也可导出浏览器端生成的 STL。导出按钮旁逐件显示网格验收摘要——水密单壳、边界/非流形边数与体积，浏览器端按与 CLI 相同口径计算，未通过的单件不下载。该摘要不等于 CLI 验收报告；需要带完整验收报告的文件时用 CLI 生成。

## 自动验收说明

生成不是“看起来像”就算数。每次生成前先做参数域与跨参数校验，生成后再对网格逐条断言，全部写进验收报告的 `checks` 数组（散热+线缆全开启时共 21 项；散热或线缆任一禁用时 20 项、两者都禁用时 19 项，禁用功能只保留一项 `pass: true` 并注明已禁用）。实际断言包括：

1. **干涉与间隙**：螺丝柱-内壁间隙 ≥0.3、柱间间隙 ≥2、盖面螺丝孔边距 ≥0.8、散热槽跨度适配且槽-螺丝孔韧带 ≥1.0、线缆口不出前墙直段且上方韧带 ≥1.5、定位唇-螺丝柱间隙 ≥0.3、定位唇入腔（唇外表面与内腔壁间隙 0.3，派生固定值）。
2. **模型完整性**（底盒/上盖各 6 项，`base`/`lid` 前缀）：`<part>_volume_positive`、`<part>_volume_matches_analytic`（单壳体积与解析体积对表，相对误差 ≤1e-6）、`<part>_single_manifold_shell`（单边连通分量、边界边/非流形边/同向重复边均为 0）、`<part>_euler_characteristic`（χ=V−E+F 与亏格期望一致）、`<part>_no_degenerate_triangles`、`<part>_bounding_box`（与派生外形尺寸一致；外长 = 内长 + 2 × 壁厚，外宽同理）。报告 `base.components`/`lid.components` 各只有一项：`base_single_shell` / `lid_single_shell`。
3. **参数域**：内腔/壁厚等单参数范围与未知键、缺必填项在生成前拦截（exit 2）。注意：内腔净尺寸与壁厚本身是按参数构造的，验收靠包围盒/体积/间隙断言间接覆盖，并非对内腔逐面实测。

2026-12-26 整合复测：三组示例六个 STL 过 `tools/validate_stl.py` 全 PASS（边界边 0、非流形边 0、水密；χ 底盒均为 0，上盖 esp32/raspberry-pi/large-box 分别为 −6/−22/−30），PrusaSlicer 2.8.1 `--info` 六件均为 `manifold=yes`、`number_of_parts=1`，并已实切单壳版 STL（数据与命令见 [`docs/slicing.md`](docs/slicing.md)；盖板翻面后支撑消失）。参数扫测 `tools/sweep_check.py` 230 组合法 + 26 组非法全过（合法组底/盖单流形 230/230，非法组 exit 2 且零文件），`cargo test` 12/12。以上只证明网格拓扑与切片估算；**未真打印、未实物装配验证**，打印配合、强度、翘曲均未验证，不宣称 print-ready。

任何一条断言失败，生成即被判定失败并报告原因，而不是把坏 STL 交给你去打印时才发现。新增零件族时必须同步新增对应的验收断言，见 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 示例

```bash
./target/release/enclofit --params examples/esp32.json --out out/esp32
./target/release/enclofit --params examples/arduino-uno.json --out out/arduino-uno
./target/release/enclofit --params examples/raspberry-pi-zero-2-w.json --out out/raspberry-pi-zero-2-w
./target/release/enclofit --params examples/raspberry-pi-pico.json --out out/raspberry-pi-pico
./target/release/enclofit --params examples/arduino-nano.json --out out/arduino-nano
./target/release/enclofit --params examples/large-box.json --out out/large-box
./target/release/enclofit --params examples/invalid-wall.json --out out/invalid-wall  # 壁厚 0.5，预期被拦截、退出码 2、不生成文件
```

示例尺寸非针对具体开发板的适配承诺，打印前按实物尺寸改参数重新生成。

## 路线图

- **第一期（当前）**：电子外壳底盒 + 上盖、STL 导出、参数域校验、自动验收、演示页。
- **第二期**：STEP 导出。
- **之后（候选，未承诺）**：新的零件族以“新模板 + 新验收断言”的方式逐个加入（见贡献入口）；每个新零件族在通过验收断言覆盖之前不算“已支持”。

## 贡献

**新零件族 = 新模板。** 想让它支持支架、收纳盒或其他零件？请按 [CONTRIBUTING.md](CONTRIBUTING.md) 的流程提交一个新模板，并附带该零件族的验收断言——没有断言的模板不会被合并。文档修正、示例补充、演示页改进同样欢迎。

## 体积与速度（实测）

- 二进制体积：472,912 B（约 462 KiB，Linux x86_64，`cargo build --release`，opt-z+LTO+strip，零依赖）。
- 生成耗时：约 0.02 s/次（本机实测，含验收，树莓派示例参数）。

## 同系列工具 / Companion tools

> 本项目与同系列工具共享同一套标准（agent-first：结构化参数 / CLI / JSON / `SKILL.md`、极小体积实测、一条命令上手、MIT）。

- **[pipefit](https://github.com/xiaoyuzhou21/pipefit)** — 你的 CLI 对 Agent 友好吗？16 项检查、100 分、10 秒见分晓。
- **[unpackvet](https://github.com/xiaoyuzhou21/unpackvet)** — 解压前先体检 ZIP/TAR：路径穿越、解压炸弹、GBK 中文乱码。
- **[sendvet](https://github.com/xiaoyuzhou21/sendvet)** — 发送 Office 文件（docx/xlsx/pptx）前，先查里面藏着什么。
- **[allowvet](https://github.com/xiaoyuzhou21/allowvet)** — 跨 agent 放行规则审计：24 条危险动作模拟 Claude Code / Codex / Cursor 三家权限规则，爆炸半径一并算清。

## 许可

MIT 许可，见 [LICENSE](LICENSE)。`Copyright (c) 2026 Alejandro`。
