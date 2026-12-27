---
description: Doctor Simulator 项目 AI 编程 Agent 核心开发规范与强制代码变更记录约束（docs/changes/）。
---

# Doctor Simulator — AI Agent 开发与变更记录规则

本文件定义在本仓库（`Doctor_Simulator`）中工作的 AI 编程 Agent 必须严格遵守的长期工程规范。所有参与分析、修复、重构、数据维护或测试任务的 Agent 在动手修改任何文件前，须先阅读本规则与 [docs/AGENT_CODE_MAP.md](./AGENT_CODE_MAP.md)。

---

## 一、上下文与代码库使用规范

1. **优先读取代码知识地图**：首次定位模块、调用链、文件职责或测试入口时，优先查阅 [docs/AGENT_CODE_MAP.md](./AGENT_CODE_MAP.md) 与历史变更目录 `docs/changes/`，避免反复全仓遍历浪费上下文。
2. **以实际代码与配置为准**：所有分析、方案与修改说明必须基于当前工作区真实文件，严禁凭猜测假设不存在的接口、规则或行为。
3. **尊重架构单一事实源**：
   - 临床资格、时间推进、评分、存档迁移均由 Rust/WASM 引擎（`engine/src/`）单点裁决；前端（`web/`）仅做状态投影、交互采集与视觉呈现，不得在浏览器侧重算业务规则或绕过引擎校验。
   - 科室目录路径以 `database/manifests/specialties.json` 为唯一权威（如 `ent` 对应 `departments/otorhinolaryngology`），不得硬编码拼接目录名。
4. **禁止手工编辑自动生成或冻结文件**：
   - `web/generated/engine.js`：修改 `engine/` 或 `database/` 后必须运行 `python3 engine/build.py` 重建并经 `python3 tools/verify-engine-bundle.py` 核验。
   - `database/generated/simulated-labs.json`：必须由 `python3 tools/build_simulated_labs.py` 生成。
   - `database/manifests/release-baseline.json` 与 `database/manifests/case-index.json` 前 1,082 行前缀：保持冻结与顺序不变；新增病例仅可在 `case-index.json` 末尾追加 `[case_id, null]`。
   - 根目录布局与静态发布闭包受 `tests/data/project-layout.py` 与 `tools/published_assets.py`（`.assetsignore`）强校验；不得在根目录随意新增未忽略文件或破坏 `index.html` 的经典 `<script>` 加载顺序。

---

## 二、强制代码变更记录约束（`docs/changes/`）

`docs/changes/` 是本项目的长期变更知识库，用于帮助后续 Agent 快速理解代码演进、设计决策与历史缺陷，避免重复排查已知问题。

### 2.1 触发条件
- **每次独立修改项目代码、配置、数据或测试后**，必须在 `docs/changes/` 下新建一份独立的 Markdown 变更记录。
- 即使改动很小（如单行修复、常量调整、配置微调），也必须创建变更记录并写明原因与具体变化。
- 多轮修复、阶段性重构或持续测试中，**每轮产生独立代码变更时，都必须新建独立文件**。
- **例外**：仅单纯维护变更记录本身（未修改项目代码/配置/数据/测试）时，不需要递归创建新的变更记录。

### 2.2 文件路径与命名规则
- 目录：项目根目录下的 `docs/changes/`（目录不存在时自动创建）。
- 命名格式：`YYYY-MM-DD-HHmm-<english-task-name>.md`
  - 时间戳采用当前本地时间（24 小时制，精确到分钟）。
  - `<english-task-name>` 使用简短、语义清晰的小写连字符英文（kebab-case）。
  - 示例：`docs/changes/2026-12-27-2230-fix-patient-queue.md`
- **不可变性规则**：每次独立修改或修复必须创建新文件，**严禁覆盖、删除或合并**已有的历史变更记录。

### 2.3 必备章节与内容模板

每份变更记录必须包含以下 6 个完整章节，可直接使用下列模板：

```markdown
# <简明中文标题>（YYYY-MM-DD HH:mm）

## 1. 修改目标
- 说明本次任务要解决的具体问题或实现的需求。

## 2. 修改原因
- 根因分析：原有实现的缺陷、触发条件或约束冲突。
- 方案选择：为什么采用当前方案，而非其他备选方案。

## 3. 修改内容
- 逐项列出涉及的文件路径、所属模块、函数/符号名及其具体变化。
- 明确说明修改前后的行为差异（禁止直接粘贴整文件源代码）。

## 4. 影响范围
- 涉及的业务逻辑、数据结构、接口/ABI、存档兼容性、用户体验及其他依赖模块。
- 是否需要重建 `web/generated/engine.js` 或更新 `docs/AGENT_CODE_MAP.md`。

## 5. 验证结果
- 列出实际执行的测试/构建命令及真实结果（通过 / 失败 / 关键断言摘要）。
- 明确列出本次未执行或无法验证的部分及原因。

## 6. 当前状态
- 是否已完成；若存在剩余问题、已知风险或后续注意事项，逐条说明。
```

### 2.4 强制红线
1. **同步完成**：变更记录必须与代码修改在同一次任务中同步完成，不得留到任务结束后补写或遗漏。
2. **严禁虚构**：所有改动描述与验证结果必须 100% 来自实际代码与真实命令输出；禁止编造测试通过、隐藏失败项或夸大修复效果。
3. **精炼与安全**：不得将完整源代码、密钥、访问凭据、个人敏感信息或大段原始终端日志粘贴进变更记录。
4. **交付前核对**：在提交代码或向用户宣布任务完成前，必须对照 `git status` 与 `git diff` 核验：
   - 对应的 `docs/changes/YYYY-MM-DD-HHmm-<english-task-name>.md` 已创建且命名合规；
   - 记录中列出的文件、函数与行为变化与实际 `git diff` 完全一致；
   - 未误改、覆盖或删除任何既有变更记录。

---

## 三、开发任务执行清单（Pre-Flight & Post-Flight）

| 阶段 | 必须核对事项 |
| --- | --- |
| **修改前** | 查阅 `docs/AGENT_CODE_MAP.md` 定位边界与测试组；检查 `docs/changes/` 确认相关模块历史决策。 |
| **修改中** | 遵守引擎/前端职责边界；不手改生成产物；新增测试须同步登记到 `tests/local-suites.json`。 |
| **验证期** | 运行对应最小充分测试组（如 `python3 tools/validate-local.py rust` / `wasm` / `data` / `browser`）；若改引擎或数据库，先运行 `python3 engine/build.py` 与 `python3 tools/verify-engine-bundle.py`。 |
| **交付前** | 新建并核对 `docs/changes/YYYY-MM-DD-HHmm-<english-task-name>.md`；对照 `git diff` 确认一致性；若架构/文件/符号有变化，按 `docs/AGENT_CODE_MAP.md` 第 9.3 节增量同步知识地图。 |
