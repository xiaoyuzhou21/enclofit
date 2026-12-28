---
name: enclofit
description: >-
  Enclofit: generate a parametric electronics enclosure (base box + lid with locating lip)
  as STL files from a JSON parameter file, with an automated acceptance report.
  Use when the user wants a case/box for a circuit board or small electronics and can give (or
  measure) the board's length, width, and height in millimetres. Do NOT use for
  general CAD, arbitrary shapes, brackets, or STEP export.
---

# Enclofit — Agent Skill

> 状态：v0.1.10。二进制名为 `enclofit`。与本文件冲突时，以 `enclofit --help`
> 的实际输出和 `src/main.rs` 的校验逻辑为准。尚未真打印验证，不宣称 print-ready。
> Status: v0.1.10. The binary is `enclofit`. Not yet physically printed;
> do not claim print-ready. If this file disagrees with
> `--help` or the validation logic in `src/main.rs`, those win.

## 何时用 / When to use

**用它**，当用户要的是：

- 给一块电路板 / 小型电子模块做一个**底盒 + 带定位唇上盖**外壳的 STL；
- 已知或可测得板子的长、宽、高（mm），其余参数用默认值或少量调整；
- 需要螺丝柱固定、盖上散热槽、侧壁线缆口这类外壳常规特征。

**不要用它**，当用户要的是：

- 通用 CAD 建模、任意形状零件、支架、齿轮、曲面造型等——本工具只做
  电子外壳这一类零件，超出范围直接说明，不要硬凑参数；
- STEP / IGES 等 CAD 交换格式——当前只导出 STL，STEP 是第二期计划，
  **不要向用户承诺 STEP**；
- 一句话 text-to-CAD——输入是结构化 JSON 参数，不是自然语言描述；
- 防水/IP 等级、结构强度、散热性能等工程保证——验收报告只验几何与
  参数一致性，不验这些。不要替工具做这类承诺。

## 一条命令 / One command

先把参数写成 JSON 文件（见下表），然后一条命令生成 + 验收：

```bash
enclofit --params params.json --out out/enclosure
```

`--out` 给的是**输出前缀**（不是目录）：上例产出
`out/enclosure-base.stl`、`out/enclosure-lid.stl`、
`out/enclosure-report.json`、`out/enclosure-report.txt`。

- 成功（exit code `0`）：产出上述四个文件；JSON 报告含 `checks` 数组
  （每项 `name` / `pass` / `detail`）、`defaulted_params` 与 `assumptions`。
- 用法错误、JSON 解析错误或参数校验错误（exit code `2`）：**不生成任何
  文件**，错误逐条打到 stderr，每条含修正方向（如改哪个参数、改到什么
  范围）；按 stderr 最小修正后重跑。
- I/O 错误（如参数文件读不到、输出写不进去）、内部几何错误或网格验收
  失败（exit code `1`，同样不生成文件）：先查路径/权限；内部错误不要靠
  乱改参数碰运气，向用户如实报告。
- `--help`/`-h`/`help` 与 `--version`/`-V` 退出码 `0`；`--params=<path>`、
  `--out=<prefix>` 等号写法可用；未知参数 exit `2`。
- 语言：任意位置 `--lang zh|en` 显式优先，未指定跟随 locale
  （`LC_ALL` > `LC_MESSAGES` > `LANG`，含 `zh` 为中文）；帮助/报告/错误
  随语言切换，JSON 报告字段名保持英文。

最小参数文件示例（只给必填项，其余走默认）——⚠️ 注意默认值的实况：
散热槽与线缆口**默认开启**（`vent_enabled=true, vent_slot_count=6,
cable_enabled=true, cable_width=12, cable_height=6`），圆角默认 4.0。
不想要散热槽/线缆口必须显式写 `false`，不要假设默认关闭：

```json
{
  "inner_length": 90.0,
  "inner_width": 62.0,
  "inner_height": 28.0,
  "wall_thickness": 2.0
}
```

