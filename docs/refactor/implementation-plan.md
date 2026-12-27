# Clinic in Session 可读性重构 Implementation Plan

> 基线设计/评估归档。这里保留评审时的合同、方案、任务和验收条目；实际阶段进度请看 [重构入口](README.md)，实测记录见 [持续审计日志](../continuous-audit-log.md)。

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:subagent-driven-development + test-driven-development + systematic-debugging + verification-before-completion. Steps are checkboxes. 根代理只调度、连接和及时反馈；独立代理实现、复核。

**Goal:** 落实原 Codex 重构评估的全部修复及结构建议，提高可读性，保持原有玩法、数据、静态离线体验。

**Architecture:** Rust/WASM 规则单源，普通 JS/DOM 静态脚本仍可 file://；按职责拆生命周期、排班服务/返床/危重、临床资格与结果、评分/结算及 UI 交互。先实证缺陷修复，再抽取；数据基线独立于通用约束；测试工厂与本地检查入口；条件性性能优化以实测为准。

**Tech Stack:** 现有 Rust edition 2021/Cargo.lock、gzip JS/WASM、Python、Node.js/Playwright Chromium、git worktree。

**Spec:** design.md；报告 Clinic-in-Session-PR29-47e38d8-重构评估.md 第3–5节。

## 全局约束

- 映射使用 d1df47b9eb2f9f78a28f43cb15d1e35710d5a0dd；实施前核实最新授权 main/tree 与此版本差异。逐阶段用独立 worktree，main/旧PR工作树保持不动。不创建/更新PR、不push、不触发或等待远端CI；不删除现有workflow强校验；只本地适配必要测试路径。
- 不替换架构或框架，不增加旧存档兼容工程，不改病例、公式、药械、设计、概率、字体布局。满床继续倒计时、异步事件等待、普通用药免查体且仅替代路线限制保持。现行 60 分钟上限、抢救/续诊正交、术前计时/术中暂停及合法跨班危重不可改变。保持 Game clone→动作→持久化→提交的事务顺序及JSON/WASM接口。
- 每个工作树独立编译，生成包单独验收：保留 d1df47b 仅 release 使用 compress-relocations、debug兼容、无reference-types修复，使用已有本机工具链不擅自下载对齐。最终实际引擎包不得过期。所有状态/规则有唯一责任；当前版本自产存档可靠往返。仅修有证据缺陷，行为修复与搬移代码分开commit。
- 每阶段代理声明文件所有权和基线SHA；同文件互斥。整合代理串行 cherry-pick，产生审计片段逐阶段追加 continuous-audit-log.md（发现→复现→原因→改法→红绿数字→提交、范围/未穷尽）；避免多人同改日志。失败只 revert 自己的新提交，不 reset 用户main或删未提交文件。

## 原报告逐项追踪（静态核对，不把旧报告反例称本轮重测）

