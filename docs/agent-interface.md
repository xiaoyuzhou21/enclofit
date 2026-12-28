# Enclofit Agent 接口

> 状态：v0.1.10；CLI 与 JSON 报告为**已实现契约**，**未来设想**仅 MCP 封装一节，
> 本期不宣称已实现。
> 面向 AI agent 的使用说明见仓库根目录 `SKILL.md`；本文面向实现者与
> 集成者，规定结构化接口的形状与语义。

## 1. 设计原则

1. **JSON 进，JSON 出。** agent 不应靠解析自然语言或刮 stdout 文本来
   判断成败。输入是扁平 JSON 参数对象，输出是结构化 JSON 验收报告；
   人类可读的文本报告是同一份数据的渲染，不是另一套结论。
2. **失败是一等结果。** 用法/JSON 解析/参数校验失败 exit `2`、不生成
   任何文件，错误逐条打到 stderr 且每条含修正方向；I/O 或内部错误
   exit `1`。不崩溃、不产出半成品、不静默钳制。
3. **确定性。** 相同输入 + 相同工具版本 ⇒ 相同几何、相同报告结论
   （见 §5）。agent 的重试与缓存都建立在这一条上。
4. **窄而可验。** 接口只暴露电子外壳一个零件族的 13 个参数；不提供
   "任意形状"逃逸口。参数越少，agent 越不容易写错，校验越能做全。
5. **不静默。** 未知键、类型错误、缺核心必填一律 exit `2` 报错，
   绝不忽略（`_` 前缀元数据键除外）。拼写错误必须在生成前暴露，
   而不是打印后。默认值不静默：报告回显全量 `params` 并以
   `defaulted_params` 列明哪些键走了默认。

## 2. 输入：JSON 参数

扁平对象，单位 mm，13 个键：核心必填 4 个
（`inner_length` / `inner_width` / `inner_height` / `wall_thickness`，
缺任一 exit `2`、不生成文件），其余 9 个可选带默认、实际取值在报告
`params` 回显、被默认的键名列入 `defaulted_params`。完整 schema 表
见 `SKILL.md`。接口层补充约定：

- 编码 UTF-8（容忍文件头 UTF-8 BOM）；数值须为有限数（NaN / Inf 在 JSON 层即非法，判 P-01 或
  解析错误，不得进入几何计算）；
- `vent_slot_count` 为整数类型，布尔值不算整数；
- 未知键一律 exit `2` 报错、不生成文件。唯一例外：`_` 前缀键
  （如 `examples/` 语料的 `_comment`）为元数据，允许且被忽略。
- `cable_position` 口径已定：沿内长 X、自长边左端内壁量起，
  居中 = `inner_length/2`，线缆口在长边前墙。
- 输入文件只读：工具不得回写或"修正"用户的参数文件。默认值补全只
  反映在报告的 `params` / `defaulted_params` 里（见 §3），不落回输入。

调用形态（已实现，以 `--help` 为准）：

```bash
enclofit --params params.json --out out/enclosure
```

`--out` 是**输出前缀**：产出 `<out>-base.stl`、`<out>-lid.stl`、
`<out>-report.json`、`<out>-report.txt` 四个文件（父目录自动创建）。
没有单独指定报告路径或只校验不生成的 flag，不得在对外文案中宣称
支持此类选项。

## 3. 输出：JSON 验收报告（已实现）

成功（exit `0`）时产出 `<out>-report.json`（机器可读）与
`<out>-report.txt`（同一数据的文本渲染：英文模式 `RESULT: PASS`、
`[PASS] <name> - <detail>`，中文模式「结果：通过」「[通过] …」；
语言由任意位置的 `--lang zh|en` 显式指定优先，未指定跟随 locale
`LC_ALL` > `LC_MESSAGES` > `LANG` 含 `zh` 为中文；JSON 字段名恒英文）。
失败时不生成任何文件，也没有报告文件：exit `2` 的错误逐条打到
stderr（含修正方向），exit `1` 为 I/O 或内部错误。

JSON 报告结构（节选示意，数值仅为示例）：

