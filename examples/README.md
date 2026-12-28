# Enclofit 示例参数

Enclofit 参数化电子外壳生成器（底盒 + 上盖）的示例参数文件。尚未真打印验证，不宣称 print-ready。所有长度单位为 mm。

## 参数口径

| 参数 | 含义 |
| --- | --- |
| `inner_length` / `inner_width` / `inner_height` | 内腔长 / 宽 / 高 |
| `wall_thickness` | 壁厚 |
| `corner_radius` | 外壳圆角半径 |
| `screw_hole_diameter` | 螺丝孔直径 |
| `screw_post_inset` | 螺丝柱中心距内腔角部的内缩距离 |
| `vent_enabled` / `vent_slot_count` | 是否开散热槽 / 散热槽数量（关闭时槽数为 0） |
| `cable_enabled` | 是否开线缆口 |
| `cable_width` / `cable_height` | 线缆口宽 / 高（关闭时保留合规数值，不生效） |
| `cable_position` | 线缆口中心距内腔长边左端的距离；居中时等于 `inner_length / 2` |
| `_comment` | 说明字段：适用板卡与尺寸依据，生成器应忽略未知/说明字段 |

外形长宽的预期值 = 内腔长宽 + 2 × 壁厚。总高取决于底盒/上盖的分高与顶底厚度设计，
验收时以「内腔高 = `inner_height`」为准，不直接用总高对表。

## 怎么跑

在项目根目录执行：

```bash
cargo run --release -- --params examples/raspberry-pi.json --out out/raspberry-pi
cargo run --release -- --params examples/esp32.json        --out out/esp32
cargo run --release -- --params examples/arduino-uno.json  --out out/arduino-uno
cargo run --release -- --params examples/raspberry-pi-zero-2-w.json --out out/raspberry-pi-zero-2-w
cargo run --release -- --params examples/raspberry-pi-pico.json --out out/raspberry-pi-pico
cargo run --release -- --params examples/arduino-nano.json --out out/arduino-nano
cargo run --release -- --params examples/large-box.json    --out out/large-box
cargo run --release -- --params examples/invalid-wall.json --out out/invalid-wall
```

## 每个示例的预期验收结果

### raspberry-pi.json（树莓派类板卡）

- 内腔 90×62×28，壁厚 2，圆角 4，螺丝孔径 3。
- 预期：正常生成底盒 + 上盖，退出码 0；外形长宽约 94×66；
  散热槽开启（8 槽）；线缆口开启，12×8、居中于长边。
- 尺寸依据见文件内 `_comment`：板身 85×56 为公开机械尺寸常见口径，
  未含接口凸出与线缆弯折，内腔已留单边约 2.5~3mm 间隙，装配前以实测为准。

### esp32.json（ESP32 开发板，薄壁）

- 内腔 58×38×20，壁厚 1.6，圆角 3，螺丝孔径 2.5。
- 预期：正常生成底盒 + 上盖，退出码 0；外形长宽约 61.2×41.2；
  散热槽关闭（无槽）；线缆口开启，10×6、居中于长边。
- 尺寸依据见 `_comment`：开发板各厂尺寸差异大，51×28 仅为常见量级参考，
  内腔已留单边约 3.5~5mm 间隙，装配前以实测为准。

### arduino-uno.json（Arduino Uno 类板卡）

- 内腔 74×59×32，壁厚 2，圆角 4，螺丝孔径 3。
- 预期：正常生成底盒 + 上盖，退出码 0；外形长宽约 78×63；
  散热槽开启（6 槽）；线缆口开启，14×8、居中于长边。
- 尺寸依据见文件内 `_comment`：板身 68.6×53.4 为公开机械尺寸常见口径，
  未含 USB-B 口、电源座凸出与扩展板高度，内腔已留单边约 2.7~2.8mm 间隙，
  接口凸出方向与装配前实测为准。

### raspberry-pi-zero-2-w.json（Raspberry Pi Zero 2 W 类板卡）

- 内腔 71×36×20，壁厚 1.8，圆角 3.5，螺丝孔径 2.5。
- 预期：正常生成底盒 + 上盖，退出码 0；外形长宽约 74.6×39.6；
  散热槽开启（4 槽）；线缆口开启，14×7、居中于长边。
- 尺寸依据见文件内 `_comment`：板身 65×30 为官方产品页/产品简报口径
  （与初代 Zero / Zero W 同尺寸），未含接口插头与线缆弯折，内腔已留
  单边 3mm 间隙；线缆口不与某个具体接口逐一对位，装配前以实测为准。

### raspberry-pi-pico.json（Raspberry Pi Pico / Pico 2 类板卡）

- 内腔 57×27×18，壁厚 1.6，圆角 3，螺丝孔径 2.5。
- 预期：正常生成底盒 + 上盖，退出码 0；外形长宽约 60.2×30.2；
  散热槽开启（3 槽）；线缆口开启，10×6、居中于长边。
- 尺寸依据见文件内 `_comment`：板身 51×21 为官方数据手册口径
  （Pico W / Pico 2 W 同尺寸），micro-USB 口在短边一端且略凸出板边；
  内腔已留单边 3mm 间隙。线缆口在长边前壁、不与 micro-USB 口对位，
  插着 USB 线合盖需按插头实测改参数，装配前以实测为准。

### arduino-nano.json（Arduino Nano 类板卡）

- 内腔 51×24×16，壁厚 1.6，圆角 3，螺丝孔径 2.5。
- 预期：正常生成底盒 + 上盖，退出码 0；外形长宽约 54.2×27.2；
  散热槽开启（3 槽）；线缆口开启，10×6、居中于长边。
- 尺寸依据见文件内 `_comment`：板身 45×18 为公开机械尺寸常见口径，
  未含 USB 口凸出与排针高度，内腔已留单边 3mm 间隙。线缆口在长边
  前壁、不与短边 USB 口对位，插着 USB 线合盖需按插头实测改参数，
  装配前以实测为准。

### large-box.json（大尺寸通用盒）

- 内腔 160×110×55，壁厚 3，圆角 6，螺丝孔径 4。
- 预期：正常生成底盒 + 上盖，退出码 0；外形长宽约 166×116；
  散热槽开启（12 槽）；线缆口开启，20×12、居中于长边。
- 无特定对应板卡，装入具体硬件前按实物（含电池、线束弯折）复核间隙。

### invalid-wall.json（无效示例：壁厚过薄，演示拦截）

- 壁厚 0.5，其余参数均为正常值，拦截应只由壁厚触发。
- 预期：校验阶段报错拒绝生成，退出码非 0，错误信息指出 `wall_thickness`
  过小；**不产出**底盒/上盖模型文件。若此文件被正常生成，视为校验缺失。
- 本文件不可用于打印；壁厚改至合规范围后其余参数可正常生成。

## JSON 合法性

每个文件含 `_comment` 说明字段；`_` 前缀键被忽略，其余未知键会被拒绝（exit 2）。