完整示例见仓库 `examples/`（ESP32 级、树莓派级、Arduino Uno 级、Pi Zero 2 W 级、Pi Pico / Pico 2 级、大盒、以及一个故意
非法的 `invalid-wall.json` 用于演示拦截）。注意：示例尺寸只是量级参考，
**不承诺适配任何具体开发板**；生成前应以用户手头板卡的实测尺寸为准，
并在长、宽、高上各留间隙（接口凸出、排针、散热片、线缆弯折都要算进去）。

## 参数 schema / Parameter schema

单位一律 **mm**。JSON 为扁平对象。核心必填只有
`inner_length` / `inner_width` / `inner_height` / `wall_thickness` 四项，
缺任一项即 exit `2` 报错、不生成文件；其余参数可省略走默认值，实际取值
在报告 `params` 中回显，被默认的键名列在 `defaulted_params`。
`inner_*` 是**内腔**净尺寸（内壁面到内壁面），不是外形尺寸；
外形 = 内腔 + 2 × 壁厚（装配总高 = 内高 + 2 × 壁厚，底板与上盖板各一份；
上盖定位唇伸入内腔，不增加装配总高，见下）。定位唇为固定构造、不是参数：
唇高 `clamp(inner_height/4, 2, 5)`、唇厚 1.4、唇外表面与内腔壁间隙 0.3，
四边成环、端部绕螺丝柱让位；故上盖单独包围盒高 = 壁厚 + 唇高。

| 参数 | 类型 | 必填 | 默认 | 合法范围 | 含义 |
|---|---|---|---|---|---|
| `inner_length` | number | 是 | — | 20 – 300 | 内腔长（X） |
| `inner_width` | number | 是 | — | 20 – 300 | 内腔宽（Y） |
| `inner_height` | number | 是 | — | 8 – 300 | 内腔高（底盒地板上表面到上盖下表面） |
| `wall_thickness` | number | 是 | — | 1.2 – 6.0 | 壁厚；侧壁、地板、上盖同厚（v1 约定） |
| `corner_radius` | number | 否 | 4.0 | `0`（直角）或 ≥ 壁厚，且 ≤ min(内长, 内宽)/2 | 外竖直圆角半径；内圆角 = 该值 − 壁厚（直角时内圆角 0） |
| `screw_hole_diameter` | number | 否 | 3.0 | 1.5 – 6.0 | 螺丝孔径（上盖通孔与螺丝柱孔同径，v1 简化；柱孔贯穿柱高、盲于地板上表面） |
| `screw_post_inset` | number | 否 | 5.0 | 0.1 – min(内长, 内宽)/2（另受下方间隙断言约束） | 螺丝柱中心到相邻两内壁面的距离（四柱对称） |
| `vent_enabled` | bool | 否 | `true` | — | 是否在上盖开散热槽（**默认开启**） |
| `vent_slot_count` | int | 否 | 6 | 启用时 1 – 24；关闭时忽略并警告（越界值也不拦截） | 散热槽条数（槽长 = 内长×0.55、槽宽 3、节距 5，固定构造值不可调） |
| `cable_enabled` | bool | 否 | `true` | — | 是否开线缆口（开在 Y=0 长边侧壁；**默认开启**） |
| `cable_width` | number | 否 | 12.0 | 启用时 3 – 内长（另受前墙直段约束） | 线缆口宽（沿 X） |
| `cable_height` | number | 否 | 6.0 | 启用时 2 – 内高，且上方韧带 = 内高 − 该值须 ≥ 1.5 | 线缆口高（自地板上表面向上） |
| `cable_position` | number | 否 | `inner_length / 2` | 启用时 0 – 内长，且口须落在前墙直段内（见跨参数约束） | 线缆口中心沿内长 X 的位置，自内腔 X=0 内壁面（长边左端）量起；居中 = `inner_length / 2` |

给 agent 的填写纪律：