| 编号/建议 | d1df47b 已核对情况 | 任务与验收 |
|---|---|---|
| S0 §2 先合并、渐进 | #29/#30已合并，WASM兼容与Actions整合 d1df47b | B0基线、R8终验 |
| F1 §3 P1 设置失败 | screens.js:1008、2473先改gameState，bridge.js:346–445成功主要更新snapshot，catch不回滚已确认设置 | B1真实浏览器单次失败/重试/快速提交/跨页、折扣/提示/存档/快照一致 |
| F2 §3 P1 收据 | clinical.rs:1899–2006先生成收据和emit，clinical尾部~883后补床/刷新/交班 | B2统一最终快照口径、各类补床，时间/最终评分规则不变 |
| F3 §3 P2 提前离岗自产存档 | shift.rs:1390+提前finish清pending_exams，lib.rs:~491仍把 examining+空医嘱规范化waiting，正常跨班已改善 | B3普通检查取消后的当前版交班状态restore等价 |
| F4 §3 P2 no_drug解释 | clinical.rs evaluate_orders/doctor.rs账本/screens.js混选仍按选中具体药物而非有效方案显示；不改命中/互斥 | B4三组合，分数和金币不变，风险与有效方案文案一致 |
| F5 §3 P2 重复缩放 | bridge.js:140+清CSS zoom后才查缓存 | B1两次125再100时实际缩放1.25/1.25/1 |
| F6 §3 P2 保留未读 | notifications.js:555/605无条件标读，i18n/screen开关存在 | B1或U2 true/false真实跳转，手动标读不变 |
| F7 §3 P2 药名来源 | catalog/options/复盘分局部全局来源，有意差异保留 | B4局部临床/复盘与选择名一致，全局参考保留 |
| S1 §4.1 事务 | PR30 browser.js锁含整个动作、增加browser-save-conflict，web.rs保持克隆持久化提交 | 保留，B1/R8真实并发、写失败与重载 |
| S2 §4.2 lib入口 | Game/Patient及apply体积大、资格重复；PR30仅功能改进 | C1动作前置与设置部分抽取，保持JSON |
| S3 §4.2 clinical路由 | clinical.rs:433–891 match即时/耗时/返回/评分混合 | C2按临床操作责任抽取与明确时间尾部 |
| S4 §4.2/4.3 服务/返床/时间 | PR30已有同刻批处理、优先级、跨班、满床倒计时；到期/候床/等待查询仍散 | T2抽查询/事件/床位；不恢复报告旧冻结规则 |
| S5 §4.3 终止/危重新发作 | Patient::clear_pending_after_death PR30已抽，两个入口仍分别记账；多个新危重/复发/错误手术字段操作 | T1共用一次终止/新episode，保留已有清理 |
| S6 §4.4 药械评估/评分/信用 | regimens、options、lib、clinical多重资格/命中/反馈；已有FirstTreatmentCredit保护 | C1+C2单一资格、OrderAssessment/计分结果、首次/补救奖励；不改数值 |
| S7 §4.2/4.5 HUD | screens.js仍2680行，renderGameHUD重建/绑定 | U1/U2 workflow/queue/chart/events/settings/tutorial职责、原DOM/焦点/滑动/教程 |
| S8 §4.5 导航阻断码与身份 | JS按“开具诊断”“知情人访谈”等文案判断，Rust数组下标关联 | C1+U1稳定code+原文本；渲染副本不重排底层索引 |
| S9 §4.5 bridge消息性能 | options.rs生成所有患者候选；旧报告第15次选项约87.5%回复 | P2新实测，必要且达阈值才共享静态描述/历史摘要 |
| S10 §4.5 图鉴 | encyclopedia.js多次线性查找/逐科遍历；bridge反复构建 | P1Map+一次分组+详情懒生成，同机p95/条目等价 |
| S11 §4.6 数据 | build.rs手列15科并缺目录跳过；validator精神科字段交集/固定新增50/总数 | D1清单、显式路线必填、独立发布基线、错误明确、1082深比 |
| S12 §4.6 bundle与lab-guide | d1df47b已固定CI Rust1.100.1、重建diff、lab-guide、debug兼容、Node24 Actions | 不重复，不远端运行；B0/R8真实两次本机构建、raw WASM与嵌入一致 |
| S13 §4.6 现役与legacy独立、发布清单 | 活动浏览器复用legacy/package.json；.assetsignore缺docs，未证明线上暴露 | E1独立依赖锁和本地可执行分组，D2本地资源过滤、不发布docs |
| S14 §4.6 测试工厂 | 多个单独WASM实例/浏览器等待重复；原审查探针仍在 原评估隔离证据目录中的 checks | E1独立实例、RNG/存储、动作完成/ID、换序；保留三层实际测试 |
| S15 §5 实施顺序 | 报告反对跳分钟/全量重写，不证明任意危重可救 | 小步TDD/版本验收，R8有范围、有数据地最终报告 |

## 结构可读性验收

Before（d1df47b）：engine/src/{lib,web,save,catalog,regimens,options,clinical,shift,doctor,skills}.rs；clinical/ 有分类测试、shift/deadline_tests；root JS由 index.html依次载入 bridge/browser/screens/dialogs/presentation/notifications/encyclopedia/game-ui/...，tests 24个独立CJS + wasm-compat.py，现役依赖legacy。

