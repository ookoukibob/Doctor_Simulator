# 移除诊疗流程条的可见标题（2026-12-30 00:34）

## 1. 修改目标
不显示流程条左侧的“流程”字样，让诊疗步骤直接使用整行空间。

## 2. 修改原因
固定标签占去有限的横向空间；其含义已由四个步骤表达，移除重复文字可改善宽窄屏布局。

## 3. 修改内容
- `web/ui/workflow.js` 的 `buildWorkflowProgressHtml`：普通流程分支去掉可见标题，保留 `aria-label="诊疗待完成进度"` 并声明 `role="group"`，现有状态图标、步骤显示、按钮定位及临床资格均不变；手术分支保持原样。
- `index.html`：同步更新 `workflow.js?v=269a79546250` 内容版本，避免预览继续载入旧脚本。
- `tests/browser/hint-visuals.cjs`：在 390、1833 px 视口增加实际病例流程条回归；沿用已注册测试入口。

## 4. 影响范围
仅普通诊疗流程的可见标签及界面可用宽度；未修改状态判定、评分、游戏规则、病例、存档或引擎，不需要重建 WASM。

## 5. 验证结果
- 新增两项 Chromium 断言 RED 0/2（实际显示“流程”），修改后 GREEN 2/2；确认各步骤及符号保留、步骤容器占满流程条可用宽度、快捷入口只定位对应按钮且不修改存档。
- `node tests/browser/hint-visuals.cjs` 全部 5/5。 `python3 tests/data/project-layout.py` 5/5（含内容版本契约与发布闭包）。`node tests/browser/root-layout-browser.cjs` 中 file:// 和 loopback HTTP 实际开班流程通过；脚本语法与 diff 检查通过。
- 本机 8000 HTTP 返回的 index.html 已引用正确的新版本 URL。没有重新加载用户正在玩的真实标签页；用户需刷新页面获取新版本。

## 6. 当前状态
本机代码和回归测试均已完成，未提交、推送或发布。
