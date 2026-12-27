# Doctor Simulator 引擎、病例目录渐进重构 Implementation Plan

> 基线设计/评估归档。这里保留评审时的合同、方案、任务和验收条目；实际阶段进度请看 [重构入口](README.md)，实测记录见 [持续审计日志](../continuous-audit-log.md)。

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox syntax for tracking.

**Goal:** 保留 PR30 后全部玩法、WASM 构建兼容和离线能力，消除评估中的状态/临床/目录维护风险，使项目结构清晰。
**Architecture:** Game/Patient serde 模型保留；行动、临床、班次、目录、投影各有责任，纯查询和逐分钟转换单一事实源；实包逐字段等价验证。
**Tech Stack:** Rust + serde/serde_json/rand, wasm32-unknown-unknown, Python stdlib, Node CJS + existing Playwright。
**Spec:** engine-design.md（同目录，主代理整合审批后实施）

## Global Constraints
- d1df47b9eb2f9f78a28f43cb15d1e35710d5a0dd 本机独立工作树；本草案作者不改实际项目。
- 用户不需要CI：本地实测、独立复审，不推送、不触发/等待远端CI。不删原CI，必要时同步已有测试引用。
- 无运行时新增依赖，无新兼容工程；保持当前版本 save/restore、现有 ABI/JSON/病例 ID/排序/选项/耗时/分数/风险/奖励。批准的 bug fixes 分开 TDD commit，其余字段完全相同。
- PR30 后同刻完整事件、满床已有危重倒计时、跨班继承、术前准备各有保护；不要退回 #29 行为。
- 每次提交的本机生成包对应源码、独立完整验收，所有发现/修复/结果供主代理更新 continuous-audit-log.md。独立 reviewer 重跑实际包而非只看静态 diff。

## 目标目录、明确 owner
engine/src/
- lib.rs: serde 模型和共用状态方法，动作签名保留；action.rs: 命令/设置/phase/患者/choices 校验。
- web.rs: 唯一 clone→apply→serialize→persist→replace→reply 事务，不改ABI；save.rs: 读档与索引校验。
- clinical.rs: 路由协调与动作成本处理。
  * clinical/diagnosis.rs: diagnosis/interview/physical/current shift history。
  * clinical/eligibility.rs: 纯资格，缺失理由稳定码。
  * clinical/services.rs: 检查、转介、复评、留观、手术开具与完成（不拥有时钟）。
  * clinical/orders.rs: 普通药械、会诊、纯方案判定、结果应用与首次治疗信用。
  * clinical/rescue.rs: +10/+20/+25 资格与重叠条件，临床补时。
  * clinical/assessment.rs: treatment_score、case assessment、discharge/receipt，monitor 初始。
- shift.rs: open/start/continue/finish、抢救加班与续诊生命周期安排。
  * shift/timeline.rs: process_events/advance_to/advance_elapsed_minutes，唯一逐分钟时钟编排。
  * shift/services.rs: 纯服务截止查询、事件优先级、等待 horizon。
  * shift/placement.rs: 床位查询、安置与返床优先/类型。
  * shift/arrivals.rs: 开局/随机到诊、压力，随机调用顺序。
  * shift/patient_transition.rs: 死亡终止、新危重窗口、分钟病情转换。
  * shift/monitoring.rs: 出院 monitor/followup/复发执行。
  * shift/rating.rs: raw rating、multiplier、refresh rating/score/stars 公式。
- options.rs: 每类 action projection/allowed IDs 共享，render_state；catalog.rs: 目录/稳定索引、local/global query；regimens.rs: 可评分方案和主方案两类；doctor.rs: doctor资源与coin ledger/奖励；skills.rs；tests.rs。
- 所有已存在 *_tests.rs 保留。移动需调整原调用位置或有限 pub(super) / pub(crate)，勿公开到外部。
engine/build.rs: 生成目录读取 database/departments.txt 单一16科清单；tools/validate_specialties.py 显式通用路线schema与引用；tests/fixtures/catalog-release-baseline.json 发布固定资料；tests/catalog-validation.py 数据边界测试。
测试组 own tests/helpers/wasm.cjs、tests/engine-golden.cjs 与 active browser 工厂/依赖隔离；引擎组 own tests/engine-edge-regressions.cjs；Web owner consume 约定好的新增 missingCodes 和局部标签。父级shift.rs/clinical.rs/options.rs/lib.rs 串行单 owner，会触及同文件不得同时进行。主代理统一整合和审计日志。

