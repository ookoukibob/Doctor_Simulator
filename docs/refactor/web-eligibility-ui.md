# C1/U · Web 使用引擎的稳定临床资格码

## 目标、基线与选择

本阶段从完整 C1 源 `146b9eaa4846bbd8aca8953376a73a68db7ca7b0` 开独立本机工作树。原 U 拆分已保持80态一致；此处仅落实 C1 公共资格契约，解决导航依赖中文显示字符串和多处分散检查的问题，不重新设计游戏规则、病例、数值、答案提示或存档语义。没有修改 Rust、数据库或 npm/网络依赖。正式实包由 P2 同一精确源码独立本机按官方工具链重新生成：JS SHA256 `a561310d5bb4fdb3e21a5a162ec678c4332c03ce9e9a380566d75c31851ad8a9`，raw WASM SHA256 `6e36b56c8a6c0e7beac6cfd0838de50897c33a3084d865d964aefe57199169d5`。包与原 C1 单独生成一致；本分支只临时用于真实验证，最终源提交不包含生成包，由统一整合方正式生成。

选择纯 view projection，而非引擎门槛复制、引入新独立状态机或把各种显示文字当作资格判断。读 `options.treatment.drugBlockReason`、`{treatment,wardPlan,reassessment}.missingCodes` 与真实可选行；`missing` 只供显示（允许病例定制的检查文案），码未知/不存在时不猜测下一步。每次 HUD 渲染建立同一份投影分别传给流程、药物说明、按钮；不同弹窗打开时直接使用当前患者投影，避免保存重复状态。临床命令仍由 Rust 全权验证，不使用 UI 可见性代替命令资格校验。

## 代码职责与边界

| 文件（统一整合后路径） | 责任 |
|---|---|
| `web/ui/clinical-workflow.js` | 稳定码定义、要求投影、当前状态/选项资格；药物/器械、分阶段会诊、转介、留观/复评提交和可回看状态；普通会诊和未暴露新类型的手术门槛独立 |
| `web/ui/presentation.js` | 药物说明/下一步既有中文文案，使用码选择诊断、知情人访谈等快捷定位，不解析文案 |
| `web/ui/workflow.js` | 检查和治疗进度、初始监护步骤、手术入院引导、提示开关，治疗进度使用同一资格投影 |
| `web/ui/tutorial.js` | 教学自身的节奏和既有提示；入院、缺失报告等使用 stable code；不增临床强制条件 |
| `web/ui/hud.js`、`web/ui/patient-details.js` | 同一投影传入 HUD 导航、患者面板和用药、器械按钮，保持工作台结构、禁用与可访问行为 |
| `web/ui/dialogs.js` | 会诊按钮与弹窗共用普通/分阶段 gate；药物、仪器、转介、留观、复评和手术入口读取投影，原单选、多选、提示和提交原样 |

本独立分支尚有旧根 `presentation.js` 和 `dialogs.js` 路径；统一根目录迁移已在另一分支完成，整合必须把对应最小改动移至上述唯一路径，不恢复旧根副本。经典 script 顺序 helper 在 workflow 之前，维持 file:// 入口；辅助 VM 测试按照新路径和同一依赖顺序读取。

### 不可混淆的真实契约

- `diagnosis_required` / `correct_diagnosis_required`：允许处方前的诊断快捷入口，后一项仅取引擎已明确的复核门槛。不把正确诊断作为普通开药的新增限制。
- `informant_interview_required`：定位访谈而非直接提交，保留原真实患者可见按钮；不加查体。
- `initial_monitoring_required`：有器械候选时，留观流程治疗 pill 优先定位初始监护，仍保留用药说明通往留观处置。
- `admission_required`：教学的收治快捷定位；原先教学的先监护节奏不改。
- `initial_treatment_stability_required` / `reassessment_exam_required` / `ward_renal_report_required` / `ward_abg_report_required` / `ward_other_report_required`：要求标签保持原文和原顺序；不能因为有 missingCodes 就全部禁止提交，已有 offered choices 可用于纠正反馈，所需分数/时机由引擎裁决。
- `drugBlockReason` 八种值（inactive/surgery/ward_in_progress/ward_plan/completed/no_route/prerequisites/no_options）保持 C1 顺序与语义。真实药物/设备提交仍需当前可执行状态及真实选项。
- `canOrderConsult` 是分阶段留观会诊标志；普通跨科会诊依照玩家选择的诊断所属科室，不能拿此标志或隐藏正确答案误封普通会诊。
- 非接诊历史选项是记录用途，不允许由直接弹窗入口再次用药、设备或转介；已完成复评和留观处置仍可回看。
- C1 没有暴露新的手术资格码，继续保留现可见病床/危重条件及 Rust 审核，不发明挽救路径或新的限制。