- **只写上表中的键。** 未知键、类型错误、NaN/Inf 一律 exit `2` 报错且
  不生成文件，不会被静默忽略——这是故意的：拼写错误的参数名若被忽略，
  会生成一个与预期完全不同的外壳且无人察觉。生成 JSON 时不要自创键名。
  唯一例外：`_` 前缀键（如 `examples/` 语料的 `_comment`）是元数据，
  允许且被忽略，不影响生成（与验收规格 P-01 对齐）。可以保留或写入
  `_comment` 说明尺寸依据，但真实参数不要放进元数据键里——放进去等于没设。
- `vent_slot_count` 必须是整数值：`8` 与 `8.0` 都接受（解析器按 f64 存），
  `8.5` 或 `true` 是 exit `2` 错误。`vent_enabled` / `cable_enabled`
  必须是布尔值，不是字符串。非有限数（NaN/Inf 字面量）JSON 解析即报错。
- 功能关闭时不要顺手填该功能的参数（如 `vent_enabled=false` 却给
  `vent_slot_count > 0`，或 `cable_enabled=false` 却给 `cable_width` 等）：
  不会生成该特征；v0.1.2 起工具会在 stderr 打 `warning:` 并写入报告
  `warnings` 数组（exit 仍为 0），agent 应把警告转述给用户并修正参数，
  不要当成已启用。只关功能、其余键走默认，或 `vent_slot_count=0` 与
  关闭一致时，不警告。参数文件带 UTF-8 BOM 可正常读取。
- 不要把外形尺寸填进 `inner_*`。用户给的是板子尺寸时，先加间隙再填；
  用户给的是想要的外形尺寸时，先减 2 × 壁厚再填，并向用户说明换算。
- `cable_position` 以验收规格的定义为准：线缆口开在 Y=0 长边侧壁上，
  口宽沿 X，`cable_position` 是口中心沿内长 X 的位置、自内腔 X=0
  内壁面（长边左端）量起，居中 = `inner_length / 2`（也是默认值）。
  旧稿「沿 Y、自 Y=0 量起、居中于内宽」的口径已作废，不要再按那个算；
  `examples/` 注释里的长边口径与现规格一致，可照抄。

跨参数约束（单看每个值都合法、组合起来仍可能被拒，生成前先自查；
以下为 `src/main.rs` `validate()` 的实际判定，违反任一条 exit `2`、
不生成文件，错误逐条打到 stderr）：

- 螺丝柱-内壁间隙 ≥ 0.3（按圆角内腔 SDF 精确算；柱外半径 =
  `screw_hole_diameter/2 + 1.2`，直角内腔时近似
  `screw_post_inset − 柱外半径 ≥ 0.3`）；
- 对向螺丝柱外圆柱间隙 ≥ 2.0（长、宽两向）；
- 上盖螺丝孔到盖板边缘韧带 ≥ 0.8（圆角越大越吃紧）；
- 散热槽组总跨度 `(槽数−1)×5 + 3 ≤ 内宽 − 8`，且槽-螺丝孔韧带 ≥ 1.0；
- 线缆口须落在前墙直段内：外坐标口区间
  `[壁厚 + cable_position − cable_width/2, 壁厚 + cable_position + cable_width/2]`
  须在 `[margin, 外长 − margin]` 内，`margin = max(corner_radius + 0.5, 壁厚 + 1)`；
  且上方韧带 `inner_height − cable_height ≥ 1.5`；
- 定位唇-螺丝柱间隙 ≥ 0.3、定位唇整体入腔（构造保证，仍有断言）；
  内腔过小导致唇条消失时报错并提示减小 inset/孔径。

注意当前**没有**这些守卫，不要向用户宣称有：壁厚相对内腔的比例上限、
外包围盒 ≤320 打印幅面守卫、散热开孔率上限、线缆口-螺丝柱投影间隙。
极端参数（如内高 300、壁厚 6 配小内腔）可能通过校验但不适合打印，
agent 应自行提醒用户复核。判定式以 `src/main.rs` 为准；
`内部规格文档` 与代码不一致时以代码为准。