## Review Focus（每项需本地实测）
1. 同刻报告/死亡/新到诊、满床危重：Task3–5。
2. 失败持久化、reload、提前离岗、跨日同科 vs 换科：Task0,1B,5。
3. 历史信用、错误/混合用药/复发、补时、hint折扣：Task1C,6,7。
4. 缺失/重复/扩库/特殊路线引用、局部语境：Task8–10。
5. WASM ABI、debug/release/canonical、性能回包和 file://：Task0,11。

## Task 0: 固定基线黄金特征（测试组）
Files tests/engine-golden.cjs + tests/helpers/wasm.cjs；冻结当前实包作为读基线，不改代码。
Interfaces 测试工厂 boot(bundlePath,{seed,persist?,random?}) -> {act(command),restore(text),view(),save(),metrics()}（名字与总测试计划统一），每场景新 WebAssembly.Instance、独立随机流和内存宿主；只有冲突场景共享。
- [ ] Add 双包差分：每步 action/reply/persistedJSON/restore+view/error/持久化次数与随机调用序列/字节数，完整字段/数组顺序/文本/score/doctor ledger/options。compare baseline->baseline 必须全等；对测试输入内存里的 countdown、receipt、通知顺序、账本 delta 分别单字段 mutation 必须报差异路径，不弄坏生产文件。所有已知 bug trace 首先复现原值。
- [ ] 运行原 Codex probe、现有285 Rust、三套矩阵 details（4,328路线、136时序、17,038反馈）、2164 structured、82707 lab；固化实际 caseIndex/ID，不猜数组位置。记录 baseline blob/hash/toolchain、真实班次和受限危重压力轨迹。默认每个测试独立，单跑/换序相同。
- [ ] 事务失败写入/拒绝动作 -> 未写新档/已确认视图保持，view 完全只读；复测原浏览器真实 CAS 路径和当前版本 roundtrip。不要声称 RNG 回滚。
- [ ] Commit test(engine): characterize shipped gameplay and transactions。第一项实现前需 Golden 可用。

## Task 1: 3 个单独 bug TDD（不得与搬代码混合）
### 1A 最终收据
Files clinical.rs, tests/engine-edge-regressions.cjs。接口 private DischargeReceiptBasis 记录操作前 raw/rating/score, previous rating/score, base_delta, adjusted delta, 原 monitor/multiplier；Game::discharge(i) 产生中间记录，discharge action 完成补床、refresh 和可能 overtime finish 后 finalize receipt；不改公开调用。
- [ ] Test receipt_matches_final_snapshot: fixed random21，原 probe 精神科easy第1班8 waits now950，before59/847 i0 discharge，最终48/782，receipt ratingAfter48 scoreAfter782 ratingNet–11 scoreNet–65；op01=i9，付款/评分公式/时钟一致。baseline 实际 50/784 red。无候诊、普通候诊、检查返、转介返、加班末床与重复出院都测；各 delta accounting identity、一次 notice 同口径。
- [ ] 实现 finalizer：保留治疗 grade、上一条出院信用替换与即时安置，不能把封班独立扣分误归患者；按批准的玩家动作净变化口径入收据/通知。保持通知ID/次序，后端既有金币结算不动。
- [ ] 重建，所有 trace 除已批准 receipt/notice 变化一致。Commit fix(engine): finalize discharge receipt after placement。
### 1B 提前离岗
Files shift.rs finish + lib.rs validation（必要才改），edge tests。
- [ ] Test early_finish_roundtrip: fixed21 normal psychiatry1 i0 tsh due496; at480 finish；待确认规则提议：保持允许提前离岗取消检查，canonical waiting/pending=[]/exam_returning=false/return_queue_due=None；取消不是完成报告；已完成 exams、score/coins 不变；restore 原文与 phase/患者状态一致。baseline examining/false -> waiting/true red。另测正常 carry unfinished exam、referral/ward未返拒绝 finish、同科next vs retry/换科。
- [ ] 只归一 early cancellation 分支，不修改正常 relative deadline carry 或把 validate_save 改宽松消除 red；主代理确认该口径才做。
- [ ] 本地真实包复验并通过 cross-shift tests。Commit fix(engine): normalize cancelled exam on early handoff。
### 1C 无药混合反馈账本
Files clinical.rs, doctor.rs；edge tests。matched route 用内部 TreatmentKind::{Medication,Disposition} 或同义分类传递给 reward label，金额支付条件与类型分离。
- [ ] fixed0x66656564 第8次 normal oncology，onc_rectal_01 i1，no_drug 45/45 +29币 harm0、loperamide 0/+0、mixed 35/+26 harm1 正确治疗一次，mixed ledger 有效处置+9、额外-3（现状有效用药 red）。金额包括错诊+5等既有条件完全不改；双向联合、纯设备、错诊、部分完成、复发不重奖逐笔比较。
- [ ] 明确从匹配方案判定文案，而非非 no_drug 选项存在即有效药。保持当前混选规则和数值，禁止改成互斥或改命中算法；若分类对象依赖 Task6 则把此 fix 后置独立 commit。
- [ ] 全 17038反馈/4328路径与 ledger Golden，只允许批准的 label 变化。Commit fix(engine): explain scored disposition correctly。