```json
{
  "tool": "enclofit",
  "version": "0.1.10",
  "units": "mm",
  "pass": true,
  "params": { "inner_length": 90.0, "inner_width": 62.0,
    "inner_height": 28.0, "wall_thickness": 2.0, "...": "其余 9 键补全后回显" },
  "defaulted_params": ["corner_radius", "vent_enabled"],
  "warnings": [],
  "derived": { "outer_length": 94.0, "outer_width": 66.0,
    "base_height": 30.0, "lid_height": 7.0, "assembled_height": 32.0,
    "lid_lip_height": 5.0, "lid_lip_wall": 1.4, "lid_lip_clearance": 0.3 },
  "base": { "triangles": 0, "volume_mm3": 0.0,
    "bbox_min_mm": [0, 0, 0], "bbox_max_mm": [94.0, 66.0, 30.0],
    "components": [{ "name": "base_single_shell", "triangles": 0, "volume_mm3": 0.0 }] },
  "lid": { "triangles": 0, "volume_mm3": 0.0,
    "bbox_min_mm": [0, 0, 0], "bbox_max_mm": [94.0, 66.0, 7.0],
    "components": [{ "name": "lid_single_shell", "triangles": 0, "volume_mm3": 0.0 }] },
  "checks": [
    { "name": "screw_post_wall_clearance", "pass": true,
      "detail": "post outer radius ... mm, min clearance ..." },
    { "name": "lid_lip_fits_cavity", "pass": true, "detail": "..." }
  ],
  "assumptions": ["lid locating lip is a four-bar ring ...",
                  "each part is a single closed manifold shell ..."],
  "files": ["out/enclosure-base.stl", "out/enclosure-lid.stl",
            "out/enclosure-report.json", "out/enclosure-report.txt"]
}
```

字段语义：

| 字段 | 语义 |
|---|---|
| `tool` / `version` / `units` | 工具名、版本、单位（mm） |
| `pass` | 总判定 bool；exit `0` 时为 `true` 且 `checks` 全部通过 |
| `params` | 补全默认值后的全量 13 键回显；agent 复现与排障以此为准 |
| `defaulted_params` | 本次走了默认值的键名数组（核心必填四键永不出现于此） |
| `warnings` | 提示字符串数组：显式给了已关闭功能的参数时在此警告（特征仍不生成，exit 仍为 0），同一内容以 `warning:` 打到 stderr；只关功能、其余走默认时为空 |
| `derived` | 派生量：外长/外宽、底盒高、上盖高（壁厚 + 定位唇高）、装配总高（内高 + 2×壁厚，定位唇伸入内腔不增加总高）、内圆角、螺丝柱外径/间隙、孔位、定位唇高/唇厚/间隙、散热槽与线缆口位置 |
| `base` / `lid` | 面片数、体积、包围盒与 `components[]` 明细（`name`/`triangles`/`volume_mm3`）；每件只有一项单壳：`base_single_shell` / `lid_single_shell`，其数值与该件总量相同 |
| `checks[]` | 逐条验收：`name` / `pass`（bool）/ `detail`（实测值与判定口径）；散热+线缆全开启 21 项，任一禁用 20 项、都禁用 19 项，禁用功能只保留一项 `pass: true` 且 `detail` 注明已禁用（见下） |
| `assumptions[]` | 建模假设清单，含定位唇构造与「每件为单一闭合流形壳、无需切片器 union」的说明 |
| `files[]` | 本次产出的四个文件路径 |

定位唇为固定构造、不是参数：唇高 `clamp(inner_height/4, 2, 5)`、
唇厚 1.4、唇外表面与内腔壁间隙 0.3，四边成环、端部绕螺丝柱让位；
上盖包围盒高 = 壁厚 + 唇高（`derived.lid_height`）。

`checks[]` 构成（与 `src/main.rs` 及 `out/*-report.json` 实况一致）：
参数/间隙类 9 项（全开启时）——`screw_post_wall_clearance`、
`screw_post_spacing`、`lid_screw_hole_ligament`、
`cable_opening_within_front_wall`、`cable_opening_lintel`、
`vent_slots_fit_lid`、`vent_slot_screw_hole_ligament`、
`lid_lip_post_clearance`、`lid_lip_fits_cavity`（散热禁用时无
`vent_slot_screw_hole_ligament`、线缆禁用时无 `cable_opening_lintel`）；
网格类底盒/上盖各 6 项——`<base|lid>_volume_positive`、
`<base|lid>_volume_matches_analytic`、`<base|lid>_single_manifold_shell`、
`<base|lid>_euler_characteristic`、`<base|lid>_no_degenerate_triangles`、
`<base|lid>_bounding_box`。

