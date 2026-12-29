# 隐去推荐检查数量，缩写虚线贴齐文字（2026-12-30 00:07）

## 1. 修改目标
开启临床提示时，只展示检查状态，不公布推荐检查数；病历缩写下划线固定偏移 2 CSS px，不将相邻文字或下一行挤开。

## 2. 修改原因
流程标签与提示摘要各自拼入“已做/总数”，弹窗又显示剩余数量。缩写是原生按钮，继承普通按钮 44 px 最小高度；虚线原本是按钮框底边，而非文字装饰。

## 3. 修改内容
- `web/ui/workflow.js`：`getPatientWorkflowGuidance` 只输出“检查”标签；保留原有完成判定、勾选与按钮定位。`buildPatientClinicalHintBanner` 显示待完成、已齐或不可新增等状态。
- `web/ui/dialogs.js`：`openExamModal` 的临床提示保留推荐高亮，不再公布剩余数。关闭临床提示时的专用教学文案、玩家已选项目数和实际耗时未改动。
- `web/styles/styles.css`：`.abbrev-tip` 改为 1 px 点状文字下划线、偏移 2 px；按钮取消通用最小高度。仍是可聚焦、可激活的按钮。
- `tests/browser/hint-visuals.cjs`、`tests/local-suites.json`：增加、登记三个 Chromium 回归用例，使用真实 Web 资源和私有浏览器上下文。

## 4. 影响范围
仅 Web 提示文案和缩写标注。未改病例、推荐项、评分、资格、存档、数据接口或 WASM；不需要重建引擎。原有生产模块职责、入口和符号未变。

## 5. 验证结果
- `node tests/browser/hint-visuals.cjs` 修改生产代码前 0/3（可见“检查 0/4”、浏览器读到按钮下边框而不是文字下划线），修改后 3/3。覆盖未开始、部分完成、全部完成状态，以及临床弹窗、缩写键盘激活和布局。
- 390 和 1280 px 视口，100% 缩放和 DPR=1，项目字体下的 PANSS 对照截图：修前字形末行 y=34、虚线 y=52；修后 y=23、y=26，相隔两行空白像素。含 PANSS 的两行示例文字总高由 64.14 px 回到与不加标注相同的 40.28 px。其他字体/缩放对应相同 CSS 偏移，不等同于固定物理像素数。
- `node tests/auxiliary/clinical-workflow-ui.cjs` 6/6；`node tests/browser/web-preference-contracts.cjs` 退出 0（含提示开关、存档、成绩、缩放、窄屏设置）。`python3 tools/validate-local.py browser --dry-run --json` 已识别新增用例。上述新/改脚本通过语法检查。
- 未执行全量测试、真实手机或其他浏览器测试；未变更引擎及部署。

## 6. 当前状态
本机 Web 源码已修复并针对性验证，未提交、推送或发布。