After 职责目标（真实模块名称由实现代理据Rust可见性细化，不准只按大小机械切块）：

    engine/src/
      lib.rs          model/入口与模块注册
      actions.rs      Game::apply -> 前置/dispatch
      web.rs save.rs  WASM/原子持久化
      clinical.rs     临床入口编排
      clinical/{eligibility,orders,treatment_score,discharge,services,rescue}.rs + 分类测试
      shift.rs        班次生命周期/advance编排
      shift/{timeline,services,placement,critical,followup}.rs + 专项测试
      options.rs      纯投影，不重造资格规则
      catalog.rs regimens.rs doctor.rs skills.rs
    ui/{workflow,settings,hud-queue,patient-details,hud-events,tutorial}.js
    screens.js        页面/HUD编排、原全局入口保留
    bridge.js         已确认投影/dispatch
    browser.js        宿主/存储/锁
    encyclopedia.js   索引与展示
    database/{specialties.json,release-baseline.json,既有科室与case-index}
    tests/{support/{wasm.cjs,browser.cjs,...},package.json,package-lock.json,既有及新增独立回归}
    tools/validate-local.py
    docs/{refactor-architecture.md,continuous-audit-log.md}

模块边界验收：入口文档包含 index.html→bridge/browser→web.rs→Game::apply→领域事件/评分→投影/DOM 的一次完整动作链，责任及不变量、依赖方向、独立测试入口。原 lib.rs 728、clinical.rs 2655、shift.rs 2941、screens.js2680 行（含测试）仅参考；禁止把原同样大函数搬个新位置/复制业务分支；状态改变唯一责任，读写分层，不能双向循环。保持DOM ID、样式、脚本普通script加载和file://；更新递归语法及发布清单。最终提供目录树、模块职责/API和实际before/after LOC、调用关系，不以减少行数为成功。

## Review Focus

1. 同分钟死亡先行、休息/返床批处理/后到诊、满床返床续计时/危重警报，事件顺序不可改变、不会重复记账。
2. 当前自产的交班档重载、失败写，真实Web Lock并发、陈旧tab、无锁现有安全拒绝、合法携入危重/手术准备与进行。
3. 四难度用药免查体/替代路径、不诊断精神科允许的转介、药械双向、混选风险、首次/补救与+10/+20/+25延时。
4. 真实桌面/移动/窄屏UI、教程/抽屉/焦点/滚动/一次点击一次提交、中文改变不导致导航失败、药物参考/复盘。
5. WASM真实release/debug/无reference-types、生成包解压一致，file://和本地发布清单新目录资源完整，docs/tool/test不发布。

---

## 第一阶段：基线与独立可复现问题

### B0 基线、轨迹与工作目录（整合验证代理前置）

**Reads:** 最新授权本机main + d1df47b、原 原评估隔离证据目录中的 checks/{edges,ui-settled,notify,perf}.cjs 以及原日志；**Produces:** SHA/tree、engine.js raw/decoded SHA、实际本机工具版本、失败/通过输出、固定种子。原主目录未跟踪的 tests/overtime-wasm.cjs 不接触。
- [ ] 确认最新 main 与任务指定精确SHA，创建隔离基线，历史探针只读针对当前实际WASM/浏览器重新复现，不用旧日志认定新版本仍失败。记录早离岗、收据、混选药、提示、缩放、未读、图鉴与消息实际基线。
- [ ] 用现有工具验证 cargo test --offline --locked --manifest-path engine/Cargo.toml --lib；python3 tools/validate_specialties.py；python3 tools/build_simulated_labs.py 隔离验证无数据diff；node tests/lab-guide.cjs；node tests/treatment-routes.cjs --expect-fixed；所有现役/legacy命令。实际测试数记新结果。
- [ ] 两独立 CARGO_TARGET_DIR 执行 python3 engine/build.py，原始WASM、嵌入JS、同机重复哈希比较；python3 tests/wasm-compat.py 使用已有wabt，debug cargo build --locked --target wasm32-unknown-unknown --manifest-path engine/Cargo.toml。可能本机构建不同于原CI，只声明同机确定性，不越权匹配工具链。

### B1 已确认设置 / 缩放 / 通知（可与 B2/B3/E1 并行）