## 验收报告怎么读 / Reading the acceptance report

成功（exit `0`）时产出 `<out>-report.json` 与 `<out>-report.txt` 两份
同源报告。JSON 报告关键字段：

- `tool`（为 `"enclofit"`）、`version`、
  `units`（`"mm"`）；`pass`：总判定（bool）；`params`：补全默认值后的
  全量参数回显；`defaulted_params`：哪些键走了默认值；`warnings`：
  提示数组（如功能关闭却填了该功能参数；无此情况时为空数组），
  同样内容也会以 `warning:` 打到 stderr；
- `derived`：`outer_length/outer_width`、`base_height`、`lid_height`
  （壁厚 + 定位唇高）、`assembled_height`、`inner_corner_radius`、
  `screw_post_outer_radius`、`screw_post_wall_clearance`、
  `screw_hole_centers`、定位唇高/唇厚/间隙（`lid_lip_height` /
  `lid_lip_wall` / `lid_lip_clearance`）、`vent_slot_length/width`、
  `vent_slot_centers`、`vent_screw_ligament`（散热禁用时为 `null`）、
  `cable_opening_x/z` 等派生量；
- `base` / `lid`：面片数、体积、包围盒及 `components` 明细——每件只有一项
  单壳（`base_single_shell` / `lid_single_shell`，其面片数/体积与该件总量相同）；
- `checks`：逐条验收数组（散热+线缆全开启时 21 项；散热或线缆任一禁用
  时 20 项、两者都禁用时 19 项），每项为 `name` / `pass`（bool）/
  `detail`（实测值与判定口径）。参数/间隙类 9 项：
  `screw_post_wall_clearance`、`screw_post_spacing`、
  `lid_screw_hole_ligament`、`cable_opening_within_front_wall`、
  `cable_opening_lintel`、`vent_slots_fit_lid`、
  `vent_slot_screw_hole_ligament`、`lid_lip_post_clearance`、
  `lid_lip_fits_cavity`；网格类底盒/上盖各 6 项：
  `<base|lid>_volume_positive`、`<base|lid>_volume_matches_analytic`、
  `<base|lid>_single_manifold_shell`、`<base|lid>_euler_characteristic`、
  `<base|lid>_no_degenerate_triangles`、`<base|lid>_bounding_box`。
  其中 `single_manifold_shell` 断言单边连通分量且边界边/非流形边/
  同向重复边均为 0，`euler_characteristic` 断言 χ=V−E+F 与亏格期望
  一致（示例：底盒 χ=0，上盖 esp32/raspberry-pi/large-box 为 −6/−22/−30）。功能未启用时对应项 `pass: true` 且 `detail`
  注明已禁用（线缆禁用时只有 `cable_opening_within_front_wall` 一项、
  散热禁用时只有 `vent_slots_fit_lid` 一项），不要把这类项当作特征已验证；
- `assumptions`：建模假设清单（如定位唇构造、每件为单一闭合流形壳、
  无需切片器 union）；`files`：本次产出的四个文件路径。

文本报告是同一数据的渲染：`RESULT: PASS`、参数与部件明细、
`[PASS] <name> - <detail>` 逐条 checks、Assumptions 与 Files 清单。

失败时没有报告文件：exit `2`（用法/JSON 解析/参数校验，含跨参数间隙
断言失败）的错误逐条以 `error:` 打到 stderr，每条含修正方向（无 `fix:`
前缀）；exit `1` 是 I/O、内部几何错误或网格验收失败。不要去找一份
不存在的失败报告，更不要把旧的 STL/报告当成本次结果交付。

agent 的判定规则：

1. **只认 exit code + 报告 `pass`/`checks`，不要凭"文件生成了"报成功。**
   exit `0` 且 `pass: true`、checks 全部 `pass: true` 才可交付。