## Task 2: Action/eligibility 边界（动作组）
Files add action.rs、clinical/eligibility.rs；modify lib.rs/clinical.rs/options.rs。保持 pub fn Game::apply(&mut self,a:&V)->Result<(),String>，移命令解析/设置、班次入口意图、patient资格、choices 校验。Patient::drug_block_reason()->Option<&'static str>, medication_missing, reassessment_requirements, ward_plan_requirements, awaits_followthrough, can_carry 等保留原签名，放纯资格模块。
- [ ] Characterize invalid phase/level/dept、choices重复/不可用/alias、未返床、正在手术/留观、续诊专属、hint折扣、设置类型/范围；expire_current_critical_deadlines 优先并返回 Ok，不当成拒绝；无额外random或持久化调用。
- [ ] 搬移按同一顺序，不先重写 serde 类型。必要时内部 ActionKind/BlockReason 枚举明确 mapping（现有文案、已有 drugBlockReason 不能删），后续Task7再与投影共享。
- [ ] Rust+Golden+browser CAS&setting通过。Commit refactor(engine): separate frontend action entry and eligibility。

## Task 3: 死亡/新危重 episode（shift owner）
Files shift/patient_transition.rs，clinical/rescue.rs；modify shift.rs、clinical.rs; add cases in existing deadline_tests/rescue_extension_tests。
Interfaces Patient::clear_pending_after_death(), open_critical_clock(duration:i32), progress_minute(...), tick_countdown(...); Game::record_new_death(i) 只在“活转死”两个入口调用，处理一次 clear+death counts，调用方保持 notice/refresh/床位/失败时序；open_critical_clock 只设置 rescue_used=false/minutes=0/countdown=duration；caller 仍设置 severity/critical/provenance/face等。
- [ ] Red controls/characterization: countdown 0直接操作、countdown1逐分钟死亡，两条路径清 slot/services/return flags/due/wardorders/surgery prep，stats+1，campaign2/endless3失败阈值，重复 view/restore 不二次计数；同刻医生完成恢复/费用后死亡、无未来报告。两个病人同刻通知序和队列原样。新危重/复发/已稳定零倒计时错误手术 reset，活跃错误手术 never lengthen，合法handoff不重置。现有 failed_surgery_cannot_lengthen_a_live_window、only_fresh_critical_episode_resets_extension_after_wrong_surgery、critical_handoff_*、extension_survives_save_and_reorder 均过。
- [ ] 提取两死亡分支共同逻辑（expire_current_critical_deadlines 和 advance_elapsed_minutes），原 tick_countdown 设置死亡/消息仍按相同条件；新窗提取 shift::tick_discharged/progress_minute 与临床错误手术三处；保留 wrong surgery min/saturating_sub/max 原罚。clinical/rescue.rs 保留 active_rescue_window/forced_joint_route/clean_rescue_module/overlap_extension 原判定，+10/+20/+25 total not cumulative。
- [ ] Rust+rescue+136 timing+真实完整 trace 相等。Commit refactor(engine): unify terminal and critical transitions。

