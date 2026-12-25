# 三项实玩问题实施计划

设计：docs/superpowers/specs/2026-12-26-playtest-three-issues-design.md

- [ ] Task 1：在 tests/medication.cjs 增加实浏览器负例与正例（未配置留观病例、配置复评/留观处置、已完成状态），先红再修改 screens.js；保留转介及按钮绑定，运行真实浏览器回归。
- [ ] Task 2：在 Rust 临床测试增加双缺项、仅缺药、仅缺设备、完整组合、提示开关及危险项优先测试，先红再改 engine/src/clinical.rs；不得改变组合判分及清空医嘱语义；如有必要用于结果显示的桥接最小变更。运行 Rust。
- [ ] Task 3：增加静态数据/真实引擎测试，验证 gs_appendicitis_01 推荐两项、HCG 仍能回报不适用、无推荐奖励、两项计20/20；先红再移数据到 general_surgery/exams.json，校验全库目录。运行 Rust。
- [ ] 收集各工作树提交，独立代码复审；合并到主线后重建 engine.js，验证 Rust、全库4难度/计时、WASM、数据验证、旧档和4种视口 Web E2E，必要时修复发现的回归。显式提交受控文件，记录结果，不推送。
