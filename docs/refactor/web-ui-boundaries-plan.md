# U1/U2 Web view-boundary plan

> Superpowers execution: isolated worktree, test-driven queue projection and actual before/after UI characterization; preserve all existing gameplay semantics and DOM contracts.

**Goal:** Replace the giant mixed-responsibility screens.js with clear functional rendering, workflow projection and lifecycle modules, while retaining the classic file:// entry and all existing actions.

**Spec:** Original Codex评估 §4.2/4.5 + `docs/refactor/web-review-plan.md` + local implementation plan U1/U2. This phase does not introduce new Rust reason codes or reinterpret clinical gating; that waits for C1 cross-layer contract. Settings failure and notification corrections already implemented, preserved.

- [x] Capture canonical DOM, focus, selected patient, save bytes and queue/slot identities from real 20 screen states at 4 sizes before/after.
- [x] Extract pure queue/bed projection (ordered display independent of Rust patient index), explicit rendering and tests on night/day and occupied/waiting/off-bed states.
- [x] Extract HUD clinical details template, shell markup, and bound event lifecycle; orchestrating capture/render/restore/bind finalizes at one point. Preserve action-only dispatch and no duplicate listener on replaced nodes.
- [x] Factor wizard navigation by screen and preserve selection/focus/advance/return; separate shift-review, mobile drawer and settings/tutorial feature lifecycles, and stable workflow guidance interface.
- [x] Register classic relative script dependencies once through index (no import/fetch/bundler), include new UI module paths in targeted existing VM tests and local test groups; strict runtime publication closure.
- [ ] Run all relevant actual browser tests / four-size UI capture / all existing local scripts; independent no rule edits, no promotion, record diff and exact behavior outcomes. Legacy untouched.

- [x] Final independent real browser comparison: 80/80 exact states across four viewports, startup/page/console errors zero; final complete combined regression remains the integration owner’s separate gate.
