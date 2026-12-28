# 奶蛙接入后回归兼容修正（2026-12-28 23:21）

## 1. 修改目标
- 保证既有存档并发测试和精确六秒空闲提示测试兼容真实的启动公告。

## 2. 修改原因
- 局部 VM 测试不加载弹窗模块，直接调用调度函数会导致 ReferenceError。
- Playwright 假时钟在重载前暂停，新页面公告依赖的 setTimeout(0) 无法执行，导致测试超时；正常浏览器并无此问题。

## 3. 修改内容
- `web/state/action-controller.js` 对公告调度、重置解锁音效状态的可选依赖添加 typeof 检测；实际页面保留原有真实启动公告调用。
- `tests/browser/idle-clinical-hint.cjs` 重载前恢复测试时钟，真实公告关闭后重新暂停时钟；保留六秒及各状态断言。

## 4. 影响范围
- 仅兼容部分测试环境，不改游戏六秒提示、临床规则、公告启动频率、音效或 WASM。

## 5. 验证结果
- `node --check web/state/action-controller.js` 与 `tests/auxiliary/browser-save-conflict.cjs` 通过，重新运行辅助回归 11/11。
- `tests/browser/idle-clinical-hint.cjs` 重新运行桌面、移动端及危重患者优先组三组通过，六秒原断言完整。

## 6. 当前状态
- 两处回归均修复，未修改旧存档或 GitHub。
