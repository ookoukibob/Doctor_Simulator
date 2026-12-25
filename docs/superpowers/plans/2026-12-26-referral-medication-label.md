# 异步转介、用药和患者标签实施计划
> **For agentic workers:** Use superpowers:subagent-driven-development or superpowers:executing-plans; test first; each task commits independently.
**Goal:** 用户明确三项优化，可在全库 Web 游戏中完整使用。
**Architecture:** Rust WASM 为状态源，沿用事件调度、回诊床位优先级和延时接诊机制；JS 从当前状态派生展示。
**Tech Stack:** Rust, WebAssembly, vanilla JS, Node.js and Playwright.
**Spec:** docs/superpowers/specs/2026-12-26-referral-medication-label-design.md
## Global Constraints
旧版兼容不作为要求；真实玩家存档不接触；当前版持久化验证；不改病例医学数据、计分、独立留观要求及危重时间规则；不推送/发布。
## Tasks
- [ ] A: 异步转介。engine/src/clinical.rs, lib.rs, shift.rs, options.rs, screens.js, dialogs.js 等；先写 RED 测试，证明提交不推进时钟、不奖励、离床；到期前仍等待，到期时正确/错误结果、回原类型床位、满床回诊优先、同步检查事件、交班后延时、死亡不计分、保存重载；各种旧即时 care 断言改为真实等待。前端队列可见、交互无重复、选择关闭、通知、教程等；Chrome 至少四视口。作为隔离提交，不提交生成 engine.js。
- [ ] B: 去普通用药查体前置。engine/src/clinical.rs:medication_missing; 真实无查体正诊断+访谈后开方全 502 病例，现有无路线 579、留观 1 不变；保留剩余前置，更新和新增针对性 Rust/WASM/真实 UI 测试；无需修改 A 的异步测试逻辑，不提交生成 engine.js。
- [ ] C: bridge.js:patientView 当前阶段标签；覆盖原病例、未确诊、已确诊未处置、完成、待复评、已完成复评、死亡/离院、正在检查/术中等；避免答案泄漏；对真实前端入口做 RED/GREEN 测试；不碰 A 的 screens/dialogs 和 engine.js。对转介状态预留显式分支（与 A 统一字段后验收）。
- [ ] D: 每项独立复审；集成三提交、重建引擎，所有 Rust 和既有 WASM、1082×4 难度、16945 反馈场景、2164 提示回归及本机 Chrome 四尺寸测试。审查未改动数据库、分数和无关文件，更新计划并提交。
## Review Focus
- 多事件跨时刻、危重死亡和移出床位不会提前结算或让计时停止。
- 回到满床、病房/门诊原类型及班次边界不会丢患者或重复计分。
- 已开转介不能操作其他医嘱/出院、当前存档重载后依然同一时间结算。
- 普通用药的查体移除不改变无路线/留观主路径，也不改变访谈诊断限制。
- 标签根据患者实际状态，关闭提示不显示正确诊断或计划答案。