2. exit `2` 时逐条读 stderr，**只改被点名的参数、改到刚好合规**，
   然后重跑。不要为了过关擅自改动用户给定的内腔尺寸——那是板子的
   尺寸，改了就装不下；若冲突确实出在内腔尺寸上，停下来问用户。
3. exit `1` 先分清是 I/O（路径/权限）还是内部错误；内部错误如实向
   用户报告，不要反复改参数重试。
4. 交付时给用户：两个 STL 与两份报告的路径、关键外形尺寸
   （外长 × 外宽 × 装配总高）、`defaulted_params` 里替用户默认了什么。
   不要复述全部 checks 明细，除非用户要求。

推荐的 agent 工作流：量板（或问用户）→ 加间隙定内腔 → 写 JSON →
运行 → exit `2` 则按 stderr 最小修正后重跑（同一参数反复失败两次以上
就停下来向用户说明卡点，不要无限重试）→ exit `0` 后读报告交付。

## 非法参数如何处理 / Handling invalid parameters

- **工具不会静默钳制（clamp）参数。** 壁厚给 0.5 就报错拒绝，
  不会偷偷改成 1.2 生成一个你没要的模型。agent 也不要替它钳制：
  不要在用户不知情时把非法值改成合法值再报"生成成功"。
- exit `2`（用法/JSON 解析/参数校验错误，不生成文件）：逐条按 stderr
  的修正方向改；修正若改变用户意图（内腔变小、壁厚变厚导致外形变大、
  取消散热槽等），先向用户说明再改。用法/JSON 语法类错误则先修命令
  或文件本身，不要去改尺寸数值。
- exit `1`（I/O 或内部错误）：查参数文件/输出路径与权限；内部错误
  如实报告，不要靠改参数绕。
- 未知键报错（exit `2`）：多半是键名拼错。对照上表改正拼写；
  不要简单删掉该键了事——用户（或上一步的你）本来想设的那个参数
  会因此丢失。（`_` 前缀元数据键如 `_comment` 不在此列：允许且忽略，
  不会触发未知键报错。）
- 尺寸超出合法范围（如内长 > 300）：这是当前零件族的边界，不是 bug。
  向用户说明上限及原因（打印幅面量级），不要拆件、缩放或绕过校验。

## 明确不承诺 / Explicit non-promises

- 不是通用 CAD，不替代 FreeCAD / Fusion / OpenSCAD；
- 不承诺任意形状，只承诺电子外壳（底盒 + 上盖）这一零件族；
- 当前只导出 STL，**不承诺 STEP**（第二期计划，未实现前不要宣称支持）；
- 不承诺适配任何具体开发板型号；示例尺寸须以实测为准；
- 验收通过只表示几何与参数自洽（尺寸、体积、单流形壳拓扑等），
  不保证打印工艺、材料强度、防水、散热或装配手感；
- CLI 导出的 STL 每件是真单壳直构的单一闭合流形壳（单边连通分量、
  边界边 0、非流形边 0，不靠切片器 union；2026-12-26 三组示例六文件
  过 `tools/validate_stl.py` 全 PASS、PrusaSlicer 2.8.1 `--info` 六件
  `manifold=yes`/`number_of_parts=1` 并已实切，见 `docs/slicing.md`）。
  但**未经真实打印验证，也未做 实物装配验证**：不要向用户宣称
  print-ready、已验证可直接打印、打印配合/强度/定位唇装配间隙实测
  合格之类的话；盖板建议翻面打印（支撑消失）。演示页导出按钮旁有
  浏览器端逐件网格摘要（水密、边界/非流形边、体积，未通过不下载），
  但不经 CLI 验收报告，同样不要替它宣称可打印；
- 不要向用户宣称已有 MCP 封装、
  云端服务或任何未实现的功能（MCP 仅为未来设想，见
  `docs/agent-interface.md`）。
