# Playtest Surgery Plans Implementation Plan

> **For agentic workers:** Use Superpowers executing-plans in assigned local worktree; independent final review by integration owner. Steps use checkbox syntax.

**Goal:** Give the 20 approved existing game cases executable explicit optional surgery plans while preserving prior treatment paths and rescue timing.

**Architecture:** Existing `surgeryPlan` IDs/decoys, `supplemental:true` distinguishes additional procedure from replacement treatment. Existing timeline and surgery settlement control time and one-time score; original medication/care route remains identical, forced dual emergency extension includes supplemental plans. New game labels only when no existing suitable choice.

**Tech Stack:** current data JSON, Rust/WASM, Node genuine embedded WASM harness.

**Spec:** `docs/superpowers/specs/2026-12-27-playtest-surgery-plans-design.md`

## Constraints / review focus
- Only approved 20 case IDs, no reorder and unchanged case indices/routes/prior medical metadata; only localized plans/shared surgeries, no care choice edits. No real procedure details.
- Surgical options are correct plus two real distinct wrong choices, do not force first position; no old-route score/award regression.
- Critical prep consumes original time, duration does not consume critical time while operative; wrong/duplicate behavior and cross-shift retain original rules.
- No added restriction on original joint path due supplemental marker; retain overlapping bonus once, even Hell.
- No main, push, remote CI; source and independent generated package commits separated; final integration owns unified release-baseline.

### Task 1: red baseline and catalog changes
- [x] Add `tests/wasm/playtest-surgery-plans.cjs` with explicit approved mapping; assert 20 actual case plan, supplement flag, count/order/decoys and no plan for confirmed exclusions. Run against original artifact expecting missing `surgeryPlan` (target first) then record independently old routes and rescue timings.
- [x] Append only `surgeryPlan` to each case and missing game-only `surgeries` rows; preserve other fields; validate referenced IDs/two unique decoys. Add strict boolean supplemental schema validation, tests for malformed supplemental values.
- [x] Rebuild actual embedded WASM; verify all case metadata and planned route actual options. Test each original treatment path with no surgery against captured older same-native fixture save/time/score. Document expected amended option/surgery metadata.

### Task 2: supplemental compatibility and clinical behavior
- [x] Before adjusting rescue code, test positive original dual-Hell joint overlap at least one supplemental case vs retained ordinary pair, compare original and current +10/+20 (and existing Hard/Hell reviewed +25). Expect data-only change to lose enhancement, not a harness failure.
- [x] Change only `forced_joint_route` alternative surgery exclusion to include explicit supplemental. Original 48 plan semantics and care route exclusions stay. Verify old-route and overlap fixtures; execute surgery first and/or before discharge in four difficulties every mapped case. Assert actual prep/due/stabilize/pause, one successful+50, no additional duplicate treatment credit; wrong choice existing penalty; repeat no success increase. Native cross-shift controls and actual WASM.
- [x] Update fixed alternate-type oracle to explicit old→approved new exact counts (no relaxed coverage). Run current Rust, schema, actual WASM route+timing/feedback suites and compat gate; source/test/continuous audit commit; generation separate. Report exact evidence/limitations, communicate source map and allowed manifest hash updates.

独立真实UI正例/负例由UI整合代理在正式组合包后执行；源数据冻结发布hash由整合者统一刷新，不属于本独立branch提交。
