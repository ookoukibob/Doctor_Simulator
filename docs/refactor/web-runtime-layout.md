# W2 · Web 运行时与状态边界

以已整合 B1–B4 源码为基线，只拆 classic scripts，不改变 ABI、公有 JS 函数/全局状态、状态机、事件/计分或存档规则。不引入 ESM、异步脚本加载器、网络服务与构建器；`index.html` 双击 file:// 仍是正式入口。

## 责任与加载拓扑

| 脚本 | 所有权 |
|---|---|
| `engine.js` | 现有内嵌 WASM 生成物；本阶段原样 |
| `web/runtime/storage.js` | 私有每 host 存档 baseline、原文备份、同步 CAS/persist、每动作保存错误、跨页 Web Lock；view 不加写锁 |
| `web/runtime/engine-host.js` | Wasm ABI bytes、随机源、恢复告警/迁移反馈、目录缓存和逐动作 host dispatch；存储只经上层合同 |
| `web/runtime/viewport.js` | DOM zoom/窗口和 visualViewport 物理适配 |
| `browser.js` | 保留科室演示开关及唯一 host 初始化/兼容 `window.__TAURI__.core.invoke` 入口 |
| `web/state/view-state.js` | committed snapshot 和 `gameState` 派生患者投影、状态标签和目录引用；图鉴计算交给后续独立 owner |
| `web/state/preferences.js` | 已确认偏好与 effects，局部 patch draft，设置提交后的更新 |
| `web/state/session-flow.js` | start/next/retry/resume/resetPanels 导航意图和会话UI边界 |
| `web/state/action-controller.js` | 串行请求、busy 门闩、错误/确认结果、通知增量、加载和动作反馈生命周期 |
| `bridge.js` | 最终唯一页面 bootstrap；首次只读 view 及全局弹窗键盘监听 |

当前 UI 经典脚本通过同名函数使用上述全局接口，加载顺序由 index 明示。仅根入口启动 host/首次 view，其他模块无额外 engine 初始化。测试 VM 只载入其依赖，从项目真实入口顺序衍生，而不导入 UI 毫不相关脚本。

## 迁移步骤与验收

- 基线：固定 RNG 真实 file:// 浏览器 trace（初始只读、开班、提示提交/失败、合法等待、重载/继续），比较实际 WASM 与存档原文 SHA-256、快照序列和患者投影；原回归独立保存/CAS、空锁只读、备份/回滚/reload。
- 先提取 host 存储事务边界与 viewport，维持同步 CAS→备份→读取内存→主存档写入→更新 baseline 次序；锁继续覆盖完整引擎动作，不包裹只读 view。
- 再按上表从 bridge 搬移状态/偏好/session/action；偏好确认逻辑不得变回乐观写入。引导/布局/教程的 UI 实现留在原模块。
- 新增脚本纳入原入口顺序、VM 精确依赖和本机递归语法检查；secure-origin fixture 只允许项目内实际静态脚本。执行所有现役浏览器及存档/临床/WASM桥接合同，并比较前后 trace 的全部哈希；不以纯 mock 替代实际 file:// 页面。
- 保持 `engine.js` / Rust / 数据无差异；不得触发远端 CI。进一步的 UI、图鉴、稳定阻断码由各阶段 owner 接续，不在 W2 重写。
