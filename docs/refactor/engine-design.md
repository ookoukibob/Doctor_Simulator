# Doctor Simulator Web · 引擎 / WASM / 病例目录重构设计（独立草案）

> 基线设计/评估归档。这里保留评审时的合同、方案、任务和验收条目；实际阶段进度请看 [重构入口](README.md)，实测记录见 [持续审计日志](../continuous-audit-log.md)。
基线 `d1df47b9eb2f9f78a28f43cb15d1e35710d5a0dd`，本机只读。原 Codex 评估 `Clinic-in-Session-PR29-47e38d8-重构评估.md` 全文 161 行已阅读。本设计是总设计的引擎子部分，交主代理合并并确认后才实现。

## Approach / 不重写的原因
- A 只修复缺陷：可以交付，但下次新增服务仍会同时修改动作、时间、排床、交班、读档及评分。
- **B 保持 Rust Game/WASM + 静态 JS + 离线入口，逐转换提取**：先用真实产物固定轨迹，按职责拆开状态转换、服务截止与排队、临床判定/提交、投影、目录验证。独立复审。推荐。
- C 改为完整类型重写、事件溯源、全量新引擎、前端框架或后端网络服务：证据没有支持平台不足；会扩大行为与存档变化，不采用。

## 目标 / 不改
- 保留引擎唯一已提交事实源；浏览器事务 clone -> apply -> serialize -> persist -> replace -> response 不动顺序。reject/save fail 不改变已确认 Game、已存档原文、时间、评分、奖励、通知。不要误把随机源回滚写进保证：随机 import 不属于存档，目前失败可消耗随机字节。保护观察到的随机调用次序/数目。
- 保留 action/WASM exports+imports、save 和 view JSON 键/类型/省略规则、病例 ID 及索引、科序、选项随机稳定排序、提示显示、动作耗时、各难度数值、评分公式/经济和首次信用。新增稳定原因码可加字段，但不能替代既有文案/字段；先冻结契约。无需新旧存档兼容工程，**同版本写出/读回必须一致**。
- 用户不需要 CI：只本地构建和回归，禁止远端推送/运行/等待 CI；保留现有 CI 文件；若测试入口改变仅同步原有脚本引用，不能删除保护。
- 禁止把病例游戏规则当临床推荐，也不改病例数据/真实医药内容。明确已证实的行为缺陷分开写红测试和独立修复；规则口径冲突由主代理明确决策，不隐式改玩法。
- 不将逐分钟推进改成跳时；不把续诊与抢救加班、处方信用与病情改善、不同服务候床合并成单一状态。保持 PR30 的**满床仍延续已有危重倒计时**。

## 报告与当前基线差异
- 当前 `lib.rs:533–717` 仍混合设置、班次、患者资格、选项校验、治疗调度；`clinical.rs` 2655 行，`shift.rs` 2941 行（含测试）；按转换拆，不以 LOC 为目标。
- PR30 已加入 `current_shift_diagnosis/prior_shift_correct_diagnosis`、`shift_wrong_surgeries`、`critical_handoff`、`return_queue_due`、术前准备及跨班时长；`shift::process_events` 已实现交班优先/同刻报告合并/先返床再到诊、明确自然日夜班换班偏移。原评估 4.3 中“普通及检查候床暂停病情”已过时：当前 `advance_elapsed_minutes` 暂停新进展但 **已有危重仍 tick_countdown**；转介候床/术前保留完整病情进展；术中暂停。新测试 285 Rust（上游记录）优先保护，而不是重新移植 #29。
- 已经修复的工程项：`.github/workflows/ci.yml` 固定 Rust 1.100.1 target，校验 lab-guide、重建且逐字节 diff engine.js；`tests/wasm/wasm-compat.py` canonical/padded 正反对照并关闭 reference-types 校验；`build.py` 仅 release strip 链接 --compress-relocations，debug 构建保留 DWARF。不要重做或移除，更不要把手写修补 JS 当构建方法。
- 仍存在：收据/最后快照、提前结束的检查状态往返、混合 no_drug 账本解释、局部药物显示名来源。原审查 probe 在当前实包原样重跑（`codex-probe.cjs/log`）；临床提示、缩放、未读属 Web 组负责。
- 数据生成仍 `engine/build.rs` 硬编码 15 科并遇缺目录 continue；`catalog.rs` 精神科单独加载且 CASE_CATALOG 运行时做 1082 legacy slots 约束；`tools/validate_specialties.py` 其它科以精神科字段交集推断 schema、强制每科原病例+50。临床数据和展示顺序基线须保持；变更合法性规则与固定发布基线拆分。
- 既有 PR29/30 的测试结果只证明指定场景；正常同科 next 与重开、换科路径保持独立；精神科历史 82 无正确诊断转介、7 无设备转介、no_drug+风险可计治疗、纯等待零星、强制双危重补时，均非待“清理”的规则错误。

