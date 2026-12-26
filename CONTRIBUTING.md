# 贡献指南 / Contributing

感谢你考虑为 Enclofit 做贡献。
Thanks for considering a contribution to Enclofit.

接口在 v0.x 期间可能变动；较大的贡献请先开 issue 说明意图，避免与正在进行的工作冲突。
Interfaces may change during v0.x; for larger contributions please open an issue first to avoid colliding with work in progress.

---

## 核心原则 / Core principle

**新零件族 = 新模板 + 新验收断言。**
**A new part family = a new template + new acceptance assertions.**

本项目刻意保持窄范围：只承诺已验证的零件族（当前为电子外壳底盒 + 上盖）。扩大范围的方式不是加通用建模能力，而是逐个加入有完整参数域约束和自动验收的新模板。没有验收断言的模板不会被合并——这是硬性要求，不是风格偏好。

This project is deliberately narrow: it only promises verified part families (currently the electronics enclosure base + lid). Scope grows by adding templates with complete parameter-domain constraints and automated acceptance, one family at a time — not by adding general-purpose modeling. Templates without acceptance assertions will not be merged. That is a hard requirement, not a style preference.

---

## 如何添加新零件族模板 / Adding a new part-family template

1. **先开 issue 讨论。** 说明：零件族是什么、目标用户是谁、参数有哪些（每个参数的物理含义与单位，默认毫米）、参数域范围、打算断言哪些尺寸。维护者确认范围后再动手，避免做完才发现超出项目定位（例如通用 CAD / text-to-CAD 方向不会被接受）。
2. **定义参数域。** 每个参数都要有合法范围与拒绝理由：超出范围时报错并说明原因，绝不静默生成坏模型。注意参数之间的耦合约束（例如圆角半径与壁厚、间隙与配合尺寸）。
3. **实现模板。** 遵循现有模板的结构与命名：参数解析、域校验、几何生成、导出、验收五段分明；生成逻辑与验收逻辑分离，验收必须测量**生成结果**，而不是复述输入参数。
4. **写验收断言**（见下一节）。这是模板的一部分，不是可选附件。
5. **加示例。** 在 `examples/` 下提供至少一个该零件族的参数预设，并说明其用途；示例尺寸不得宣称为对某个具体产品的适配承诺，除非你实际验证过并注明验证方式。
6. **更新 README。** 在中英双语两部分同步登记新零件族：它承诺什么、不承诺什么、参数表、示例命令。只更新一种语言的 PR 会被要求补齐另一种。
7. **提交 PR。** 描述中写明：新零件族、参数域、断言清单、你实际运行过的验证命令与结果。未实际运行的验证不要写成已通过。

### 验收断言要求 / Acceptance-assertion requirements

每个零件族的断言至少覆盖以下类别（按零件族特点增删，但删减需在 PR 中说明理由）：

- **关键外形尺寸**：由参数推导的期望值与实测值在容差内一致；容差需写明数值与依据（如打印工艺、浮点误差）。
- **关键内腔 / 配合尺寸**：装配对象真正需要的净空不小于参数要求；配合间隙等于设定值（容差内）。
- **最小壁厚 / 最小特征尺寸**：实测最小值不低于参数设定（容差内），防止“参数写了 2mm、实际某处只有 0.8mm”。
- **模型完整性**：每件为单一闭合流形壳（单边连通分量、边界边/非流形边为 0）、体积为正且与解析体积对表、欧拉示性数与亏格期望一致、无退化面、包围盒正确；壳结构必须如实声明——当前 CLI 已是真单壳直构（报告 `components` 每件一项 `base_single_shell`/`lid_single_shell`，`checks` 含 `<part>_single_manifold_shell` 与 `<part>_euler_characteristic`；2026-12-26 三组示例六文件独立校验全 PASS、PrusaSlicer `manifold=yes`/`number_of_parts=1` 并已实切，见 `docs/slicing.md`），但**尚未真打印**，故仍不得宣称 print-ready 或已验证配合/强度。新模板若是多组件共面接触壳（靠切片器 union），不得宣称 watertight/print-ready；声称单壳水密的模板须附逐边配对、单分量、χ 等证据，声称 print-ready 还须真机打印验证。
- **参数域边界**：每个参数的最小、最大值各至少一个用例；域外参数必须被拒绝（有测试证明拒绝行为），而不是生成模型。
- **失败行为**：任一断言失败时退出码非零、报告指出失败的断言与实测/期望值；不得产出看似成功的文件。

断言应可自动运行（一条命令跑完全部），并在 PR 中附运行结果。只附截图、不附断言运行结果的模板 PR 不会被合并。

---

## Good first issue 建议清单 / Suggested good first issues

适合第一次贡献的方向（动手前仍请先在对应 issue 下留言认领；没有现成 issue 时先开一个）：

- [ ] README 中英文对照校对：找出两部分不一致、缺失或表述含糊之处并修正。
- [ ] 为现有外壳模板补一个 `examples/` 参数预设，并写明适用场景与尺寸来源。
- [ ] 演示页（`demo/`）无障碍改进：滑杆键盘操作、数值输入与滑杆同步、参数范围提示。
- [ ] CLI 报错文案改进：参数域拒绝时给出可操作的修正建议（如“壁厚至少 X，因为……”）。
- [ ] 为参数域边界补测试用例：某个参数的最小/最大值、域外拒绝行为。
- [ ] 验收报告可读性：失败断言的实测值、期望值、容差对齐展示。
- [ ] 文档：补充“如何量你的电路板”图文说明（长、宽、高、最高元件、接口位置）。
- [ ] `.gitignore` / 仓库卫生：补充常见编辑器与操作系统生成物（保持示例 STL 例外策略不变）。

不适合作为 first issue 的：新零件族模板（范围大，需先讨论）、STEP 导出（第二期规划）、任何通用 CAD / text-to-CAD 方向。

---

## 代码规范 / Code conventions

- **语言与格式**：Rust 代码提交前运行 `cargo fmt`；`cargo clippy` 无警告（确需 `#[allow(...)]` 时在代码旁注明理由）。
- **测试**：新逻辑带测试；修 bug 先写能复现的失败测试。提交前运行全部测试与验收断言，并在 PR 中如实报告结果——没跑就写没跑。
- **错误处理**：面向用户的错误要说明“哪个参数、为什么不行、怎么改”；不要用 panic 处理用户输入错误。
- **单位**：内部与接口统一毫米（mm）；任何例外必须在参数名或文档中显式标注。
- **命名**：JSON 参数名用完整的英文 snake_case（如 `wall_thickness`），不用缩写；CLI 标志用 kebab-case（如 `--params`、`--out`）；模板与零件族命名与 README 登记一致。
- **依赖**：新增依赖需在 PR 中说明用途、体积与维护状态；能用标准库解决的不加依赖。
- **生成物不入库**：`target/`、`out/` 与生成的 STL 等不提交（见 `.gitignore`）；`examples/` 下经评审的示例 STL 是唯一例外，提交时需说明其参数来源与验收结果。
- **文档双语**：README 改动中英同步；其他文档至少中文或英文完整一种，欢迎补齐另一种。
- **提交信息**：一句话说清做了什么、为什么；涉及新零件族时在标题中注明零件族名。

## 许可 / License

提交贡献即表示你同意你的贡献以 MIT 许可发布（见 [LICENSE](LICENSE)）。
By contributing, you agree that your contributions are licensed under the MIT License(see [LICENSE](LICENSE)).