## RED → GREEN 与真实本机证据

1. 新六条 VM 测试先用于原准确定义，5/6 按预期失败（修改显示文字的诊断/访谈、未知码误导航、监护和入院的翻译文本）。修复后 6/6 全绿；原普通会诊按钮/入口、八项显示/五项反馈/四项追加测试，以及 HUD 三项保持通过。测试入口新增 `clinical-workflow-ui.cjs` 至 auxiliary。
2. 使用精确 C1 实包、独立 context、本机单 Chromium，逐个视口真实离线页面运行：1366×768、390×844、320×568、844×390 的 `medication.cjs` 全绿。新断言读取实际引擎的有序码/标签，仅在浏览器的患者 projection 改显示 labels（不改 snapshot 或存档），实际点诊断/访谈、导航焦点及监护 pill，确认取消和标签修改都零临床操作、无时间/金币/分数/患者/原始存档改动。普通药允许无查体、普通错误诊断仍可用药、仅转介/留观不能直接开药、设备优先与患者10分钟异步转介回床、正确/未齐的复评、留观执行与已完成回看、手术期间禁用、无候选不显示误导快捷均过。
3. `clinical-feedback.cjs` 同四视口逐个全绿：真实提交所得纠正信息、提示开关、刷新、后续成功替换前次失败、风险反馈不重复结算、错误/正确转介和回诊通知均保留。最后修正历史 guard 测试使用真实正在转介患者 UID，重新完整运行1366×768通过；前一四视口运行已实际验证其他 C1 新增断言。统一最终运行仍需四视口复跑该最后版文件；本次不把前一版本的历史 guard 伪称为已在其他三个视口测试。
4. 单次测试后关闭 context/浏览器、释放本机资源；均 exit 0 且页面错误数组为空。原始日志与新旧检查脚本位于本机独立证据目录 `/tmp/clinic-c1-web-7Xu2sN`。不触发 CI、不 push、不修改用户主工作树或保存。

5. 完整本机 auxiliary 9/9 commands（含原数据82,707检查报告、31状态签名、历史结算、同步存档和新增6条 stable reason 测试）通过；D2 静态入口闭包39/39且8/8独立合同通过。两项均本机 exit 0，未执行任何网络部署。

## 同一实包前后投影确定性配对

不同 Web 实现使用同一实际引擎视图，读取基线146b9ea原 `presentation.js`、`dialogs.js`、`web/ui/workflow.js` 和候选临床投影；所有状态由同一真实本机 release WASM 固定随机种子驱动。16 科×4 难度，每一组合开班、实际开具检查、等待、确认诊断：256 个真实场景、192 次成功的引擎动作、666 条患者视图（602 active、64 examining），对比每个患者完整 medicationNavigation、getPatientWorkflowGuidance 和手术可用性 JSON，逐项完全相等（0 差异，exit 0）。raw WASM `6e36b56c8a6c0e7beac6cfd0838de50897c33a3084d865d964aefe57199169d5`。原始可重跑外部脚本、结果 `parity.cjs`/`parity.json`/`parity.log` 与读取的基线脚本位于同一证据目录。第一次探针误把 compact start 当目录完整回复，准备阶段失败；改用真实首次 view 的静态目录与后续 compact state 合并后重跑成功。这是探针使用修正而不是游戏状态变化。该有限真实轨迹证明原合法路径投影一致，不能代替所有游戏状态的穷尽验证。