**Own:** bridge.js, screens.js设置/教程开关小区域, notifications.js, tests/settings-transaction-browser.cjs。**Consumes:** snapshot.settings, sequence; **Produces:** submitSettingsPatch(patch)->Promise，成功应用确认值，失败恢复确认值；gameState.settings 不含未经确认的游戏提示状态，draft表单/预览为单独对象。
- [ ] 红：从旧 ui-settled/notify 真实Browser probe增加单次QuotaExceededError后UI、snapshot、localStorage、used_hints、折扣都一致；重新选择患者再成功wait仍无提示。连续快速 true/false 且先失败/后成功、先成功/后失败、跨tab、重载断言最后成功值，不可覆盖后续请求；提示成功后的扣分正确。
- [ ] 改为每次提交小patch，序列化从已确认设置开始；事务成功后才显示计分相关状态，失败恢复最近已提交值；缩放125→125→100实际1.25/1.25/1，异步apply_zoom错误不能破坏缓存；keepUnreadInStack仅控制点击跳转，不影响明确标读。
- [ ] 绿：新测试、repair-browser、browser-save-conflict、tutorial、所有真实现役browser；分别设置、缩放、通知独立commit。

### B2 结算收据（独立Rust代理，与B1并行，B3独立但串行整合）

**Own:** clinical.rs::discharge 与clinical动作尾部、tests/discharge-receipt-wasm.cjs/clinical/discharge_tests.rs。**Produces:** DischargeSettlement pre-state + settle_discharge_receipt(i,settlement) 仅在该动作实际分床、末床交班和刷新完成后填 receipt，通知/复盘同口径；保留医生账本/应力与随机效应按现有时点。
- [ ] 红：edges随机字节21 normal TSH/finish/restore→easy精神科8次wait→discharge；新基线按实际患者ID找床位，另建无候诊、普通候诊、检查返床、转介返床、加班末床。assert receipt.ratingAfter==view.rating、scoreAfter==view.score、两净变化==最终减前值，通知/复盘同值，无额外时钟/随机变化。
- [ ] 实施最小修复，只统一最终快照口径，不改最终分值、公式、即时补位、事件优先级和死亡/coin结算；compare去掉获批改变的字段后全部状态与事件等价。
- [ ] 绿：五类真实WASM、相关Rust与浏览器结算；真正重建/兼容验证，单独commit。

### B3 提前离岗自产档一致（Rust生命周期代理）

**Own:** shift.rs::finish，lib.rs恢复规范化局部，tests/early-handoff-roundtrip.cjs或独立Rust档测试。
- [ ] 红：固定字节21普通精神科开 tsh，480分钟提早finish（原检查到期496），当前自产序列化不编辑即restore；检查now/phase/病人status/pending/exam_returning/slot/报告/score/coins，重复load一致；提前离岗不能假称检查完成，无额外报告/分数/通知。未完成转介/留观仍禁止提前离岗；正常跨班/术前术中/换科不变。
- [ ] 最小修正 finish 当前取消状态或限制恢复规范化的适用阶段，经对照确保交班显示/规则正确；不新增旧档迁移与不必要业务禁令。B2/B3串行整合后重跑两测试，真实重建。

### B4 反馈解释/名源（在B1后，时序和临床抽取前独占）

**Own:** doctor.rs奖励分类展示、clinical.rs evaluate_orders来源、复盘窄调用点screens/dialogs/bridge、tests/no-drug-label.cjs。
- [ ] 红：edges固定0x66656564找到onc_rectal_01，三组合 [no_drug]、[loperamide]、[两者]；历史45/0/35、风险及金币由当前基线重新确认。混选有效 no_drug 不标“有效用药”，风险扣分与收益金额不变；正向/双向药械及补救和重试不改变数值。
- [ ] 账本标签来自真正命中方案类型，不取“是否选了非占位药”；不改no_drug互斥/命中设计。neuro_seizure_01/haloperidol局部选择名与该病例回顾一致，全局药物参考保留其目录名；列共享ID的名称/说明分类差异而非强制统一所有数据。
- [ ] 新WASM/浏览器与四难度反馈回归绿；行为修复小commit。

## 第二阶段：工程设施与领域边界

### E1 现役测试基础设施（B1–B3时只新增文件，迁移重叠测试需等其合并）

