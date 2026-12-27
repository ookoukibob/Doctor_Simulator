# 清理 `docs/` 下多余历史过程文档（2026-12-27 22:39）

## 1. 修改目标
删除 `docs/` 中已完成的历史重构计划、阶段验收、早期交接提示词、持续审计流水及 `superpowers` 临时设计/计划文档（共 45 个文件），保留现役架构说明、AI Agent 核心文档与开源许可文件。

## 2. 修改原因
- 上述 45 个文档均为历史开发、重构（R8/R9/R10/C1/C2/W2/U1/U2/P2）及临时修复的过程产物，对应代码与回归测试均已合入主线，且不参与任何运行时或测试逻辑。
- 保留过多过时草稿会增加后续开发者与 AI Agent 检索上下文时的噪音，相关架构事实已沉淀至 `docs/AGENT_CODE_MAP.md` 与 `docs/architecture.md`。

## 3. 修改内容
- **删除文件（45 个）**：
  - `docs/continuous-audit-log.md`（1 个）
  - `docs/refactor/` 目录全部文件（20 个）
  - `docs/refactor-phase1-data-static-audit.md`、`docs/refactor-phase1-test-evidence.md`（2 个）
  - `docs/codex-repair-handoff.md`（1 个）
  - `docs/medication-fix-prompt.md`、`docs/medication-fix-verification.md`、`docs/medication-route-audit.csv`、`docs/medication-route-data-audit.md`（4 个）
  - `docs/superpowers/` 目录全部文件（`plans/` 10 个 + `specs/` 7 个，共 17 个）
- **保留文件（5 个核心文档 + 本目录 `docs/changes/`）**：
  - `docs/AGENT_CODE_MAP.md`、`docs/AGENT_RULES.md`、`docs/architecture.md`、`docs/third-party-notices.md`、`docs/licenses/Apache-2.0.txt`
- **同步文档**：更新 `docs/AGENT_CODE_MAP.md` 第 4.6 节与第 9.2 节中对 `docs/` 文件数的描述。

## 4. 影响范围
- **代码/引擎/数据/测试**：无影响（静态检索确认无源码、构建脚本或测试依赖上述被删文件；无需重建 `web/generated/engine.js`）。
- **文档外链**：`README.md` 第 76 行仍保留指向 `docs/continuous-audit-log.md` 的链接，`docs/architecture.md` 第 73 行仍引用 `docs/refactor/*` 与 `continuous-audit-log.md`（本次未修改这两个文件，后续按需清理链接）。

## 5. 验证结果
- 执行 `python3 tools/published_assets.py`：通过（`OK: 39 local published assets; 39 index/CSS runtime dependencies`）。
- 执行 `python3 tests/data/project-layout.py`：通过（`Ran 4 tests in 0.323s - OK`）。
- 未执行 Rust/WASM/Browser 测试（本次未修改任何代码、数据或发布资源）。

## 6. 当前状态
- 已完成全部 45 个指定历史文档的清理。
- 后续注意：如需消除断链，可清理 `README.md` 第 76 行与 `docs/architecture.md` 第 73 行的旧文档链接。
