# U1/U2：Web UI 渲染与交互边界

基线 `d12753022364865ae5f170493dbb1f0a20a3172f`，承接 B1–B4 已修复的行为合同。这里只做 UI 拆分及运行时测试适配；不重写 Rust 规则、诊疗判断、计分、药品信息、保存协议或文字。C1 的结构化阻断原因码由引擎接口阶段负责，保持当前 `medicationNavigation` 的既有输入输出，待其稳定再替换中文 fallback；不谎称已经消除这一跨层问题。

## 结构

```
index.html          经典相对脚本列表，唯一顺序入口，双击 file:// 可运行
screens.js          兼容入口：安装一次断点 listener + renderHUD 薄分发
web/ui/
  workflow.js         患者工作流、已确认提示、临床纠错与评分文本的只读投影
  mobile-ui.js        断点、抽屉/更多菜单局部状态，拖动与关闭生命周期
  tutorial-content.js 既有12步内容、评分与技能显示
  tutorial-position.js spotlight目标、视口与几何定位
  tutorial.js         教程状态、步骤完成和订阅/显式操作
  hud-queue.js        按稳定slot构建床位和候诊/检查/转介单遍模型，模板
  patient-details.js  病历/操作台HTML、查体访谈按钮、缩写与复评展示
  hud-layout.js       HUD壳模板，组合床位队列与病历区域
  hud-events.js       当前root的床位、抽屉、临床按钮与班次/设置事件绑定
  hud.js              capture→projection→markup→restore→bind→feedback的编排
  settings-panel.js   表单结构、控件模板/事件、确认值及pending显示，不直接写存档
  shift-review.js     当前患者复盘/历史收据区分与只读显示
  screen-navigation.js 菜单、难度、科室、班次确认、交班、失败各自renderer和共享过渡
```

旧 `screens.js` 2,658 行，现兼容入口仅 7 行；新模块共13个，最大不足450行。这里不以减少总行数为目标，而以一处状态责任和可单测输入输出为准。其他原脚本 i18n、presentation、dialogs、notifications、audio、skills、game-ui 等仍以现有经典 script 加载，不引入模块 CORS、构建器或任何网络依赖。

### 可调用接口及依赖方向

- `buildHudQueueModel(view,patients)`：纯显示投影；Map 根据首次 active slot 保存原患者对象，保持 Rust 原数组索引及顺序，不重新编号。返回 outpatients/wards、occupiedOutpatients/occupiedWards、waiting/examining/referring；门诊容量来自 snapshot、病房位仍是现有6位。此函数不置床、不推进病情，不把前端缓存反写引擎。
- `getPatientWorkflowGuidance(patient,navigation)` 和 `buildPatientClinicalHintBanner`：当前只读 eligibility 与已确认 settings；C1 原因码契约变更后才统一导航字段，不在纯搬移阶段添加/删除可治疗分支。
- `renderPatientDetails(patient,context)` 只接收准备好的 medication/workflow/局部动画/时间；`renderHudBeds` 与 `renderHudQueue` 分别读投影，`renderHudShell(model)` 将它们组合，不绑定事件或行动。
- `captureHudUiState`、`restoreHudQueueState`、`restoreHudPatientState` 仅维护 DOM 滚动、原病历标签、患者身份匹配。同一患者恢复原scroll/tab；切换患者不携带上次病历类型。移动drawer状态由 `mobile-ui` 独占。
- `bindHudBedActions(root)`、`bindHudDrawerEvents`、`bindHudPatientActions`、`bindHudSessionActions` 只在本次新 HUD root 节点绑定。调用原 `clinical()/dispatch()` 和各 modal API，不重复挂全局listener，不直接写病情或存储。渲染时用一处顺序保持队列放置、病历恢复、动画、通知和实际操作一致。
- `screenRenderers` 由各屏renderer消费已确认页面状态；`renderScreen()` 统一处理 body flag、页过渡、关闭教程、向导步序及音频。未改变 start、retry、next、resume 决策条件。Settings UI 分离 `buildSettingsItems`、`renderSettingsItem`、`renderSettingsPanelMarkup`、`bindSettingsPanel`，只从相同确认/表单状态读取并发字段patch；B1确认、pending和回退仍由 controller/bridge负责。
- 教程内容、几何和生命周期分别读状态；原 `tutorialState` 一个实例，保留真实操作完成才进入下一步、临时提示例外、resize/keyboard listener清理及已保存教程只读进入规则。
- 初次 document 初始化仍仅由现有 index → screens兼容入口 → browser/bridge boot 完成，不在 UI 模块新设独立 start 或二次读写存档。