## 当前确证（本机日志）
1. 固定随机字节 21，精神科普通第1班，i=0 开 tsh 到期496，立即finish(480)：handoff/examining/[]/false；restore原文后 handoff/waiting/[]/true。产品保持允许提前离岗取消未完成检查；建议终态定义为 handoff, waiting, exam_returning=false（取消不是回报），清空 return_queue_due/未完成批次标记；既有已完成检查、评分原样，正常跨班不动；须单独批准/TDD。若要求禁止提前离岗另做规则变更。
2. 同一实例后开启精神科简单第1班，8 次 smart wait 到950，普通候诊1，discharge i0 -> op-01补入 i9：rating 59->48、score 847->782，receipt 50/784（-9/-63），最终(-11/-65)。建议收据代表玩家动作（最终快照）。修补 current-action receipt 的 ratingAfter, scoreAfter, net, loadDelta/adjustment 一致；通知同口径，不动评分公式、即时补床、金币结算、通知 ID/顺序。行动前分母和 multiplier 仍用既有算法，若 overtime 同刻封班的独立调整要单列，而不能全归患者治疗分。测试单患者、普通候诊、检查返、转介返、加班末床、重复出院替换旧信用。
3. 固定种子 0x66656564 第8次肿瘤科 normal onset `onc_rectal_01` 患者1：no_drug 单独45/45 +29币；loperamide 单独0/45 +0；混合35/45 +26币、harmful=1、正确治疗一次、反馈暂不开药而账本有效用药+9/多余-3。保持匹配/币数/积分不变；先将 matched route 的分类（无药处置而非药物）与展示关联，只统一账本理由；其他 no_drug 混选与错诊的 +5、无奖励等现有金额保持。改变互斥/完备性规则另行决定。
4. `neuro_seizure_01` 局部 haloperidol “氟哌啶醇注射液”，全局“氟哌啶醇注射液/片”。建议 API 明确 `prescribing_entry(department,id)` 与 `global_drug_entry(id)` 来源；实际医嘱/复盘按原处方所属科，图鉴/通用条目按全局；保留 80 说明/2 分类的语境差异，不改数据内容/ID/分数。这个展示修复需要 Web 组协作而非把所有表重命名。
5. 原样病例深比较 16 科 1082 全等（精神科220）；实包 JS 2219311 B SHA256 37d6d776e77d7c4f09a7cc35350809c3d274c05447a8f0d67d98bb0f5b74b015，raw 20373578 B SHA256 182c1822fe54694465495b18229f7f70657a1698bad8363af87880089c04737b。初始 view 5696513 B、线性内存20,643,840 ->94,044,160 B。Easy 精神科 endless第2班第15次等待（1875，18病历）回包332947B，options288820B，非active选项224081B。交班第17次350708B, options304705B；起始 65027B, options48871B。容量/字节不是内存泄漏或网络时间。

## 文件职责 / 调用拓扑
```
browser.js (host storage/imports) <=> web.rs (唯一事务, ABI: input/restore/action)
                                         |
                                         v
lib.rs: Game/Patient/Stats + public apply/load wrappers
       -> action.rs : 命令解析/已确认设置、班次意图、患者前置/ID校验
          -> clinical.rs: 临床命令小分派 (即时/耗时/离床/结算保持)
              -> clinical/services.rs : leave_for_service + 各 exam/referral/ward/surgery 结算
              -> clinical/orders.rs   : 纯医嘱匹配/风险/缺失，应用判定、反馈/奖励
                    -> regimens.rs  (可评分/主方案有区别)
              -> clinical/assessment.rs : 完整性纯算式、读取/写收据与出院结算
              -> doctor.rs: ledger/reward/energy 独立层
          -> shift.rs : 唯一逐分钟 timeline 与班次生命周期编排
              -> shift/patient_transition.rs : 新危重窗口、终止清理/一次死亡记账
              -> shift/services.rs : 纯已排服务截止、稳定排序/等待 horizon
              -> shift/placement.rs : 空床/返床资格/队列顺序
              -> clinical service settlers (同一方向事件，不回递归推进时钟)
              -> shift/rating.rs : raw/current/score/stars 分层
       -> options.rs: 界面投影（不写 Game）+ action eligibility shared
              -> catalog.rs: 只读目录/稳定 case slots、全局/局部查询
              -> regimens.rs / clinical prerequisites
engine/build.rs, tools/validate_specialties.py <- database/departments.txt
```
文件拆分用渐进移动（Rust 子模块 private 默认不扩大 crate 外 API；必要时 `pub(super)` 对父，`pub(crate)` 跨兄弟；保持原函数签名）。首阶段不要迁移所有 `Patient` 字段；serde 字段顺序和存档格式仍由 lib.rs 定义，抽内部 typed enum/result 来表达分类/原因，不改字段类型。后续新文件若跨兄弟共享 helper，用父级私有接口或有限可见性而不是循环 import。services 是两种职责：shift 只枚举/排程，clinical 只有完成/离床动作，不拥有推进时间。

