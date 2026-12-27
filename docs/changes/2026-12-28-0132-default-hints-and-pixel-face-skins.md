# 默认开启临床提示并新增患者表情皮肤（像素重绘版扎啤医院）（2026-12-28 01:32）

## 1. 修改目标
- 将新游戏及重置存档的临床提示设置（`hintsEnabled`）默认改为开启（`true`），保留原有本班总分 `×0.80` 折扣规则且不覆盖旧存档中的用户设置。
- 在设置弹窗中新增独立「皮肤」标签页，支持在「扎啤医院」（默认）与「经典像素人物」（原头像）之间切换患者表情；严禁改动引擎或数据库中的 `p.face`（`F0`~`F9`）表情流转逻辑。
- BGM 完全沿用原版，不新增 BGM 皮肤设置项或预留修改位。
- 按当前游戏统一像素画风格全新原创重绘 `F0`~`F9` 共 10 张扎啤医院对应表情 PNG，确保第一眼即可辨认对应原素材，且视觉风格与现有像素精灵高度统一、文件哈希与原素材完全不同。

## 2. 修改原因
- 业务需求：新玩家默认获得临床提示引导，并默认体验重新绘制、画风统一的患者表情，同时保留切回原有像素人物头像的能力。
- 方案选择：
  - 表情映射严格保持 `F0`~`F9` 原状态码不变，仅在前端渲染层 `portrait(p)` 根据 `gameState.settings.patientFaceSkin` 选择渲染重绘 PNG 或原 SVG。
  - 在 `48×48` 逻辑像素网格上使用深靛蓝 `#151b32` 描边、赛璐璐色块分层、轻微棋盘格网点与像素眼神光从零绘制，再以 `5×` 最近邻整数放大导出为 `240×240` RGBA PNG（单张约 1.3 KB），并在 CSS 中开启 `image-rendering: pixelated;` 与静态 `url(...)` 引用，确保无需根目录新增 `runtime-assets.json` 即可纳入 `tools/published_assets.py` 的 49 个发布资源闭包。
  - 按用户最新指令彻底移除中途拟定的 `bgmSkin` 与表达式联动 BGM 底座，将 `web/features/audio.js`、`web/ui/hud.js`、`web/ui/hud-layout.js` 保持原版未改动。

## 3. 修改内容
- **新增静态表情资源（`web/assets/images/faces/`，均为 `240×240` 原创像素重绘 RGBA PNG，SHA-256 与原素材完全不同）**：
  - `zhapi-f0.png`（对应 `06.png`）、`zhapi-f1.png`（对应 `08.png`）、`zhapi-f2.png`（对应 `09.png`）、`zhapi-f3.png`（对应 `10.png`）、`zhapi-f4.png`（对应 `11.png`）、`zhapi-f5.png`（对应 `17.png`）、`zhapi-f6.png`（对应 `18.png`）、`zhapi-f7.png`（对应 `26.png`）、`zhapi-f8.png`（对应 `30.png`）、`zhapi-f9.png`（对应 `29.png`）。
- **忽略规则**：
  - `.assetsignore`：排除本地未跟踪目录/文件（`video_production/`、`扎啤医院表情/`、`发布包/`、`.DS_Store`、`值班医生模拟器-BilibiliToy*`）。
  - `.gitignore`：新增根目录锚定忽略项 `/扎啤医院表情/`、`/发布包/`、`/video_production/`、`/值班医生模拟器-*`、`/engine/__pycache__/`（保留受跟踪的 `tests/legacy/值班医生模拟器.zip`）。
- **Rust 引擎与生成包（`engine/`、`web/generated/engine.js`）**：
  - `engine/src/lib.rs`：`Game::default().settings` 中 `hintsEnabled` 由 `false` 改为 `true`，新增 `"patientFaceSkin":"zhapi"`。`validate_save` 原有 `or_insert_with` 回填逻辑不变，旧存档保留自身 `hintsEnabled` 并自动补齐 `patientFaceSkin`。
  - `engine/src/action.rs`：`Game::apply_settings_action` 的 `allowed_string` 白名单新增 `("patientFaceSkin", Some("zhapi" | "pixel"))`。
  - `engine/src/tests.rs` 与 `engine/src/clinical/feedback_state_tests.rs`：为 4 处原隐式依赖默认 `hintsEnabled == false` 的测试显式指定 `false`（`persisted_feedback_replaced_by_pending_and_successful_orders_and_safe_when_hints_off`、`every_imported_case_has_playable_orders_and_surgery_choices`、`hard_and_hell_support_new_shifts_timing_and_save_reload`、`intuition_narrows_without_revealing_a_combination`），并在 `tutorial_hints_fund_a_skill_before_discharge_in_every_case` 中同样显式声明；新增单元测试 `default_settings_enable_hints_and_skin_fields_with_legacy_save_compat`。
  - `web/generated/engine.js`：通过 Python 3.12 运行官方 `engine/build.py` 重建（源码 SHA-256 `8b9053ac0b7e9d9cb6f2ed6988b3e58e00111e4831c550f4d48cb3076a5c1da2`，Rust `1.100.1`）。
