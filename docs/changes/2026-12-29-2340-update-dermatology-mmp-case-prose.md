# 更新皮肤科黏膜类天疱疮病历文案并留存首批复核台账（2026-12-29 23:40）

## 1. 修改目标
- 接续 Web 端剩余 684 例虚构游戏病历文案修订工作，按交接规范完成首批小批量复核、两阶段独立匿名盲审、独立来源复核与验证，并将全部通过门槛的病例写入 Web 生产数据与重建引擎。

## 2. 修改原因
- 原始 `add_dermatology_mucous_pemphigoid`（索引 1596）的自述、病历正文及全部 5 项推荐检查回报均直接包含正确诊断名称（“黏膜类天疱疮”）且 5 项回报为相同模板句，无法支撑独立临床判读。
- 在本批重点审查的候选中，仅 `add_dermatology_mucous_pemphigoid` 同时满足临床表型、直接免疫荧光（DIF）关键依据与冻结住院系统抗炎/补液路线（`methylpred_iv` + `ns_iv`）自洽；其余审查候选（`add_immunology_sarcoid_rheum`、`add_immunology_anti_synthetase_fever` 及 `cardiology-05` 队列前 5 例 `1122`–`1126`）存在独立来源/病理或冻结计分依据冲突，按规则保持原文并单列记录。

## 3. 修改内容
- [database/departments/dermatology/cases.json](file:///home/krvy/Projects/Doctor_Simulator/database/departments/dermatology/cases.json)：仅更新 `add_dermatology_mucous_pemphigoid`（皮肤科数组索引 71、全库索引 1596）的 24 处许可既有病历文本字段（`title`、`initialLabel`、`labelProgression.0`、`chiefComplaint`、`medicalRecord`、`patientStatement`、`physicalExam`、`handoffTip`、`medicationNote`、`interview.text`、`formalChart` 内 9 处既有文本字段、`exams.0..4.result`），保留全部 `【虚构补充】` 前缀与 `fictionalFields`（13 项）；未改动 ID、索引、年龄/性别、生命体征、检查 ID/时长、诊断选项与答案、药物/器械配置、`needsAdmission`/`critical`/`canBecomeCritical`、`sourceNote`、`referenceUrls` 或任何运行元数据。
- [web/generated/engine.js](file:///home/krvy/Projects/Doctor_Simulator/web/generated/engine.js)：运行 `python3 engine/build.py` 重新编译嵌入最新病例数据的 WASM 引擎包（源码未改动）。
- 留证与台账均保存在 Git 忽略目录 `engine/target/web-cases-next-UoGwCMzp/`（含未改副本、下载的原始指南/药监 XML、独立来源复核报告、两阶段封存盲审记录、16 组修改前后 WASM 状态对照、全库测试日志与隔离浏览器截图）。

## 4. 影响范围
- 仅影响 `add_dermatology_mucous_pemphigoid` 一例病历的玩家可见文本与 `web/generated/engine.js` 内嵌数据；不改变任何规则、ABI、判分、存档结构、UI 或其他 2,031 例病历。
- 保留工作区原有 62 个已跟踪文件修改、12 个未跟踪文档及前序两例已写入病例（`add_endocrinology_ketosis_prone`、`add_oncology_breast_her2`），未改动 `docs/AGENT_CODE_MAP.md` 或任何历史变更记录。

## 5. 验证结果
- **来源与盲审门禁**：
  - 独立来源复核员核验已下载 EADV S3 Part I/II（`PMC8457055`、`PMC8518905`）与 DailyMed Solu-Medrol 说明书，裁定 `add_dermatology_mucous_pemphigoid` 为 `PASS_WITH_NOTE`（备注 FDA 标签未明列 MMP 及皮肤科药库不含系统非激素免疫抑制剂的教学简化边界），裁定 `add_immunology_sarcoid_rheum` 为 `HOLD`（未写入）。
  - 独立两阶段匿名盲审（仅门诊默认 7 项病历字段 + 自述 + 访谈，封存初判后再发五项回报）：`add_dermatology_mucous_pemphigoid` 两阶段均唯一高置信命中原正确项、无未解冲突与泄题。
- **构建与包校验**：`CARGO_NET_OFFLINE=true python3 engine/build.py`（Rust 1.99.1）与 `python3 tools/verify-engine-bundle.py --bundle web/generated/engine.js` 通过（source SHA-256 `fdd463144f8da179c4f3f7ef4dfae523f3cb7b9fd65d6c5254d07a471c6ee6c2`，raw WASM `440e65d10382706066628d3e562361e58da79d0ff1b589344d872b74afdc2d26`）。
- **防泄题与 16 组 WASM 前后对照**：修改前 `red.log` 复现自述及 5 条回报含答案；修改后 `green.log` 为 `{"leaks":[]}`；16 组路线（4 难度 × 提示开关 × 直接答对/误诊更正）状态对照全部到 `improved`/`discharged`，仅 16 处预期题头文本变化，状态、时间、金币、得分零差异。
- **全库校验**：`python3 tools/validate-local.py data`、`auxiliary`、`syntax` 全部通过；`node tests/wasm/treatment-routes.cjs --expect-fixed`（2,032 × 4 = 8,128 路线，0 deaths / 0 unexpected）与 `node tests/wasm/device-equivalence.cjs`（184 same-route pairs 等）全部通过；`git diff --check` 通过。
- **隔离离线 Chromium 实操**：4 档（`normal`/`easy`/`hard` 1280×850，`hell` 390×844）全流程通过（`errors: 0, red: 0`），覆盖自述、查体、访谈、默认门诊页与入院页切换、五项回报、诊断、收治入院、住院用药（`methylpred_iv` + `ns_iv`）与出院结算，20 张截图留存于 `engine/target/web-cases-next-UoGwCMzp/web-xQ9Q29/`。
- **测试边界**：所有自动化与浏览器测试仅验证虚构游戏文案、可见性与软件逻辑一致性，不代表现实临床诊疗建议或玩家胜率推论；未复核其余未写入病例。

## 6. 当前状态
- 本地未提交、未暂存、未推送、未部署，未改动 Desktop。
- 750 例扩库进度更新为 **67 / 750**（原 64 例 Desktop 已合入 + 上轮 Web 写入 2 例 + 本批写入 1 例），剩余 **683 例**未写入。
- 下一批建议先从 `原作者阻断，独立确认未找到` 中继续按“冻结药物/检查/危重住院自洽度”筛查可独立起草的小批候选（优先检查皮肤科/耳鼻喉/风湿免疫等含专科检查且单药或联合药线可被原始指南支持的病例，如 `1593`、`1603`、`1471`、`1534` 等），并对配置硬冲突病例继续单列不强改。
