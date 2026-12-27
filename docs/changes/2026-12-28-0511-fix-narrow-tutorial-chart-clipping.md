# 修复窄屏教程访谈按钮遮挡（2026-12-28 05:11）

## 1. 修改目标
修复 PR #34 验收时 320×568 手机视口新手教程第 8 步的既有遮挡问题，保留全部药物、病例与评分规则。

## 2. 修改原因
PR 重跑日志明确显示房颤病例的知情人访谈按钮被教程气泡与工作台区域遮挡。两个固定病例（card_afib_01、card_native_valve_endocarditis_01）在未修复的 PR 源码中均稳定复现。原定位逻辑仅检查视口与患者抽屉底边，未考虑病历独立滚动容器实际可见范围；按钮即使在视口内，也可能被下方工作台裁切。

## 3. 修改内容
- `web/ui/tutorial-position.js`，`positionTutorialElements`：移动窄屏交互目标出现裁切时，依据病历/床位列表滚动容器的可见边界，将目标滚入可见区域；无专用容器时保持原滚动逻辑。
- `tests/browser/tutorial.cjs`：保留现有随机及固定病例测试，增加上述两个 320×568 固定病例实操回归，不绕过点击或遮挡检测。

## 4. 影响范围
仅教程 UI 定位及回归用例；无病例数据、Rust/WASM、评分、存档结构或 API 修改，不需要重建已生成引擎；现有代码地图与测试入口仍适用。

## 5. 验证结果
- 修复前：两个固定病例均复现 `core_treatment` 访谈按钮中心不可点击，测试超时。
- 修复后：`node --check web/ui/tutorial-position.js` 与 `node --check tests/browser/tutorial.cjs` 成功，`git diff --check` 成功。
- 使用真实 Chrome Headless Shell 执行 `node tests/browser/tutorial.cjs`：8 条完整教程（含两个固定窄屏病例）通过；真实点击、金币与存档行为保留。
- `node tests/browser/huang-observation-browser.cjs`：四难度均 100/100；错误组合纠正后 94/100，扣分仍保留。
- 未重复本地全量 Rust/WASM 构建：本变更无引擎/数据修改。新提交的 GitHub CI 将独立重新验收。

## 6. 当前状态
已实现并通过本地专项测试，等待 PR #34 新 head 完整 CI 与部署检查。