- **Web 前端（`web/ui/`、`web/state/`、`web/styles/`）**：
  - `web/ui/game-ui.js`：新增 `ZHAPI_FACE_IMAGES`（`F0`~`F9` 路径映射），将原 SVG 头像提取为 `renderPixelPortrait(p)`；保持全局 `portrait(p)` 接口不变，按 `patientFaceSkin` 切换渲染 `<img class="portrait portrait--zhapi" ...>` 或像素人物 SVG。
  - `web/ui/settings-panel.js`：新增第 4 个标签页 `skin`（「皮肤」），内含 `patientFaceSkin` 分段选项（扎啤医院 / 经典像素人物）；`openSettingsModal` 允许 `['audio', 'display', 'skin', 'general']`。
  - `web/state/preferences.js`：`loadPreferences` 默认合并 `patientFaceSkin: 'zhapi'`；`applyConfirmedSettings` 在 `patientFaceSkin` 变更时刷新局内 HUD 或班次复盘页。
  - `web/ui/i18n.js`：补充 `settings.tab.skin`、`settings.patientFaceSkin`、`settings.patientFaceSkinNote`、`settings.faceSkin.zhapi`、`settings.faceSkin.pixel` 中英文文案。
  - `web/styles/game-ui.css`：统一 `.patient-name .portrait, .review-detail-head .portrait` 尺寸为 `50px × 50px`；新增 `.portrait--zhapi`（含 `image-rendering: pixelated;` 与留白）及 `F0`~`F9` 的 `--zhapi-face-asset: url(...)` 静态闭包声明；优化 `.settings-tabs` 窄屏横向滚动与内边距。
  - `web/features/audio.js`、`web/ui/hud.js`、`web/ui/hud-layout.js`：已确认完全恢复至修改前原版状态，零 BGM 改动。
- **测试脚本**：
  - `tests/wasm/harness-isolation.cjs`：适配默认 `hintsEnabled: true`，验证隔离与写入失败回滚。
  - `tests/browser/tutorial.cjs`：第 215 行更新为断言 `snapshot.used_hints === true` 且 `#btnTutorialHintsToggle.on` 存在。
  - `tests/browser/web-preference-contracts.cjs`：适配默认 `hintsEnabled: true` 的 `preferenceTest`/`queuedTest`/`staleTest`，新增 `skinTest` 验证默认重绘 PNG 加载与像素人物切换持久化，并支持通过 `process.env.CHROMIUM` 启动本机 Chrome。
  - `tests/browser/engine-contracts-browser.cjs`：适配默认开启提示的 `×0.80` 回执分数断言（`950, 48, 625` 与 `677 → 625（-52）`）。
  - `tests/browser/runtime-state-trace.cjs`：适配默认 `hintsEnabled: true` / `used_hints: true` 起始状态及后续切换/写入失败回滚断言。

## 4. 影响范围
- 影响新存档/重置存档的默认提示开关（默认 `true`，计分倍率按既有 `×0.80` 逻辑生效）与默认患者表情外观（`zhapi` 像素重绘版）。
- 存档向后兼容：旧存档读取时保留其原有 `hintsEnabled`，并自动补齐 `patientFaceSkin: "zhapi"`。
- `p.face` 表情状态机、临床规则、WASM ABI、BGM 合成器及 `portrait(p)` 调用契约均保持不变。
- 已重建 `web/generated/engine.js` 并同步更新 `docs/AGENT_CODE_MAP.md` 增量条目。

## 5. 验证结果
- **Rust 原生测试**：`cargo test --manifest-path engine/Cargo.toml` — **305 passed, 0 failed**（含新增 `default_settings_enable_hints_and_skin_fields_with_legacy_save_compat`）。
- **WASM 构建与核验**：`python3.12 engine/build.py` 与 `python3.12 tools/verify-engine-bundle.py` — **通过**（源码指纹 `8b9053ac0b7e9d9cb6f2ed6988b3e58e00111e4831c550f4d48cb3076a5c1da2`，ABI 3 imports / 5 exports）。
- **静态资源与数据测试**：
  - `tools/published_assets.py` — **OK: 49 local published assets; 49 index/CSS runtime dependencies**。
  - `tests/data/specialties-manifest.py` — **24 passed (1 skipped)**；`tests/data/published-assets.py` — **8 passed**；`tests/data/referral-distractors.py` — **PASS**。
  - 未单独通过的既有环境/跟踪前提项：`tests/data/project-layout.py` 中的 `test_untracked_residue_from_retired_root_paths_is_not_staged_or_published` 因新增的 10 张 PNG 尚未 `git add` 进索引而报临时复制目录缺少 `zhapi-f9.png`（待提交/跟踪后即可通过）。
