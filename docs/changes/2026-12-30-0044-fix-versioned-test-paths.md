# 静态资源版本化后的 HUD 模块顺序测试兼容（2026-12-30 00:44）

## 1. 修改目标
修复添加缓存版本号后，HUD 经典脚本模块顺序回归不能识别真正资源文件路径的问题。

## 2. 修改原因
原测试从 HTML 提取 script src 后直接按文件名比较并读取磁盘。例如 `workflow.js?v=269a79546250` 是浏览器的缓存区分 URL，而不是磁盘文件名，导致既有入口定位断言错误地失败。生产入口加载顺序和实际模块功能并未改变。

## 3. 修改内容
- `tests/auxiliary/hud-queue-model.cjs`：提取 src 后仅使用不含查询串和片段的路径；保留顺序、模块唯一性、真实文件读取、VM 执行、单一初始化监听和功能符号断言。

## 4. 影响范围
仅测试解析 HTML 资源路径，不改变生产逻辑、UI 资源版本、病例数据、引擎或存档。

## 5. 验证结果
- 原测试在 active 全套第 133 项实际失败，原因是未识别 workflow.js 的新版本 URL；修复后 `node tests/auxiliary/hud-queue-model.cjs` 3/3。
- `python3 tools/validate-local.py auxiliary --keep-going` 复跑辅助组 11/11，Node 语法和 git diff 检查均通过。

## 6. 当前状态
修复完成，纳入当前待提 PR。无需重新构建 WASM。