## 必须固定的事务和时序不变量
- 至界限先完成该分钟对全部病人的进展、五分钟工作/恢复单位、夜班疲劳；死亡/失败优先业务事件，不触发未来预约；然后 Handoff -> all due EXAM/REFERRAL with original due & stable insertion -> expired-return bed assignment -> other events; 同刻顺序不能换 HashMap/不稳定排序；同一个报告过期只实际时钟处理，不倒退；报告进队优先于普通候诊，队列原床型/回退现规则。
- 八种关键边：已死无报告、同刻多个返回、满床危重、转介候床/普通候床差异、门诊/病房原类型、抢救60分钟封顶仍可续诊、交班跨日/同科 vs 重开/跨科、失败时取消准备且终止一次。所有分钟护理/恢复余数、固定时间与智能等待及概率触发不动；一次 action 与切成多次不保证随机等价。
- 新危重 episode 初始化单次 reset rescue_used/minutes；进展、返院、错误手术仅“已稳定且零倒计时”才开新窗口。常规+10、Hell特例+20、强制复核双人+25（总额），第三人/无替代资格/错处置不加额。误诊、改诊、历史/当前班 credit、复发和首次治疗得分分别断言。
- 无查体普通给药保持已支持的502；580无普通路线/留观路线不能越过门槛；不把可选提示与计分方案混用。full catalog 和提示技能随机种子、既有展示内容/次序均需对比。
- 同级 `Game::apply` 可在内部产生错误后的部分改动，但 WASM 事务保证不提交；重构不误将内部 direct apply 当作已提交 API。 rejected save 的旧 UI 回滚由 Web 独立测试。
- 约束测试只用于测试/调试，不能在 release 增加全量状态断言或从生产规则生成全部预期。

## Golden / 性能 / 兼容验收
- 在基线复制已发布实包到隔离证据目录，只读输入；固定随机流，每个测试独立实例，捕获每步 action、reply、persisted JSON、restore+view、错误及持久化调用数、随机导入次数/总字节，保留数组顺序、通知文本、time/countdown、report、stats、coins、doctor entries、options ID/order/hint/display 等。比较 JSON 对象可忽略键顺序但不能删除未知差异，数字应精确（原状浮点也可直接比较）。基线明确缺陷的三个轨迹按专门 TDD allow-list 变更，其余一字段差异即失败。无容忍“大致一样”。
- 本地门：Rust baseline285/285 + 新增；4,328 用药路径（1082×4，502普通×4均45，580替代×4均完成、0死/异常）；136/136 时序；9,472普通+7,566替代治疗反馈详细逐项 + 2,164/2,164 structured feedback + 82,707 检查报告。三个 .details.json 比较除产物 SHA 外逐字段一致（如有批准的 bug diff 必须列完整 JSON path 与新旧值及专门测试）。保留 11 个 Easy synthetic 病例、82/7 exception 原覆盖，不冒充自然班次。
- 真实自然任务另跑 Hard 精神科 8班/双危重历史压力场景、跨科跨班与换科、移动/桌面 file:// 浏览器。定种重放关注 terminal/rating/reward/事件时序，而不是仅总分。已有浏览器测试独立于 Node。
- 工具链：本机 rustc 1.99.1，Node26.15.1；现有 CI 固定1.100.1，本轮不触发远端。检查本机锁定目标已有工具链（无授权安装不得安装）。同一个本机工具链对基线和候选各做 *两个互相独立* 输出目录 release 重建；同环境 JS+raw hash 必须自身重复一致，跨编译器不要求等字节；不宣称本机1.99.1等价 CI1.100.1。release 每次使用 `engine/build.py`，在隔离 checkout/target，保留 --compress-relocations，绝不全 profile 链接参数，不编辑生成 Base64。debug 照原命令构建；离线 `python3 tests/wasm/wasm-compat.py` 已有 wabt 时真跑（canonical 通过/padded关闭 reference-types失败/实际产物通过）；ABI import/export/type 不变。若工具缺失标记未验证，绝不冒称全绿。
- 性能先比较同一主机、同一工具链、同样 seed/场景、同运行条件；预热3轮，独立20次，样本中位和p95、回复/存档/options字节、WASM导入调用数，记录工具链、hash、样本和负载。未优化前 JSON结构相同所以回复体积精确不增；bundle以当前实包2.22MB为观察基线，重构候选同工具链若 raw/packed 增 >5% 或 p95 >10% 且重复两次同方向，则暂停定位，非硬件无关SLA。只在本地可复现、同样输出确有收益才进行轻量资格查询、共享静态检查描述或 lazy history；不删除历史 options，不用 cache 掩盖 hints/技能/班次/病例变化，不扩大医疗数据。