**Own:** tests/support/{wasm.cjs,browser.cjs}, tests/{package.json,package-lock.json}, tools/validate-local.py；逐脚本迁移及现有 workflow 本地适配另commit。**Interfaces:** createWasmHarness({bundle,seed,randomBytes,storage}) -> {act,restore,saved,view,replyBytes,memoryCapacity}；默认独立RNG/存储，显式传入才能共享。openClinicPage({browser,viewport,offline,storageContext,fixture}) -> {page,clickAndSettle,actionAndWait,readSave}；默认独立context。
- [ ] 新工厂独立随机和存档、相同种子重复、拒绝和restore测试。保留真实WASM、真实browser.js/DOM、Rust三层，杜绝复用生产规则自动生成评分预期。
- [ ] 现役测试独立依赖/锁（稳定 Playwright 1.66.0），复用机器既有安装或离线缓存；不能离线生成真实锁则报告所需许可/阻塞，不伪造。legacy保留原依赖。现有脚本逐个迁移重复的读取包、随机、内存存档、等待与业务ID查找；单独跑每个脚本、换序两轮，保持所有历史断言。
- [ ] 本地单入口 python3 tools/validate-local.py 提供 data/rust/wasm/browser/legacy/all；失败退出非0，报告精确命令和SHA，不调用远端CI、不联网安装、不跳过测试。路径改变才本地同步原workflow现役路径/递归syntax及诊断；不触发GitHub运行。将历史探针中少量固定高价值案例纳入独立测试（11科受限双危重、8班等待0星、稳定转介/救护边界）。

### T1 排班危重终止/新发作（B2/B3/B4合并后开始）

**Own:** shift.rs, shift/critical.rs 新模块，clinical.rs仅新危重复发/错误手术调用；分类测试 shift/critical_tests.rs 或现有 deadline_tests。**Interfaces:** Patient::begin_critical_episode(countdown:i32) 统一新发作初始化/重置延时；不能用于当前已有活跃危重。Game::record_patient_death(i:usize,cause:DeathCause) 仅第一次从活到死才可记账，复用已存在clear_pending_after_death；通知/床位事件时机由现编排保留。
- [ ] 增加对已存在两种死亡入口的单次记账、同刻抢救/失败、重载不重复、真正新发作可清延时字段、活跃危重错误手术不补时的特征测试。现有PR30全部危重交班/满床/术前中例为保留测试，不能退回#29行为。
- [ ] 先提取共同终止和死亡清理/统计，再提取新episode；一项一个小commit，已通过characterization仍逐字段相等；实证新bug单红测试/单commit。
- [ ] 完整Rust、真实WASM计时/抢救/转介/路线/压力对照及无reference-types，明确状态写入唯一责任。

### T2 服务查询/返床/时间线（T1后，同一领域，不与C1/C2并行）

**Own:** shift.rs, shift/{timeline,services,placement,followup}.rs，clinical服务调用点经批准接入；**Interfaces:** PendingService{kind:ServiceKind,patient:usize,due_at:i32}，Game::pending_services_until(end:i32)->Vec<PendingService> 纯查询并有明确稳定同刻顺序；Game::next_actionable_event()->Option<i32> 同源到期与真实危重/交班边界；waiting_slot_except(&Patient,Option<usize>)->Option<String> 与唯一 queue/priority 规则。
- [ ] 保留 smart_standby_settles_all_same_minute_returns_and_death_still_wins、timeline_critical_patient_dies_while_waiting_for_bed_after_exam_return、exam_return_claims_same_minute_death_bed_before_ordinary_waiter、doctor_exhaustion_precedes_patient_events_at_the_same_minute。冻结普通/返床多类型同时等待、危重警报、新到诊、监测、手术准备/进行、ward、加班60min、抢救和续诊正交、5分钟恢复余数以及概率随动作触发的逐事件轨迹。
- [ ] 先纯查询，后提取 event handler、返床eligibility/assignment、监测；保留PR30同分钟advance/death→同刻完整return batch→assign→其他事件，以及满床倒计时；不可统一所有服务成一个状态或跳时。
- [ ] 每个模块绿灯独立commit；64自然班/64双危重/128策略对照逐字段、通知、时间、随机轨迹、奖励一致，除批准B1–B4行为修复外不改。

### C1 临床资格和动作入口（T2后）

