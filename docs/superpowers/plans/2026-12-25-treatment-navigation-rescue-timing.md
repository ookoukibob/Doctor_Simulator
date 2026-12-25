# 处置入口和危重计时实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** 让玩家找到可行处置路线，并使真实模拟时限公平而不破坏诊疗评分。
**Architecture:** 仅 UI 消费现有 Rust treatment/ward 状态；事件结算与危重期预算为两个独立引擎变更。再生成 engine.js 并进行真实 WASM/浏览器验收。
**Tech Stack:** Rust、WASM、原生 JavaScript、Playwright、Node。
**Spec:** docs/superpowers/specs/2026-12-25-treatment-navigation-rescue-timing-design.md

## Global Constraints
- 原病例及索引、数据、药品候选、评分、独立桌面项目不变；不接触真实存档，不提交构建缓存或无关文件，不推送。
- 测试先失败后修复，保持操作入口 ID、UI 布局、存档迁移和无提示模式。
- 当前已有未跟踪 tests/overtime-wasm.cjs 和 engine/target/，未经明确指定不得删除或意外提交。

## Review Focus
- 预诊断、正确/错误诊断、未复核、药械待提交、处置结束、关闭提示、后备转介。
- 小屏横竖屏可点击与焦点，导航不自动提交、不消耗时间或积分。
- 检查报告 vs 死亡先后、同刻边界、转危时间分段、回床、加班及无新患者约束。
- 首次危重/返院/途中转危、错单/重复/读档不补时、多个并行患者及旧病例索引。
- 真实初始状态无升级的两个合法药械顺序均可完成；其余路线及计分不变。

### Task 1: 处置入口导航
**Files:** presentation.js, screens.js, dialogs.js 或相邻 UI 样式文件（最小必要）, tests/medication.cjs。
**Interfaces:** existing p.options.treatment, p.options.wardPlan and patientView; add a read-only navigation descriptor and render an actionable link/button within existing medication status region (suggested id `medicationNextAction`); don't replace actual prescription or answer options. Handle modal-open and focus-only destinations.
- [x] Add real browser red tests: no_route redirects to allowed care/device; after monitoring redirect to care; review links focus/scroll without action; ward opens existing modal; pending reverse order and terminal states; no hints spoiler; before/after time, score, coins/save unchanged on navigate/cancel; 4 viewports. Verify expected failure.
- [x] Implement descriptor, use same resolver in workflow guidance when appropriate, priority inactive/surgery/ward-in-progress/completed > next action. No careFallback recommendation; don't globally require correct diagnosis for ordinary prescribing. Preserve disabled actual Rx button and existing IDs.
- [x] Run node syntax check, medication.cjs and web.cjs/tutorial.cjs using local Chrome/Playwright; verify no layout regression. Commit explicitly changed files only.

### Task 2: 事件计时秩序
**Files:** engine/src/shift.rs, engine/src/clinical.rs, engine/src/lib.rs only as needed; engine/src/tests.rs or focused module tests; engine.js.
**Interfaces:** existing Game::advance_for, process_events, tick_patients and Patient::progress, no new persistent save data needed for event order. Define monotonic actual elapsed time, resolve expiry before later result; split time precisely where relevant, once-per-action side effects remain once.
- [x] Rust red tests for equal actual elapsed time using one 40-minute vs two 20-minute standby chunks; target crosses ordinary-to-critical at minute25 and needs 15 minutes countdown deduction, remaining25 with limit40, not0/20. Death deadline strictly before scheduled exam completion cannot produce late result or survive; also exact tie behavior, multiple concurrent reports, postoperative events, overtime, existing no new admissions. Ensure tests fail for original bug.
- [x] Implement segmented event timeline minimal, preserve doctor accounting, arrival schedules, random waits and shift deadlines. No difficulty retuning or clinical data changes in this task. Tests for event timing not merely elapsed clock.
- [x] Run all Rust tests and build engine.js; existing overtime-wasm.cjs, medication-wasm.cjs, cardiology-smoke.cjs, browser smoke suite. Commit only event fixes and related tests/bundle.

### Task 3: 危重窗口下限
**Files:** engine/src/shift.rs and lib.rs/clinical.rs where timer initialization is shared, tests, engine.js.
**Interfaces:** helper case/difficulty-aware critical initial window; include first spawn, new return and transitioning to critical, not when reloading, editing orders or reporting results. Floor for explicit required review + ordinary drug route + required devices + no independent ward plan: max(base limit, minutes(5)+minutes(10)+minutes(5)+max(minutes(5),minutes(10))+5). For hell current rounding yields 55; no other cases gain a blanket extension. Exact policy: use stored existing countdown on old saves; applies to future critical periods only.
- [x] Add red tests on authentic critical and transition for 17 review+device cases, both valid diagnosis-before-device order paths, zero upgrades and no pre-filled prerequisites. Verify old 40 window failures. Tests for unrelated cases, wrong/repeat orders not refreshing time, mid-period save/restore and deceased patient not resurrected.
- [x] Implement shared initialization, preserve scores and prerequisite checks; adapt to Task 2 exact transition event time. Audit all start points and ensure new period only, no revive via fallback.
- [x] Full Rust suite and rebuilt WASM. Re-run 17×2 routes in hell with authentic timing; full four difficulty audit and alternate route audit; mobile browser tests. Commit explicit files only, no push.


## 最终验收
- Rust：137/137；实际打包 WASM 事件边界 8/8。
- 全库 1,082 病例 × 4 难度：4,328/4,328；每难度 502 普通用药、580 其他处置路线，均可结算。
- 17 个需复核及药械病例 × 两种正确下单顺序 × 4 难度：136/136；Hell 34/34，死亡 0。
- Chrome 4 种视口工作台、Web、教程，以及旧档抢救加班对照回归均通过。
- 独立合并审查：批准；病例及数据库不变。只在本机提交，未推送。
