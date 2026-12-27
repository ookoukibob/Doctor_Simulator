# 为除精神科外各科补充 50 个病例（2026-12-27 23:30）

## 1. 修改目标
- 在保持精神科 220 例不变的前提下，为其余 15 个专科各新增 50 个去标识化教学病例，使全库病例从 1,082 例扩展到 1,832 例。

## 2. 修改原因
- 根因分析：现有专科库每科约 56–60 例，用户要求按真实且不与现有正确诊断重合的病种扩库，并补全检查、用药、手术、留观和转介字段。
- 方案选择：沿用现有科室三文件结构和 `case-index.json` 末尾追加规则；新病例诊断取公开指南中的真实病种表型，病历与数值按教学需要虚构。未改冻结发布基线。

## 3. 修改内容
- `database/departments/*/cases.json`：15 个非精神科各追加 50 例，ID 形如 `add_<科室>_<病种>`。每例补齐病历、鉴别诊断、推荐检查、用药/干扰药、转介；部分病例补手术方案。
- `database/departments/*/exams.json`：为每个新病例写入该科全部检查的 `resultsByCase` 覆盖。
- `database/departments/cardiology/drugs.json`：新增 `tafamidis`，供心脏淀粉样变病例引用。
- `database/manifests/case-index.json`：在原 1,082 行前缀之后追加 750 个 `[case_id, null]`。
- `web/generated/engine.js`：按新数据库重建。
- `README.md`、`docs/AGENT_CODE_MAP.md`：同步病例规模与科室计数。
- 测试 oracle：将现役用例中的 1,082 例及相关路由计数更新为扩库后的实际值；`--release-baseline` 仍按冻结 1,082 例审计，扩库后应报告计数差异。

## 4. 影响范围
- 病例目录、WASM 内嵌数据库、图鉴总数、普通用药/转介矩阵和存档合法索引上限。
- 原 1,082 例顺序与旧槽未改。精神科未扩库。
- 需要重建 `web/generated/engine.js`，并已更新 `docs/AGENT_CODE_MAP.md`。

## 5. 验证结果
- `python3 tools/validate_specialties.py`：通过，`1832 case IDs`，专科组合 `124336`。
- `python3 tests/data/specialties-manifest.py`：通过（1 项因未设置 `SPECIALTY_BUILD_SCRIPT` 跳过）。
- `python3 tools/verify-generated-local.py labs`：通过，生成化验文件未变化。
- `python3 engine/build.py` 与 `python3 tools/verify-engine-bundle.py`：通过。
- `node tests/wasm/medication-wasm.cjs`、`ordinary-feedback-matrix.cjs`、`treatment-routes.cjs --expect-fixed`、`feedback-coverage-wasm.cjs`、`alternate-feedback-matrix.cjs`、`playtest-case-report-data.cjs`、`playtest-surgery-plans.cjs`、`cardiology-smoke.cjs`：通过。
- `node tests/auxiliary/lab-guide.cjs`：通过，`16 departments, 1832 cases`。
- Rust：`all_departments_start_resume_and_stay_in_their_own_pool`、`migrate_unversioned_visits_and_history_only_once`、`published_slots_match_both_catalog_orders` 通过。
- 未执行完整 browser 套件和 `python3 tools/validate-local.py data` 的发布闭合步骤。后者当前会被工作区未跟踪的宣传稿、`发布包/` 和 `.DS_Store` 拦住，与本次扩库无关。

## 6. 当前状态
- 15 科各 50 例已写入并通过数据校验与核心 WASM 回归。
- 新病例是依据公开病种表型编写的教学情景，不是可识别的真实患者记录。
- 留观路径仍以原有精神科病例为主；新增专科病例以用药、转介和适用手术为主，避免破坏既有留观矩阵。