**Own:** actions.rs、lib.rs Game::apply入口、clinical/eligibility.rs、options.rs及窄临床调用点。**Interfaces:** ClinicalGate{allowed:bool,missing:Vec<GateReason>,allowed_ids:Vec<String>}；enum GateReason 以稳定英文code序列化；保留原JSON字段/文本，另增 missingCodes 或同义结构供U1。Game::clinical_gate(i,action_kind) 纯查询；apply真正再次校验同源gate而非信任UI。
- [ ] 普通502/替代580、四难度、精神科原报告82例未正确诊断可转介及7例器械例外按新基线锁定具体case ID。比对原 options ids/资格/真实拒绝结果；无效id拒绝后存档/时间/评分不变。
- [ ] 提取动作入口和已确认设置部分、Patient medication_ready/drug_block_reason/medication_missing、ward/reassessment requirements中可共享部分，保留提示与可评分方案范围差异。明确公共查询不写病人；可靠 blocker code 不匹配翻译。
- [ ] 4,328路线/17,038反馈/2,164结构化反馈与拒绝测试绿；公开契约冻结，交给U1。

### C2 临床处理/结构化治疗与奖励（C1后）

**Own:** clinical.rs, clinical/{orders,treatment_score,services,discharge,rescue}.rs，regimens.rs仅明晰接口、doctor.rs 消费奖励决策。**Interfaces:** OrderAssessment{plan_result,harmful,extra_drugs,extra_devices,score,stage,matched_plan_kind,corrective_reasons}，纯 assess_orders(&Patient)->OrderAssessment；apply_order_assessment(i,result) 状态写入；reward_treatment仅处理首次信用/金币/扣款，FirstTreatmentCredit/复发状态保留；独立评分与DischargeAssessment仍按既有整数和精神科特殊归一化。
- [ ] 固化 ordinary/alternate/feedback/treatment-routes 四层每次操作的命中/风险/附加/阶段/反馈/settled_score、治疗次数、逐笔coins、提示折扣、复发与双向药械、错误及重复、plus10/20/25。B4显示已纠偏保持，不能只比较总分。
- [ ] 按职责提取 off-bed referral/exam/ward/surgery、药械match/score、discharge与monitor、救命延时，明确每动作即时效果、耗时到边界、延迟事件/评分时点。纯结果统一供评分、提示与奖励，避免三处重复判；不能双扣时间或提前结算。保留现有 credit 欄位而非重写状态结构。
- [ ] 每小模块独立commit；重建实际WASM/兼容；完整Rust、四难度实包、多种奖励与计分边界绿，独立审查调用链。

### U1 工作流与稳定阻断码（C1冻结接口、B1完成后；C2若不变更契约则可并行）

**Own:** ui/workflow.js、screens.js getPatientWorkflowGuidance/clinicalCorrection、presentation.js medicationNavigation、dialogs.js导航入口，index.html注册由整合代理串行。**Interfaces:** workflowGuidance(patient,gate)；navigationForBlocker(code)，返回兼容现有builder和DOM。
- [ ] 每项阻断类别真实页面验证按钮/弹窗/快捷路径/教程；显示文案或语言改变时仍导航到正确动作，未知码不误导。渲染展示排序不能改Rust患者数组索引；业务ID非选项位置选择。
- [ ] 提取可单测的 workflow/eligibility model，根据 engine code 导航，消除中文匹配造成隐式规则，保留现有文案、提示权限。
- [ ] 现役浏览器9+新增、tutorial 6条12步、4类viewport通过；实际file://加载新脚本。

### U2 HUD / 视图渲染 / 设置及教程模块（U1后，禁止其他人同时写screens.js）

**Own:** screens.js、ui/{settings,hud-queue,patient-details,hud-events,tutorial}.js、index.html、递归语法/发布入口局部。**Interfaces:** renderHudQueue(viewModel)、renderPatientDetails(patient,workflow) 模板返回原DOM；bindHudEvents(root,handlers) 统一绑定与生命周期，renderGameHUD仍orchestrator；原openSettingsModal、tutorial函数入口不破坏。
- [ ] 真DOM characterization：1366×768/390×844/320×568/844×390，焦点/键盘/选择、切科、滚动、抽屉/手势、查看病历与通知、教程元素定位，一次点击一次提交，等待事件，原DOM/CSS IDs不变。
- [ ] 先提取无副作用模板及 view model，拆队列/病历，再事件绑定/焦点和滚动恢复，最后分离 tutorial/settings。保持布局动画和操作，不引入打包器；index.html用普通script按依赖顺序载入。
- [ ] 浏览器全部真实测试，新目录资产与语法递归检查；before/after树、职责、测试入口记入架构文档。