### 整合映射（需要保留并行成果）

1. W2 对 index.html 尾部 `engine.js` 后的 runtime/state/browser/bridge注册不与本阶段冲突；U只将 web/ui 模块放在原 screens.js之前，保持原周边脚本顺序。所有旧调用函数名保留。E1 的局部 VM 测试加载真实 `presentation.js`、`web/ui/patient-details.js`、`web/ui/shift-review.js`，不再为了单个复盘函数执行整个 UI。
2. 实际隔离HTTPS测试 `tests/browser/repair-browser.cjs` 的允许相对脚本路径必须是 `web/(runtime|state|ui)/<filename>.js`；继续拒绝其他路径。E1 browser helper不替换。U新独立测试 `hud-queue-model.cjs`、`ui-screen-characterization.cjs` 分别加入 auxiliary/browser 注册（与并行分类改动按名称合集）。
3. P2局部药名不同分支已修复；本分支从旧基线做纯行为对比，整合时将新表达式 `displayDrugOrders(finalDrugs.filter(id=>id !== 'no_drug'), c)` 应用到新文件 `web/ui/shift-review.js` 的对应 drugsList 位置，保留已修复的 presentation helper 与测试。旧根 screens.js 已无这些具体逻辑。W2/P1的发行包由最终整合后统一验证，U本身不重建或修改引擎。
4. D2 严格资产闭包检查：临时合并已完成的D2 ignore规则与本阶段实际入口、运行时文件，31个required/published路径完全相等；所有新web/ui文件均有相对script注册。最终整合再次运行同工具，不部署。

## 当前独立验证记录

修改前使用真实 local Chromium 160.0.8195.19、4 viewport（1366×768、390×844、320×568、844×390），每尺寸20处状态，保存 canonical DOM（节点、属性、文本，不含通知wall-clock style）、控制可用性、焦点、选择患者、队列/床位、snapshot phase/now以及实际原存档的 SHA-256。流程涵盖主菜单、键盘科室选择、班次确认、病历、设置/教程、真实开检查、等待、消息盒和提前交班/复盘。全部80个基线状态捕获成功。

队列提取后新增纯模型2项（包含满床及普通/返床候诊、检查/转介、动态门诊容量），再加入注册顺序/唯一断点listener和设置结构的轻量测试，共3/3。复盘VM既有5/5。HUD分层后单1366×768实浏览器的20个状态逐项与基线完全一致。其余最终结构实浏览器及各专项待资源释放后重跑；此前本机并行高负载时发生物理tap超时，记录为未完成验证，不能当作通过或游戏缺陷。

### 最终独立浏览器验收（17:23:35–17:23:47 UTC+8）

资源串行窗口释放后，单 Chromium 逐一重跑四尺寸，每尺寸20处真实UI状态，共80/80 canonical DOM、控制项、焦点、患者选择、床位/队列、阶段/时间和实际存档全部一致。基线 d127530 与候选 d32d988 的两份完整对照 JSON **逐字节相同**，SHA-256 均为 `649e06ebe1890665c08113f7e7f1139875c5e7947e164b76eeb3db30db7459cc`；命令退出0、启动及页面/console错误为0、无重试，测试前后入口/WASM/全部UI模块哈希一致。此前高负载tap超时另计，不混为通过；这组只验证独立纯结构分支，组合后的其他已批准改动与完整现役套件仍由统一候选独立验收。
