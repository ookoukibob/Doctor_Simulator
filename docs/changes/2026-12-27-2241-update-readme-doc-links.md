# 同步更新 README.md 文档引用（2026-12-27 22:41）

## 1. 修改目标
移除 `README.md` 中指向已删除文件 `docs/continuous-audit-log.md` 的失效链接，并同步更新 `docs/` 目录说明与现役文档入口。

## 2. 修改原因
上一轮清理 `docs/` 后，`docs/continuous-audit-log.md` 已被删除，`README.md` 第 69 行与第 76 行仍保留旧的目录描述与断链，需同步指向现役文档 `docs/AGENT_CODE_MAP.md` 与 `docs/AGENT_RULES.md`。

## 3. 修改内容
- `README.md`（顶层文档）：
  - 第 69 行：将目录注释从「架构与持续审计文档」更新为「架构、Agent 知识地图、规范与变更记录」。
  - 第 76 行：移除失效链接 `[持续审计日志](docs/continuous-audit-log.md)`，补充 `[代码知识地图](docs/AGENT_CODE_MAP.md)` 与 `[Agent 开发规则](docs/AGENT_RULES.md)`。

## 4. 影响范围
- 仅影响顶层文档 `README.md` 的说明与链接；不影响引擎、前端、数据、构建产物或任何测试用例。

## 5. 验证结果
- 执行相对链接检查脚本核验 `README.md` 内全部本地 Markdown 链接均指向存在文件：通过。
- 执行 `python3 tools/published_assets.py`：通过（39/39 发布资源匹配）。
- 未执行 Rust/WASM/Browser 测试（仅文档修改）。

## 6. 当前状态
- 已完成，无剩余问题。
