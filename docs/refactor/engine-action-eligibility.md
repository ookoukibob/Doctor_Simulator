# C1 · Action/Eligibility contract (stable IDs)
基线源码 ab319e016a3a997f1cc6e36917f8a7fd2c8f0d0b；正式基线实包来自只改 engine.js 的5d2d89094a0b927741984c3428641d43cca78bf8（已验证同源码/WABT），JS SHA256 517fc84b462b1027e66ad433888f7fa38e99a49045fde7ab1ce6664ac3bd8b1e，raw WASM SHA256 9ec40ced5b9f0fefc1ed53fdd8d459e75b42f39548377f02c6e1356b45faa7d8。自有worktree refactor/phase4-engine-eligibility，没触碰用户main/集成树，不触发CI或push。

## 模块职责
| Before | After |
|---|---|
| lib.rs 733行：Game/Patient/Stats、load validation、所有命令分派及患者/选项资格 | lib.rs 539行模型与共享/存档，action.rs 185行 session/update/Start/Next/Finish/patient command; 当前危重期限先结算、成功/错误时机不变 |
| clinical.rs 2674行：资格查询与各治疗/评分效果一起 | clinical.rs 2533行保留所有处置、奖励和计分；clinical/eligibility.rs 320行，纯患者 action gate、稳定 requirement/block codes、药物/复评/留观/返床/跨班资格 |
| options.rs 386行：完整JSON projection；apply反序列化字符串 reason 与无关路线元数据 | options.rs 483行（新增 OrderKind有限类、OrderProjection typed rows, typed drug blocker；同一个构造器产生 view 与提交校验ID，仅提交不再构造 care/referral/reassessment/ward附加投影） |

## 公共 JSON 只新增字段
所有 p.options.treatment、已存在 p.options.reassessment 和 p.options.wardPlan 段在原 ordered missing 文本旁增加 ordered missingCodes: Vec<string>。一一对应、码与文字由同一个 predicate 产生；无该段不虚构段，fallback复评保持missing=[]/missingCodes=[]。现有 drugBlockReason 内容保持。不得从 code 推导实际可开立的任何特权，提交仍需当前患者 gate 与真实 offered rows。

| Code | 原文/谓词 |
|---|---|
| diagnosis_required | 开具诊断（普通用药尚未确诊） |
| correct_diagnosis_required | 确认正确诊断（复核药物）／确认首诊诊断（复评和留观） |
| informant_interview_required | 知情人访谈／完成知情人访谈 |
| initial_treatment_stability_required | 完成首诊治疗并稳定病情 |
| admission_required | 收治入院 |
| initial_monitoring_required | 完成首诊监护 |
| reassessment_exam_required | 原case.examPrompt动态文本，否则等待复评检查回报；多个required exam只生成一条缺失码 |
| ward_renal_report_required | 等待肾功能回报 |
| ward_abg_report_required | 等待血气分析回报 |
| ward_other_report_required | 等待其他留观检查回报 |
药物阻断原枚举8项: inactive,surgery,ward_in_progress,ward_plan,completed,no_route,prerequisites,no_options。内部 PatientActionBlock 另有 Referring, Examining, AwayOrSurgery, WardInProgress, RescueWindowClosed, NewServiceRestricted typed reason + 原错误文案（这些不是新公开字段）；提交门槛不由UI自行推断。ActionKind typed only 五个有通用 offeredID 验证的普通命令（Diagnosis/Drug/Device/Exam/Surgery）；其它 care/reassess/ward/consult保留特定 handler，包括成功罚单和纠正提示。原一次动作触发随机/时钟、物品ID归一/重复校验、候选顺序、当前场景状态、医生金币/统计、persist→replace、错误文案不改。

## Web 接入 W/U 后续注意
使用 missingCodes.includes 对应旧中文语义，保留原 missing 作为实际文案（注意动态 examPrompt）。药物 review 的 diagnosis_required 或 correct_diagnosis_required 都能指向诊断，informant_interview_required 指向访谈；Ward initial_monitoring_required 指向器械，admission_required 指向收治；复评日常门槛按code不按文案。无代码时不应泄露正确答案，本重构未改变任何 hint/shuffle/诊断显示，非active历史选项照常展示但提交优先状态gate。不要把药库全局名覆盖处方/历史名，本次 D1/Catalog/local metadata完全未改。

候选正式JS SHA256 a561310d5bb4fdb3e21a5a162ec678c4332c03ce9e9a380566d75c31851ad8a9；raw WASM SHA256 6e36b56c8a6c0e7beac6cfd0838de50897c33a3084d865d964aefe57199169d5。

## 初验与行为边界
- 先在精确源码之原生和正式包中观察 RED：两项新 native 测试因 missingCodes 为 Null 失败；真实 WASM 测试因原字段未定义失败，而既有 missing 文字正确。
- Native GREEN 两项，完整 Rust 299/299；同一源码正式候选实包 55 个控制、48 个明确拒绝（存档、写入次数、已确认视图、随机流均不变），223 条旧回复/存档/RNG 记录除已逐项验证的三处 additive missingCodes 外，与正式基线 JSON 完全一致。拒绝、补救反馈、合法罚分、零时 noop 各自保持。
- B4 的五路真实账本回归通过，包含错诊混合 no_drug 的分数和 +5 处置说明，不改变治疗规则、金额、风险或可选方案。
- 本机正式 release 构建及 WABT reference-types-off 正反对照和真实产物均过。完整4,328路线、136时序、17,038反馈矩阵正在串行补验，非本节已通过声明；最终审计另补证据。
- 单独提交源码/测试和本机生成包，整合分支应从源码合并后统一重建。只本地验证，无远端推送或CI。

## 全量本机补验（完成）
使用5d2d890正式基线独立 archive 与本候选实包分别实际运行三项矩阵，均退出0。逐字段比较三份 JSON，除 WASM SHA256 外完全相同；四难度×1,082=4,328条治疗路径，每难度502普通45分、580替代完整结诊，0死亡/意外；136时序场景通过；9,472普通＋7,566替代=17,038项治疗反馈0失败。另2,164/2,164结构化反馈、82,707拟真检查报告、Engine contracts、Critical transitions (25情景171条)、Timing WASM、Rescue extension均通过；B4五条账本回归再确认。没修改计分、时钟、通知、临床内容或选项业务规则。验证是当前本地子任务产物，不代表整合分支或全体自然班任意策略；整合方需统一生成后重跑。未运行远端CI。