## 第三阶段：工程/数据/性能（可并行但文件独占）

### P1 图鉴索引与分组（B1后，和T1/T2可并行，bridge.js投影区域独占）

**Own:** encyclopedia.js、bridge.js收藏投影、tests/encyclopedia-perf.cjs。**Interfaces:** buildCaseIndex(cases)->Map(id,case)，groupCollectionByDepartment(entries,index)，一趟分组，保留顺序；reset/换科/目录变化索引失效，懒详情不预构全部。
- [ ] 原perf.cjs同机Chromium1366×850，220/1082收藏，预热3，sync 30×5、render20，基线中位/p95；深比每科条目、变体、治疗/诊断、旧复盘/检查标签、搜索和顺序。
- [ ] Map/一次分组/延迟详情；低风险优化目标满库p95至少降20%、220不恶化>10%。记录真实A/B；若收益未达阈值再找热点，不改内容/框架，不宣称未测收益。
- [ ] 测reset/换科/浏览器及顺序均等价；commit。

### D1 病例目录清单与数据约束（独占build.rs/catalog.rs/validator/新清单，可和时序代理并行；build/bundle整合串行）

**Own:** engine/build.rs、engine/src/catalog.rs、tools/validate_specialties.py、database/{specialties.json,release-baseline.json}、tests/specialties-manifest.py。**Interfaces:** 权威16科id/路径/打包顺序/精神科入口清单；明确路线schema必填和唯一诊断/引用关系；独立发布基线16科/1082/精神科220/既有case-index顺序。缺失科室、cases/drugs/exams在生成阶段明确报错。
- [ ] 临时拷贝里删除科目录/文件、重复case ID、未知诊断/引用、缺必填/互斥路线字段、合法新增fixture，预期明确拒绝/接受；现在所有病例照旧通过，不修改数据以迁就验证。
- [ ] 清单供生成和运行时校验使用；精神科不再成为所有科字段交集，发布总数/当前新增数不作为未来任何病例通用规则，避免从生产配置生成全部测试期望。保持稳定ID和排序，有意例外明确记录。
- [ ] 1,082case-index与WASM view深比，全部检查/药械引用、数据/生成校验，真实重建兼容。若build依赖需要调整仅使用锁内现有离线版本，不擅自网络升级。

### D2 部署资源清单本机核对（与D1/E1可并行，最终复查U2目录）

**Own:** .assetsignore、README.md发布说明/新架构入口、tests/published-assets.py。**Interface:** 本地枚举实际 wrangler.jsonc根路径与忽略规则、index.html脚本/CSS/必需资源包含断言，docs、测试、源码、legacy和开发敏感配置排除，engine.js嵌入数据。
- [ ] 原报告只是发现docs/未明确排除，不宣称线上泄露。测试示例docs/不进入发布集、运行资源及新ui/全部包含。
- [ ] 最小修改必要ignore项、README/说明。使用已有本机工具或静态规则与真实页面request evidence核对；禁止调用部署、实际发布或远端CI。单commit。

### P2 WASM桥消息（条件性优化，C/U/P1稳定后）

**Own:** options.rs render_state、browser.js cache、bridge.js消费、screens.js复盘局部、tests/payload-equivalence.cjs。
- [ ] 原edges固定随机字节21，easy精神科endless level2，逐步等待记录原UTF8回复、options字节、非在床options字节、线性容量及存档大小。旧报告第15次288,820/329,923字节仅历史。若当前options/非在床仍大于回复一半，评估共享静态检查描述或只给历史摘要；禁止删复盘、报告、历史标记或回床所需选项。无收益/语义风险则记录理由，不能假称做过优化。
- [ ] 同输入对比活跃/历史/转介/返床/跨班/重载及四难度全部病例、设置patch与恢复/错误回复。消费者可见语义/计分/真实动作/存档均等价；目标同第15步至少降25%回复字节，复杂班次p95不劣>10%，开局不退化。
- [ ] 达标则独立保留提交+真实bundle/矩阵/浏览器；未达阈值回退该优化提交，保留基准和实测候选说明，证明完成了报告的条件评估。