## Task 4: 服务截止查询与返床分配（shift owner）
Files shift/services.rs、shift/placement.rs，modify shift.rs。Event十类不删不改；Patient::due_service_events(&self,i:usize,end:i32)->Vec<(i32,Event)> 列 distinct due exams BTreeSet、referral、ward、surgery prep vs surgery complete；Patient::service_horizon() iterator 保留 exams/referral/ward/surgery_until（与预备事件刻意不同）；Event::priority Handoff=0,Exams/Referral=1,others=2；同due同priority稳定原先顺序。assign_waiting/available_waiters/waiting_slot_except/unblocks_followthrough/free_slot*/outpatient_capacity 原签名移 placement。
- [ ] Existing + new tests 同刻多个返床+死亡释放床，先报告完再安置再到诊；overdue 原 due order 且时间不倒退、普通候诊和检查等待已有危重继续倒计时但不启动新进展、referral/术前完整进展、术中暂停，原门诊/病房类型与fallback，no actionable Err保持。确认 exam_return_claims_same_minute_death_bed_before_ordinary_waiter、timeline_overdue_report_batches_return_in_original_due_order、smart_standby_full_beds_stops_at_report_and_at_actual_return。
- [ ] 先抽纯服务枚举，保持原 Event 插入、VecDeque partition_point、稳定 sort_by_key 与 monitor/arrival/followup/checkpoint 原顺序；不把服务 horizon和出现时机混合。再移动床位规则。按相同接口复验，不重复分配。
- [ ] 两小 commits refactor(engine): centralize service deadlines; isolate bed return queues。每次 Golden/时序通过。

## Task 5: 班次主编排分出 timeline、arrivals、monitoring、rating（shift owner）
Files shift/timeline.rs, arrivals.rs, monitoring.rs, rating.rs; shift.rs 仅 lifecycle。Game::process_events(end,standby,work,interrupt), advance_elapsed_minutes(...), advance_to(requested_target,Activity,interrupt), advance_for, standby_until_event 保持；spawn/arrival/schedule_arrival/critical_arrival与权重纯方法移 arrivals；try_followup/followup/sync_monitor_to_clock/tick_discharged移 monitoring；raw_rating/multiplier/refresh_rating/refresh_score 移 rating。
- [ ] Characterize 所有 Event 同刻/迟到时序，notify顺序、rest%5/work5/night10、多个scheduled arrivals一次action、死亡/失败/应力提前停，monitor按实际时间，抢救60min与续诊独立，合法 same-dept next 相对deadline到新时钟一次，retry/换科清空。已有 merge_boundary_rest_before_terminal_deaths_and_business_events、merge_multiple_scheduled_arrivals_in_one_action、merge_dual_overtime_boundaries、merge_preop_surgery_timeline、merge_multi_patient_carryover。
- [ ] timeline 只搬现有逐分钟协调，使用Task4合法事件枚举；原编排 order 不搬乱；arrival/followup/solve_score 每组独立搬移和 Golden。保留 RNG 调用、概率按 action 触发及所有取整/clamp_offset。不能把固定或智能等待拆成随机等价的多动作。
- [ ] 整组4个可独立 revert 的 commit；本机自然种子班次、既有双危重压力、全量矩阵逐字段一致；review同刻失败、余数、跨班。

