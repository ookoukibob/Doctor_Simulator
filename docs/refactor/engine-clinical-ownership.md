# 引擎 C2：临床命令、纯判定与账本的职责

C1 的 `action` 命令解析、`clinical/eligibility` 稳定阻断码及选项检查是外部契约，不由 C2 改写。C2 以精确 C1 源码 `005532a` 及对应真实包 `b218bec` 为行为基线。

```text
Game::apply — action.rs（参数、索引、现役选项检查）
        │
        ▼
Game::clinical — clinical.rs（路由、恰好一次普通工作推进）
        ├── eligibility.rs（只读前置条件、missingCodes）
        ├── diagnosis.rs（访谈、查体、诊断、普通会诊）
        ├── orders.rs（普通药械）
        │    ├─ assess_orders（只读匹配、风险、计分与奖励类型）
        │    └─ apply_order_assessment（写入处置结果、患者状态、反馈）
        ├── services.rs（开具检查/转介；到期处理）
        ├── ward.rs（留观监护/会诊/复评与后续处置）
        ├── surgery.rs（开具手术、术前耗时与到期结果）
        └── disposition.rs / discharge.rs（入院、转科、出院、最终收据）

共享临床政策：
  assessment.rs（临床分、完整性与报告）
  feedback.rs（结果/纠正/安全提示，与游戏标签区分）
  rescue.rs（提交前资格、原 10/20/25 分钟补时资格、只一次发放）
  rewards.rs（首次治疗信用、临床奖励门控、连击、无支持处置罚单）
        │
        ▼
Doctor（doctor.rs 保存模型）
  doctor/activity.rs（活动/疲劳、压力、注意力、时间与收入倍率）
  doctor/ledger.rs（记账、金币余额和已定义的结诊/处置奖罚）

T2 shift/timeline.rs：按既定时界调用到期服务；临床不创建第二套时钟。
```

## 接口和不变量

- `Game::clinical(i, kind, choices)` 仍返回原有 `Result<(), String>`；内部 `ClinicalEffect::Immediate` 表示不再由路由推进，`Advance(minutes)` 表示正好一次原普通工作推进。诊断专用 `Activity`、术前耗时保留在各自处理器；检查、转介、留观开具，以及原无时间纠正操作不多走一分钟。
- `assess_orders(&Patient)` 不改患者、金币、统计或时钟。未提交齐全部必要模块为 `Waiting`，提交齐后判定 `MonitoringOnly` / `Complete` / `Partial` / `Incorrect`。匹配仍按既有惩罚值后取最长方案，用 `regimens::scored_plans`，不是只看单个推荐药物或只看主选。
- 既有病床监护只有新增多余项才重新收费，转介前保留原 25 分阶段（或已保留首信用）；很早开药、缺必要模块、错误医嘱与处置完成仍各自对应原状态/时钟/反馈。
- score 公式由 `assessment` 同一计算；已取得第一次治疗信用时保留原分数与错误诊断标志，重复抢救不再重复奖分。B4 `TreatmentReward::matched_kind` 依据实际匹配的暂不开药方案选择账本文案，其数值继续沿用已获批准规则；风险药物混入不会被称为有效用药。
- `doctor/activity` 与 `doctor/ledger` 分开组织同一个 serde Doctor 状态。数据库结构、保存字段、倍率、上下限、金币零下截断、士气小数余量和事件次序均不变。
- 仍由 T1 病人转换和 T2 时间线/床位模块决定临床服务到期、回床候诊、满床继续危重倒计时、手术暂停与复发。出院收据包含动作结束后的同刻补床/评分刷新（P1），历史快照读取不虚构未完成服务（P2）。

## 回归证据

`tests/wasm/engine-action-eligibility.cjs --exact`（223 步、55 控制、48 拒绝）、`tests/wasm/engine-treatment-characterization.cjs`（129 步、13 个实际 WASM 情景）和 `tests/wasm/engine-critical-transitions.cjs`（171 步、25 个实包情景）使用真实完整回复、存档、各步 RNG 调用的完整哈希而非重写业务判定。523 步从 C1 起逐批精确比对；还需全量实际病例路线、原反馈矩阵和发行兼容检查。实际验收结果见 [持续审计日志](../continuous-audit-log.md)，最终统一包由整合者在本机重新构建。