## 终验 / R8 独立集成和完整报告

**Own:** docs/refactor-architecture.md、continuous-audit-log.md最终完整追踪，整合工作树、最新engine.js重建；各实现代理此刻暂停写入。
- [ ] 遍历原报告F1–F7、S0–S15，逐条记录状态、实际代码模块、commit、测试证据、已证明的范围；已有PR30修复/已保护不重复；条件优化保留/回退的数字及原因。每阶段完整说明发现、复现、修改和验证，不能仅列建议。
- [ ] 结构可读性：实际before/after目录树，入口→调度→规则→持久化→投影的职责/API依赖图，单动作追踪路径、各模块关键接口及写权限，前后LOC作为参考。独立review确认没有搬大块、复制规则、死代码、动态额外副作用或循环依赖。新增目录确实由Rust/HTML入口调用。
- [ ] 两全新本机target release构建：同工具链JS、raw WASM逐字节重复，解压与原始一致，WASM.Module ABI imports/exports核对、无reference-types测试与debug build。仅本机，不对未使用的远端工具链声称一致，也不触发CI。
- [ ] 数据、递归JS语法、Rust完整单测、现役所有可单独运行CJS和9+真实Chromium E2E，legacy独立51+单测和12+ E2E（报告新实数）。1,082病例×4难度4,328治疗路线、17,038反馈、2,164结构化反馈、82,707检查报告分别核对，不混计；全部现役依赖锁、独立实例及换序回归。真实浏览器覆盖移动横/竖屏、窄屏、焦点、抽屉、教程、复盘、失败设置。8班困难实际页面主动操作（脚本与人工实测分开表述，不声称机器人脚本为真人）。
- [ ] 压力：同一固定种子自然困难精神科无尽64班；真实32双危重开局×2合法策略=64轮；16科×4难度×2固定策略128班；三个种子精神科困难战役各8关24；11科地狱880种顺序（历史132双稳）；危重末床、同刻死亡、缺药器械、跨班手术及多危重携入容量真实重载。以最新基线固定轨迹为预期，逐操作compare now、占床、到期、病情、死亡、计分、金币逐笔账本、通知；批准的B1–B4行为变化独立解释。不能将21人规则死亡或任意地狱路线不可救当做必然bug，也不以有限样本承诺所有可救。
- [ ] 当前自产合成存档：原子失败/重试、同时写、迟到旧标签、无锁已有安全行为、恢复状态, 连续操作/点击后重载；禁止读玩家私人存档。所有探针使用独立浏览器context/WASM instance，冲突测试显式共享。
- [ ] 性能报告同机重复测试220/1082图鉴、中位/p95及payload逐时点大小，无实际收益不保留风险性接口改造。明确未穷尽任意三危重、长期经济/学习、全部浏览器/真实医学内容。
- [ ] 在独立集成分支完成审计记录、commit列表、SHA、实际测试及bundle散列、干净状态；本轮不建PR、不push、不运行CI。只在用户后续明示时合并到本机main或发布。

## 调度与冲突约束

1. A：B0先冻基线；B1 browser、B2 discharge、B3 handoff、E1新增工厂可独立worktree并行，B2/B3相互整合后重跑；E1不修改别人正在改的测试。B4在B1及B2之后单独处理。各缺陷必须有真正Red/Green，若本轮基线已修则加确认回归，标记无需重复实现。
2. B：T1→T2→C1→C2串行（Game/Patient/clinical/shift共享字段）；E1既有脚本迁移、D1数据、D2清单、P1图鉴独立并行。所有写入engine.js的重建只在各 agent worktree；整合代理按最终源码重新build，不 cherry-pick竞争二进制。
3. C：C1稳定JSON契约后U1→U2；与C2并行仅在 C2不改该冻结契约的前提，最终集成后browser全部重测。P2等所有相关模块和图鉴确定再实测决定。各阶段审计片段由整合代理追加，避免日志冲突。最终R8做完整独立审查，不接受单纯“agent说通过”。
4. 每次分派明确实现职责与独立复核职责，整合者负责协调依赖及及时记录状态。多代理并行最大化但不冲突；在任何阻塞或新实证缺陷时执行独立红绿修复，不把长任务当作无限重写。