## Task 6: 临床动作路由、医嘱纯判定、评分/奖励（clinical owner）
Files clinical/diagnosis.rs、clinical/services.rs、clinical/orders.rs、clinical/assessment.rs；clinical.rs 缩为 small dispatcher。
Interfaces 保留 clinical(i:usize,kind:&str,choices:Vec<String>)->Result<(),String>；即时/推进动作可内部 ClinicalEffect::{Immediate,Advance(i32)}。settle_exams(i,due_at), settle_referral(i), settle_ward_plan(i), settle_surgery(i) 保持 timeline接口；examine/leave_for_service 同现行初始零耗时。evaluate_orders(i) 消费纯 classify_orders(p:&Patient)->OrderEvaluation (Waiting / MonitoringOnly / Complete(owned matched ScoredPlan) / Partial / Incorrect, 含required/risk/extras/decoy/penalty)，regimens::scored_plans 和 primary_plans 不混用。保留原 plan match tie-break min_by_key((penalty,Reverse(len)))。assessment(p,leaving)->V, treatment_score(p)->(i32,&'static str), workup_count/penalty/create_monitor 移 assessment，doctor credit/record 仍独立金额。
- [ ] Characterize pending drug+device 双确认、device-only care stabilization 不是完整成功、partial/wrong/no_drug/替代方案/风险附加、drug-first/device-first、首次信用/复发/诊断修正/当前班错术罚退款。逐项相比 report breakdown, p.harmful/extras/settled_orders/score, notice, corrective, doc ledger/coins, diagnosis/tx counters；4×502普通45、4×580替代完成；保留82无正确诊断转介、7无设备转介，查体非普通处方门槛；不重发首次奖励。诊断work一次、异步离床开具不额外时钟、到期结算一次、discharge零耗时。
- [ ] 每组分支一组移动（诊断/异步服务/普通与监护/出院assessment）；pure OrderEvaluation 不持临时vector引用、不写Game/RNG。结果应用/奖励及风险反馈保留原条件；不要把已有 early return 都改为统一尾部 advance。若需要定义任务1C结果分类在本组后做独立修复 commit。再梳理重复首次credit管理，只统一确实相同的逻辑，不把 ward/surgery/普通用药的资格混为一谈。
- [ ] 每移一组本机完整 trace/现有tests/三矩阵，除已批准1C文本全等；commits refactor(engine): split clinical command routes; isolate order classification and assessment; separate outcome from treatment credit。

## Task 7: 选项资格共享、稳定阻断码（action/options owner）
Files options.rs, action.rs, clinical/eligibility.rs。Game::action_options(p:&Patient,kind:&str)->ActionOptions，从单一 per-kind projection 取原 rows/order/display 和 BlockReason；Game::options 同用；提交时实时校验 offered IDs，不信任 UI 禁用。纯 RequirementCode enum 对应所有实际 missing text（先列举当前规则，例如 diagnosis, interview, required_exam, initial_monitor, ward_consult）按相同顺序产生 missingCodes additive，在 treatment/reassessment/wardPlan 原 missing 文本旁；保持已有 drugBlockReason。
- [ ] 对每类选项/hints on/off, easy..hell, skills, status与 stale selection，options[kind] ID列表与提交资格一致，未提供的正确诊断拒绝，duplicate alias拒绝，stage gate不能绕过；原顺序/提示/文本不变，新 codes 与实际 missing 每项一一对应且语言无关，提示关闭不泄露正确答案。
- [ ] 移出 per-kind options 与 shared choice seed（保持现行hash和排序），校验复用、可过滤且无不安全缓存。前端导航从中文文案匹配更换为稳定码由 Web owner 独立做，旧文本保留。
- [ ] full matrix+real browser dialogs/hint/tut；Golden 只允许确切新增字段，原字段值相同。Commit refactor(engine): unify choice eligibility and stable block reasons。

## Task 8: 全局药物资料 vs 局部处方语境（catalog/Web owner）
Files catalog.rs, options.rs; Web owner adapters。pub(crate) fn prescribing_entry(dept:&str,id:&str)->Option<&'static V> 使用病例科室 catalog（精神科特判）；global_drug_entry(id:&str)->Option<&'static V> 现有 precedence psychiatry -> general -> specialties/ canonical IDs。历史 settled/final/ward options可新增局部处方 label 投影，若现有rows已足够则复用。无数据重写。
- [ ] neuro_seizure_01 haloperidol 局部“氟哌啶醇注射液”，global“氟哌啶醇注射液/片”；开立和复盘保留局部语境，图鉴全局。全库 1显示名、80说明、2分类差异保留有意 scope；epoetin alias唯一性和 unknown ID fallback 现状不变。
- [ ] 纯 query extraction 与批准的显示修复分开；无需把所有catalog显示名统一。未变病例/治疗分数/币。Commit refactor(catalog): distinguish local and global medication metadata。

## Task 9: 科室清单、build fail-fast、发布基线（目录 owner）
Files database/departments.txt, engine/build.rs, tools/validate_specialties.py, tests/catalog-validation.py, tests/fixtures/catalog-release-baseline.json。manifest 固定现行顺序 psychiatry,cardiology,nephrology,neurology,neurosurgery,endocrinology,gastroenterology,oncology,immunology,pulmonology,ent,dermatology,general_internal,general_surgery,hematology,hepatobiliary。build.rs 读取UTF8一ID一行，无重复/非法/缺失，必须psy并检查每科 cases/drugs/exams 3文件；SPECIALTIES 生成原元组型与顺序排除特殊psy；缺目录明确报dept/path不continue。Python validator 从同文件加载且检验 catalog dept set 与目录集合。
- [ ] Negative isolated tmp fixtures: 缺manifest/一科/任一文件、重复dept/无效slug/未声明目录、重复case id、missing/duplicate index、旧slot重复/缺失；明确阶段错误。append 一个完整合法新病例+null old slot 的合成fixture 通用schema通过、固定 release baseline mismatch；不能继续用+50卡每次扩库。真实1082/16科/220psy逐条深比、case-index稳定排序及全局药物 precedence 保持。
- [ ] 发布期 fixture 保存独立原始 per-dept 数量、ordered case-ID digest、legacy slots 0..1081；不要在candidate 自动态生成期望。拆 fixed 1082/每科+50 到 release checks 与旧迁移范围，不删有效 legacy_slots（显式常量）。原 validator 默认仍保证当前release，允许单独 schema-only mode，现有CI引用/可用性保持。build.rs 单清单无新增依赖，避免目录遍历造成顺序变化。
- [ ] local build、data/lab/深比、模拟检查数据工具在隔离副本生成字节一致。Commit refactor(catalog): single department manifest and release baseline。

## Task 10: 显式路线 schema（目录 owner）
Files tools/validate_specialties.py + tests/catalog-validation.py。
Interfaces COMMON_REQUIRED 35固定共通字段（附录）；NON_PSY_REQUIRED: medicationNote,medicationSelectionMode,requiresMedicationReview；psy可选字段按原真实结构。carePlan: authored choice ID 唯一、正确项数量/shape按现有规则且注明例外（先审全库）；wardPlan 和 reassessment requiredExamIds 合法、options IDs unique，group/duration/points有效；surgeryPlan correct/decoy IDs唯一存在；exactly one correctDiagnosisId；药物正向/风险不交叠，regimen唯一/ID可引用；devices/dept/exams/case-index refs；formalChart虚构标记和结果覆盖。psychiatry exams 结构单独处理，不强套其它specialty。字段类型与范围遵循现有游戏数据，不引医学规则。
- [ ] 每条规则建立最小变异 fixture：duplicate JSON key、缺字段、错诊多正确、bad ref、无/多正确carePlan（排除经验证例外）、重复regimen/正负overlap、缺requiredExam、错ward group/duration、bad surgery、检查覆盖重复/遗漏，一条失败须报 dept/case/key。正确append病例 schema可过。先逐条audit1082真实数据，发现真实意图差异则保留并记录，不批改数据。
- [ ] 分离 release 数量（现非psy66,486不同于lab-guide82,707）和 schema；当前病例JSON 字节无改，全打包顺序全等；运行独立 validators/data tests。Commit refactor(catalog): explicit game-route schema validation。

## Task 11: Performance、构建与最终本地验收（build/options/Web/test owners）
- [ ] 同一主机工具链、3预热20独立样本，分别记录 fixed21 psy easy endless2 n0/n15/n17、完整collection/static view 的 reply/save/options/线性内存容量、median/p95 和呼叫数量，保留原始日志。评估第15次 options288820B / 回复332947B，历史非active224081B。比较旧/新同输出；不是网络、泄漏或真实移动设备结论。图鉴索引/单次分组/lazy detail由 Web owner 测同一输入。
- [ ] 在隔离 checkout/target 各重建2次，使用原 engine/build.py，same-toolchain JS/raw SHA自身重复一致；不同工具链不硬比字节，本机 rustc1.99.1 不冒称 CI1.100.1。保留 release-only --compress-relocations、原ABI和静态file://；cargo build --offline --locked --lib --target wasm32-unknown-unknown --manifest-path engine/Cargo.toml 检debug；已有本机WABT时 python3 tests/wasm-compat.py 必须真实执行 canonical/padded对照及实包disable-reference-types。缺工具报告阻塞，不未经授权安装，不触发CI。
- [ ] 仅测得有意义收益才做单独回包/查询性能改动：Task7 per-kind validation 不克隆所有检查/历史options；若要压缩回包必须同Web owner明确投影契约、历史还原值一致，hint/技能/病例/班次变动不缓存错误，保持完整复盘。size delta>5%或p95>10%连续两次同向需解释，非外部硬SLA；无法证明收益停在benchmark。
- [ ] 实际全回归：Rust baseline285+new、数据、语法、15 active Node、旧版51、9现役真实浏览器及旧版原保护。运行 node tests/treatment-routes.cjs --expect-fixed --json <evidence>/routes.json, ordinary-feedback-matrix.cjs <evidence>/ordinary.json, alternate-feedback-matrix.cjs <evidence>/alternate.json；断言4,328/136/9,472+7,566/2,164/82,707，并比较三份明细除产物hash外逐字段不漂移；测试覆写仅批准的 bug path。8班 Hard psychiatry真实本地部署及固定历史双危重轨迹；不能把 synthetic当自然班，不能声称任何组合可救。
- [ ] 独立review全branch；主代理同步连续审计记录；所有改动使用精确路径commit；用户明确本轮无CI，不推送。

## 完整原 Codex 报告逐项映射
| 原报告 | 当前状态和实施 |
|---|---|
| §1/2 合并先后、技术栈 | #29/#30已合并，当前d1df47b；渐进式B非全重写。 |
| §3 P1 临床提示失败写入 | Web owner: 已提交 vs pending设置、旧失败不能覆盖新成功、异常持久化/跨标签/重试，engine Task0保护。 |
| §3 P1 收据补床 | Task1A实证，明确动作净变化；保留评分公式和补床。 |
| §3 P2 early handoff reload | Task1B实证；正常PR30跨班保留。 |
| §3 P2 no_drug+风险 | Task1C/6实证，仅解释一致不变玩法。 |
| §3 缩放重复/未读 | Web owner独立确认/TDD，设置键不删。 |
| §3 局部/全局药名 | Task8，作用域/复盘/图鉴明确，有意差异保留。 |
| §4.1 WASM transaction | Task0,11；clone/apply/persist先于replace保留。 |
| §4.2 lib action/clinical/shift/医嘱/HUD | Task2–7 分责; Web owner拆HUD队列、病历、事件、滚动、焦点、教程。 |
| §4.3 同刻/返床/加班/新危重/重复清理 | Task3–5，PR30更新已有倒计时/继承/同刻行为，不重复倒退。 |
| §4.4 资格/计分/复发/一次奖励 | Task1C/6/7；既有82/7精神科例外锁定具体ID，评分/风险/经济不变。 |
| §4.5 中文导航匹配/回包/图鉴 | Task7 stable codes + Web adapter；Task11实测后选择，同Web图鉴map/group/detail；保证历史投影。 |
| §4.6 构建来源/schema/病例排序 | Task9/10单清单，fail-fast，schema与当前release基线分离，打包后深比。 |
| §4.6 固定版本/重建比对/lab-guide | 已由PR30后完成：现有CI固定 Rust1.100.1、rebuild diff、lab-guide、debug/compat；本轮本地保留不重做。 |
| §4.6 现役/legacy耦合、测试重复、诊断输出 | 测试owner分独立现役依赖锁/工厂/诊断；旧版保留、单测试独立乱序运行；实际WASM、真实browser.js、DOM三层；只本地运行，不触发CI，测试路径变更则更新现有引用。 |
| §4.6 assetsignore/docs | Web/release owner核对发布清单，docs排除若符合既有声明与实验证据，只改发布名单并验证本地离线；此任务不公开或访问未经授权内容。 |
| §5/6 实施顺序/证据边界 | 所有任务小提交/本机验证，285 Rust、4,328+17,038独立证明；真实班次压力不冒称任意可解。 |

## Appendix: explicit common fields from pinned source (35)
ageRange, baseCaseId, canBecomeCritical, chartType, chiefComplaint, complexityProgression, correctDeviceIds, correctDiagnosisId, correctDrugIds, critical, decoyDrugIds, department, deteriorationInterval, deteriorationStep, diagnosisOptions, effectiveDrugIds, exams, faceProgression, formalChart, handoffTip, id, initialComplexity, initialFace, initialLabel, interview, labelProgression, medicalRecord, needsAdmission, patientStatement, physicalExam, referenceUrls, secondaryDrugIds, sex, sourceNote, title

Self-review: 每项报告对应owner/task，规则选择与已复现bug隔离；每步接口/测试/提交有明确门槛；negative controls、scheduling边界、显式数据校验、新增理由码、同环境构建/性能全覆盖。代码、CI与用户文件均未改变。
