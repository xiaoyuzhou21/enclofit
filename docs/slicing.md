# Enclofit 切片验证记录（PrusaSlicer 实切）

> 日期：2026-12-26。本文件记录对三组 STL（esp32 / raspberry-pi /
> large-box 的 base+lid 共 6 文件）的**真实切片**结果与可复现命令。
> §1–§5 是旧多组件共面接触版的**历史基线**（保留作对照，不再是
> 当前几何）；当前 CLI 已改真单壳直构，单壳版复切结果见 §6。
>
> **未真打印**：只生成了 G-code 并读取切片器估算，未上机，未验证尺寸配合、
> 层间强度、翘曲与表面质量。G-code 的 start/end 为通用占位，上机前必须
> 按目标打印机改。

## 1. 切片参数（基线 profile）

通用 250×210 mm FFF、0.4 mm 喷嘴、PLA。完整配置保存在
`out/gcode-baseline/enclofit-pla-0.2.ini`（out/ 被 .gitignore 忽略，
故全文抄录于此，复切时按此重建）：

```ini
# Enclofit baseline slicing profile (generic 250x210 FFF, 0.4 nozzle, PLA)
# Baseline only: adapt start/end G-code, temps and speeds to the real printer.
printer_technology = FFF
gcode_flavor = marlin2
bed_shape = 0x0,250x0,250x210,0x210
max_print_height = 220
nozzle_diameter = 0.4
layer_height = 0.2
first_layer_height = 0.2
perimeters = 3
top_solid_layers = 5
bottom_solid_layers = 5
fill_density = 15%
fill_pattern = gyroid
support_material = 1
support_material_auto = 1
support_material_threshold = 45
support_material_buildplate_only = 1
brim_width = 3
skirts = 0
filament_type = PLA
filament_diameter = 1.75
filament_density = 1.24
temperature = 215
first_layer_temperature = 215
bed_temperature = 60
first_layer_bed_temperature = 60
retract_length = 0.8
retract_speed = 35
start_gcode = G28 ; home all axes (generic baseline - adapt to printer)
end_gcode = M104 S0\nM140 S0\nM107\nG91\nG1 Z10 F600\nG90\nM84
support_material_synchronize_layers = 1
```

未写明的速度/加速度/挤出线宽等取 PrusaSlicer 2.8.1 默认值
（perimeter 60、infill 80、travel 130 mm/s 等；完整生效配置见每个
G-code 尾部的 `prusaslicer_config` 段）。因此预计时间是**该默认速度
口径下的估算**，换打印机 profile 会变。

摆放：模型按建模方向原样放置（不旋转），居中于床面（125,105），
3 mm brim。盖板翻面对照见第 4 节。

## 2. 复切命令

```bash
cd enclofit
mkdir -p out/gcode-baseline
# 先按第 1 节内容重建 out/gcode-baseline/enclofit-pla-0.2.ini
for name in esp32-base esp32-lid raspberry-pi-base raspberry-pi-lid large-box-base large-box-lid; do
  prusa-slicer --export-gcode \
    --load out/gcode-baseline/enclofit-pla-0.2.ini \
    --center 125,105 \
    --output "out/gcode-baseline/${name}.gcode" \
    "out/${name}.stl" > "out/gcode-baseline/${name}.log" 2>&1
  echo "$name exit:$?"
done
# 盖板翻面对照（可选）：加 --rotate-x 180
# 模型信息：prusa-slicer --info out/<name>.stl
# 流形校验：python3 tools/validate_stl.py out/<name>.stl
```

统计口径：层数 = G-code 中 `;LAYER_CHANGE` 计数；时间/耗材 =
G-code 尾部 `estimated printing time (normal mode)` 与
`filament used [mm]/[cm3]/[g]`（含 brim 与支撑）。

## 3. 实切结果（2026-12-26，现有 STL 基线）

六文件全部切片成功（exit 0），G-code 均生成于 `out/gcode-baseline/`
（另有同名 .log）。CLI 日志只有进度行
（Processing triangulated mesh → … → Slicing result exported），
**无警告/错误/修复提示原文**（日志中的 `69 => Alert if supports needed`
是进度步骤名，不是警告）；G-code 内亦无 warning 行。

