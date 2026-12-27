# 修复扩库后 CI 失败的计数与引擎包（2026-12-28 00:10）

## 1. 修改目标
- 让 `main` 上扩库提交 `709ba5e` 失败的 GitHub Actions CI 重新通过。

## 2. 修改原因
- 根因分析：15 个专科各新增 50 例后，总病例数已改到 1,832，但仍有三处检查停留在旧规模或旧构建指纹。`specialties_cover_entire_exam_catalog` 仍断言每科 `original + 50`；`tests/browser/web.cjs` 仍断言心内科 58 例；`referrals_and_devices_do_not_reveal_the_answer_by_position` 的首位正确转介上限仍是 350，扩库后实测为 382。提交的 `web/generated/engine.js` 也落后于当前构建输入。
- 方案选择：只更新漏改的测试 oracle，并按最终源码重建引擎包。转介打乱本身仍接近三选一的均匀分布（1,204 个多选项转介中首位正确 382 次），因此把上限从 350 调到 500，继续拦截“正确答案总排第一”，同时给扩库后的计数留出余量。

## 3. 修改内容
- `engine/src/tests.rs`：`specialties_cover_entire_exam_catalog` 的科室病例数由 `original + 50` 改为 `original + 100`；`referrals_and_devices_do_not_reveal_the_answer_by_position` 的首位正确转介上限由 350 改为 500。
- `tests/browser/web.cjs`：心内科病例数断言由 58 改为 108。
- `web/generated/engine.js`：在上述 `tests.rs` 变更之后重新执行 `python3 engine/build.py`，源码指纹更新为 `b308f41280eba69660d4aacb26df7496a67901d63df307b857e139d97abc08c9`。

## 4. 影响范围
- 仅测试 oracle 与已发布引擎包指纹；不改病例数据、临床规则、存档格式或前端交互。
- 已重建 `web/generated/engine.js`。知识地图中的病例规模此前已是 1,832，本次无需再改。

## 5. 验证结果
- `python3 tools/validate-local.py rust`：304 通过，0 失败。原先失败的 `specialties_cover_entire_exam_catalog` 与 `referrals_and_devices_do_not_reveal_the_answer_by_position` 均已通过。
- 干净工作树中的 `python3 tools/validate-local.py data`：7 通过，0 失败。当前主工作区仍有未跟踪宣传稿和 `发布包/`，本地直接跑 data 组会被发布闭包拦住，与本次修复无关。
- `python3 engine/build.py` 与 `python3 tools/verify-engine-bundle.py --bundle web/generated/engine.js`：通过，源码指纹 `b308f412…`。
- `tests/wasm/wasm-compat.py --bundle web/generated/engine.js`：通过。
- `cargo build --offline --lib --locked --target wasm32-unknown-unknown --manifest-path engine/Cargo.toml`：通过。
- `CHROMIUM="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" node tests/browser/web.cjs`：通过，含心内科 108 例断言。
- 未在本地重跑完整 `validate-local.py package` 浏览器矩阵；上次 CI 该组仅 `web.cjs` 失败。远端 CI 需推送后才能确认整条流水线变绿。

## 6. 当前状态
- 本地已修复 CI 指出的三处失败，并重建引擎包。
- 工作区里原有的 `.assetsignore`、宣传材料和 `发布包/` 未纳入本次修改。