- **Auxiliary 套件**：`validate-local.py auxiliary --keep-going` — **11 passed, 0 failed**。
- **WASM 套件**：`validate-local.py wasm --keep-going` — **20 passed, 2 failed**：
  - `wasm-compat.py` 因本机未安装 `wasm-validate` 命令失败（环境缺失）；
  - `tests/wasm/engine-contracts-wasm.cjs` 因默认 `hintsEnabled: true` 导致开班即打 `×0.80` 折（实际 `[950, 59, 677, 0, 1]`，旧断言期望 `847`），本次按计划未改动该未点名脚本。
- **浏览器回归（本机 Chrome）**：
  - `engine-contracts-browser.cjs` — **PASS**（`59→48, 677→625`）。
  - `runtime-state-trace.cjs` — **PASS**。
  - `web-preference-contracts.cjs` — **settings / queued / stale / audio / zoom / skin / notice 全部 PASS**。
  - `root-layout-browser.cjs` — **PASS**（`file://` 与 loopback HTTP 均解码正常）。
  - `ui-screen-characterization.cjs` — **PASS**（4 个视口各 20 个标准画面）。
  - 在前一轮完整 `validate-local.py browser`（BGM 已还原、`web/generated/engine.js` 为同一指纹 `8b9053ac…`）中，`web.cjs`、`repair-browser.cjs`、`medication.cjs`、`clinical-feedback.cjs`、`rescue-extension-browser.cjs`、`patient-status-browser.cjs`、`shift-review-return-browser.cjs`、`tutorial.cjs`、`overtime-standby-browser.cjs`、`encyclopedia-index.cjs`、`local-medication-names-browser.cjs`、`playtest-ui-contracts.cjs`、`history-notification-browser.cjs`、`browser-harness-isolation.cjs` 亦全部通过；仅 `browser-notification-selectability.cjs` 因未读取 `process.env.CHROMIUM` 而未找到 Playwright 自带 Chromium 可执行文件。
- **视觉检查**：已通过 `read_file` 审阅 10 张 `240×240` 与 `48×48` 像素重绘表情总览图（`preview_redrawn_faces.png`），确认 10 张均可第一眼识别对应原素材，无杂边断裂，像素风格统一。

## 6. 当前状态
- 功能开发、像素表情重绘、BGM 还原及指定浏览器/WASM/Rust/辅助测试验证均已完成。
- 后续待办/说明：
  - 将新增 `web/assets/images/faces/zhapi-f*.png` 提交进 Git 后，`tests/data/project-layout.py` 的全量用例将通过。
  - `tests/wasm/engine-contracts-wasm.cjs` 仍保留旧无提示期望分数 `847`（实际 `677`），若要让全量 `wasm` 套件全绿，需同步更新该脚本断言或显式指定 `hintsEnabled: false`。
  - 本机缺少 `wasm-validate` 与 Playwright 自带 Chromium，不影响实际游戏运行与本机 Chrome 验证。

## 7. PR 合并前验收（2026-12-28）

已处理上文开发阶段遗留问题：
- 更新真实 WASM 计分回归，明确默认提示开启时使用既有 0.80 倍数，分数 677→625，收据、通知、存档一致。
- 将通知测试改为与其他浏览器测试一样支持可选 CHROMIUM 环境变量；无变量时仍走 Playwright 默认 Chromium。
- 新增全部 F0–F9 图片路径及 240×240 实际解码验证；两套皮肤切换、经典皮肤刷新持久化、320/390px 触摸视口皮肤与通用设置标签可访问均通过。
- 新增 PNG 已纳入 Git 索引，发布资源闭包与退役路径隔离测试通过；未将本地原始素材、发布包或视频加入索引。
- 使用锁定版本 WABT 1.0.39，实际完成 WASM 兼容性测试，不再缺少 wasm-validate。

本地完整回归共 156 个测试命令全部通过，0 失败、0 未执行：语法 89、数据 7、Rust 1（305 个测试）、构建 1（已提交及两个独立重建包字节一致）、WASM 22、辅助 11、浏览器 20、观察 2、独立旧版 3（51 个单元测试及 12 个 E2E）。真实引擎覆盖 1832 病例、四难度普通治疗矩阵，未发现意外路线故障。测试使用本机 Chromium 与隔离测试存档，未使用玩家实际存档或发布素材。