| 文件 | 尺寸 mm (X×Y×Z) | 层数* | 预计时间 | 耗材 mm / g | G-code 字节 | 支撑段/桥接段 |
|---|---|---|---|---|---|---|
| esp32-base | 61.2×41.2×21.6 | 108 | 1h 34m 12s | 4657.90 / 13.89 | 1,653,256 | 0 / 0 |
| esp32-lid | 61.2×41.2×6.6 | 47（名义 33） | 58m 42s | 3180.83 / 9.49 | 549,193 | 13 / 1 |
| raspberry-pi-base | 94×66×30 | 150 | 4h 6m 50s | 12847.48 / 38.32 | 2,868,117 | 0 / 0 |
| raspberry-pi-lid | 94×66×7 | 49（名义 35） | 2h 13m 21s | 8253.58 / 24.62 | 1,279,627 | 13 / 1 |
| large-box-base | 166×116×58 | 290 | 14h 22m 24s | 53946.62 / 160.90 | 9,438,385 | 0 / 2 |
| large-box-lid | 166×116×8 | 54（名义 40） | 6h 35m 40s | 24742.71 / 73.80 | 3,235,290 | 13 / 2 |

\* 盖板层数多于 Z/0.2 的名义层数，是支撑层插入了额外 Z 平面
（支撑位于 Z 0.2–4.8，即盖板下悬面下方）；盒体层数恰为 Z/0.2。

整套耗材（含 brim+支撑）：esp32 23.38 g、raspberry-pi 62.94 g、
large-box 234.70 g。

观察：

- 三件盒体（base）**零支撑**切出，桥接段 0–2 个，说明盒体方向与
  开孔桥接在该参数下可自支撑（仅切片层面，未真打印验证下垂）。
- 三件盖板按建模方向打印需要支撑，支撑净挤出约占整件耗材
  esp32-lid 26.9%、raspberry-pi-lid 36.4%、large-box-lid 27.0%
  （按 TYPE 段净 E 长度统计），且支撑面会留在盖板配合面上。

## 4. 盖板翻面对照（--rotate-x 180，同参数）

| 文件 | 层数 | 预计时间 | 耗材 g | 支撑段/桥接段 |
|---|---|---|---|---|
| esp32-lid | 33 | 51m 25s | 6.68 | 0 / 0 |
| raspberry-pi-lid | 35 | 1h 46m 53s | 15.12 | 0 / 0 |
| large-box-lid | 40 | 5h 44m 24s | 52.08 | 0 / 1 |

翻面后支撑全部消失，整套耗材降为 esp32 20.57 g、raspberry-pi
53.44 g、large-box 212.98 g。建议：盖板以翻面方向为打印方向
（生成器导出打印方向或在文档/报告中明示），避免用户按建模方向
打出一堆支撑。翻面对照的 G-code 只存于 /tmp，未保留为基线产物。

## 5. 流形口径差异（重要，别误读「切成功」）

同一批 STL，两个工具结论不同：

| 文件 | 三角面 | validate_stl.py | 非流形边 | PrusaSlicer --info |
|---|---|---|---|---|
| esp32-base | 1588 | FAIL | 106 | manifold=yes, parts=7 |
| esp32-lid | 956 | FAIL | 4 | manifold=yes, parts=5 |
| raspberry-pi-base | 1684 | FAIL | 115 | manifold=yes, parts=7 |
| raspberry-pi-lid | 1996 | PASS | 0 | manifold=yes, parts=5 |
| large-box-base | 1876 | FAIL | 132 | manifold=yes, parts=7 |
| large-box-lid | 2572 | PASS | 0 | manifold=yes, parts=5 |

六文件边界边均为 0、退化三角面 0、法线全部一致；差异来自
多组件共面接触：validate_stl.py 按边共享计数判非流形，
PrusaSlicer 把每个组件视为独立 part（5–7 个）并在切片时隐式
repair/合并（其 --help 注明 --repair 在切片时隐式启用），所以
能切出 G-code。**切成功 ≠ 真流形单壳**，不构成放行依据；
单壳化后须复切，并以 validate_stl.py 全 PASS + 复切数据对照
本基线（层数/耗材不应出现数量级漂移）为验收。

被切 STL 的 sha256（前 12 位）：esp32-base 134ca0c0ae93、
esp32-lid 3c006edf9285、raspberry-pi-base 8eede4913492、
raspberry-pi-lid 50d5f3281278、large-box-base 7bb37f8cae4e、
large-box-lid ae3ef6b960e8。STL 与本文件数据对不上时，先核对哈希。

## 6. 单壳版复切（2026-12-26 整合复测，当前几何）

CLI 改真单壳直构后，按 §1 同一基线 profile（`enclofit-pla-0.2.ini`，
0.2 mm 层高、3 墙、15% gyroid、支撑开、3 mm brim）对新版
`out/` 六个 STL 复切，产物在 `out/gcode-single-shell/`（含同名
`.log`）。底盒按建模方向，**盖板翻面打印**（`--rotate-x 180`，
支撑消失，见下）。命令：