STL 为真单壳直构：底盒与上盖各是单一闭合流形壳（单边连通分量、
边界边 0、非流形边 0、同向重复边 0，χ 与亏格期望一致），不靠
切片器 union。2026-12-26 整合复测：三组示例六文件
`tools/validate_stl.py` 全 PASS，PrusaSlicer 2.8.1 `--info` 六件
`manifold=yes`、`number_of_parts=1` 并已实切（见 `docs/slicing.md`）。
但未经真实打印验证、未做实物装配验证，不得宣称已验证可直接
打印、配合或强度合格。

失败示例：壁厚 0.5 → exit `2`，stderr 逐条报错并给出修正方向
（如壁厚合法范围），不生成 STL 与报告。agent 的处理规则（只改被
点名参数、不擅自改内腔尺寸等）见 SKILL.md，接口层只保证信息足够
它这么做。

## 4. Exit code 语义（已定契约）

与验收规格 §3 一致，agent 只需认这三个值：

| Exit code | 含义 | 文件是否产出 | agent 应做什么 |
|---|---|---|---|
| `0` | 成功（`--help` 亦为 0），报告 `pass: true`、checks 全过 | 是，STL ×2 + 报告 ×2 | 交付并转述 `defaulted_params` / `warnings` |
| `2` | 用法错误、JSON 解析错误或参数校验错误（含未知键、缺核心必填、类型/范围/跨参数约束违反） | **否，任何文件都不生成** | 逐条读 stderr 的修正方向，最小修正后重跑；涉及用户意图的改动先问用户 |
| `1` | I/O 错误（参数文件读不到、输出写不进去）或内部错误（含内部网格验收不过） | 否 | 查路径/权限；内部错误如实报告，不靠改参数绕 |

补充纪律：

- 不得用 exit `0` 掩盖失败：成功必须同时满足报告 `pass: true` 与
  `checks` 全部 `pass: true`。
- 参数文件读不到是 I/O 错误（exit `1`），文件能读但 JSON 解析失败
  或参数不合法是 exit `2`，两者不要混。
- 未来新增失败类别时，优先归入既有三值；确需新 exit code 必须先改
  验收规格与本文，再改实现，并同步 SKILL.md。

## 5. 确定性

- 相同 `params`（补全后）+ 相同工具版本 ⇒ 几何逐顶点一致、checks 结论
  与派生量一致（浮点容差 1e-6）。
- 生成路径无随机数、无当前时间、无环境相关分支：STL 头部不得写入
  时间戳，报告中如含时间/绝对路径等易变字段，必须与"结论字段"分离，
  且不参与一致性比对。建议报告默认不含时间戳；确需记录时放
  `meta.generated_at` 并明确标注非确定性字段。
- 浮点输出格式固定（小数位/科学计数法规则写死），避免同一数值在
  不同运行里呈现不同文本、干扰 agent 的 diff 与缓存键。
- 键序稳定：报告 JSON 按固定字段序输出（或提供 canonical 形式），
  使 agent 可直接对报告做哈希缓存。
- 验证方式：同一语料（规格 §8 种子 + 随机固定种子抽样）连跑两次，
  逐文件比对哈希；纳入发布前检查，而非口头承诺。

## 6. 未来 MCP 封装设想（未实现，本期不宣称）

MCP（Model Context Protocol）封装是**设想**，当前不存在，不得在
README、SKILL.md 或对外文案中宣称已支持。若未来实现，初步形状：

- 工具 `generate_enclosure`：入参即 §2 的参数对象（JSON Schema 与
  SKILL.md 参数表同源生成，避免三处漂移）；出参即 §3 的 JSON 报告，
  STL 以文件路径或资源 URI 引用，不内嵌大体积二进制。
- 工具 `validate_enclosure_params`：只做参数校验、不生成 STL，
  供 agent 低成本试错（CLI 当前无此模式，属 MCP 层设想）。
- 语义与 CLI 完全一致：同一套 checks 与 exit 映射（MCP 层把
  exit `2` 的参数校验失败映射为结构化失败结果并带 stderr 修正方向，
  exit `1` 映射为 I/O/内部错误），不另立一套判定逻辑。
- 前置条件：CLI 接口与报告 schema 先在首版发布中冻结并经真实使用
  验证，再谈封装；封装不得反过来绑架 CLI 的演进。