```bash
cd enclofit
mkdir -p out/gcode-single-shell
# profile 沿用 §1 全文重建的 out/gcode-baseline/enclofit-pla-0.2.ini
for name in esp32-base raspberry-pi-base large-box-base; do
  prusa-slicer --export-gcode \
    --load out/gcode-baseline/enclofit-pla-0.2.ini \
    --center 125,105 \
    --output "out/gcode-single-shell/${name}.gcode" \
    "out/${name}.stl" > "out/gcode-single-shell/${name}.log" 2>&1
  echo "$name exit:$?"
done
for name in esp32-lid raspberry-pi-lid large-box-lid; do
  prusa-slicer --export-gcode \
    --load out/gcode-baseline/enclofit-pla-0.2.ini \
    --center 125,105 --rotate-x 180 \
    --output "out/gcode-single-shell/${name}-flipped.gcode" \
    "out/${name}.stl" > "out/gcode-single-shell/${name}-flipped.log" 2>&1
  echo "$name exit:$?"
done
# 流形口径：prusa-slicer --info out/<name>.stl
# 独立校验：python3 tools/validate_stl.py out/<name>.stl
```

统计口径同 §3（层数 = `;LAYER_CHANGE` 计数；时间/耗材取 G-code
尾部估算，含 brim）。六文件全部切片成功，日志无警告/错误/修复
提示（`69 => Alert if supports needed` 为进度步骤名）。

| 文件 | 方向 | 层数 | 预计时间 | 耗材 mm / g | G-code 字节 | 支撑段 |
|---|---|---|---|---|---|---|
| esp32-base | 建模方向 | 108 | 1h 34m 20s | 4655.34 / 13.88 | 1,647,771 | 0 |
| esp32-lid | 翻面 | 33 | 51m 10s | 2239.58 / 6.68 | 371,902 | 0 |
| raspberry-pi-base | 建模方向 | 150 | 4h 5m 18s | 12841.45 / 38.30 | 2,875,750 | 0 |
| raspberry-pi-lid | 翻面 | 35 | 1h 46m 51s | 5067.84 / 15.12 | 900,027 | 0 |
| large-box-base | 建模方向 | 290 | 14h 25m 49s | 53942.96 / 160.89 | 9,443,541 | 0 |
| large-box-lid | 翻面 | 40 | 5h 45m 4s | 17462.60 / 52.08 | 2,543,892 | 0 |

整套耗材（含 brim）：esp32 20.56 g、raspberry-pi 53.42 g、
large-box 212.97 g。与历史基线对照：底盒层数不变、时间/耗材仅
秒级/0.01 g 级漂移；盖板翻面与 §5 基线翻面对照一致（层数相同，
耗材相同），且相对 §4 建模方向盖板（需支撑）省时省料——
**盖板建议翻面打印**。无数量级漂移，符合 §6 的复切验收口径。

流形口径（与 §6 历史表对照）：六文件 `tools/validate_stl.py`
全 PASS（边界边 0、非流形边 0、水密），PrusaSlicer `--info`
六件 `manifold=yes`、`number_of_parts=1`。

| 文件 | 三角面 | χ（欧拉示性数） | validate_stl.py | PrusaSlicer --info |
|---|---|---|---|---|
| esp32-base | 1454 | 0 | PASS | manifold=yes, parts=1 |
| esp32-lid | 1052 | −6 | PASS | manifold=yes, parts=1 |
| raspberry-pi-base | 1518 | 0 | PASS | manifold=yes, parts=1 |
| raspberry-pi-lid | 1996 | −22 | PASS | manifold=yes, parts=1 |
| large-box-base | 1646 | 0 | PASS | manifold=yes, parts=1 |
| large-box-lid | 2572 | −30 | PASS | manifold=yes, parts=1 |

被切单壳 STL 的 sha256（前 12 位）：esp32-base 332eb786a4d2、
esp32-lid cbd51aa47d23、raspberry-pi-base accfb419b454、
raspberry-pi-lid 5c300fccb203、large-box-base 089a3658e6f9、
large-box-lid fd4fd665eb01。STL 与本节数据对不上时，先核对哈希。

**未真打印、未实物装配验证**：本节只证明单壳网格拓扑与切片
估算，未上机，未验证尺寸配合、层间强度、翘曲与表面质量；
G-code start/end 为通用占位，上机前必须按目标打印机改。
