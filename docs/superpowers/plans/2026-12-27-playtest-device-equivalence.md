# Playtest device equivalence implementation plan

**Goal:** permit explicitly reviewed single-BP game device slots to accept the game catalog's BP-capable multiparameter monitor.
**Architecture:** optional per-case deviceAlternatives data, strict authored validation, shared Rust one-to-one match with canonical exact priority. Preserve actual selected IDs, original score/time/reward, unrelated cases and all combined requirements.
**Base:** 1efe34c0 (referral gate shared predicate); integration cherry-pick only this branch's subsequent source commit.
**Constraints:** exactly 46 approved singleton BP cases; exclude 5 dedicated measurement settings and all 14 combinations; no global aliases, new game effects, or real-life treatment claims.

- [x] Write and run actual old-WASM red contract for heat case; exercise all approved cases and difficulties, exact versus alternative, both choices, exclusion.
- [x] Add explicit field to reviewed rows only; validate references, uniqueness, required/decoy collision; retain stable indices and recompute affected release hashes.
- [x] Add shared match rule for orders, assessment, feedback, rescue, monitoring and ward readiness; one selected item can satisfy at most one slot, canonical first. Keep old exact branch behavior.
- [x] Test native and generated WASM, case route and feedback matrices, raw WASM compatibility/provenance. Document per-case decisions and actual results, keep bundle in separate commit.

## 审查清单（65 / 1082；46通过，19保留）

仅游戏规则。目录中 BP 与多参数监护均可提供 BP；并不声明真实医疗设备通用。保留非授权所有旧选择；病例硬/地狱和实际选项由 WASM 合约复核。首轮47条通过后复阅完整formalChart，明确体位性BP计划者（card_vasovagal_syncope_01）移出，最终46。家庭血压过去记录或体位性头晕症状本身不等于当前特殊采集要求。

| 病例ID | 游戏病例 | 路线 | 原必需器械 | 决定 | 既有游戏查体线索 | 依据 |
|---|---|---|---|---|---|---|
| `card_htn_01` | 血压升高头痛 | 常规 | `bp_monitor` | 允许 | BP 182/110 mmHg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `card_hfpef_02` | 上坡气促与傍晚轻度踝肿 | 常规 | `bp_monitor` | 允许 | BP 143/82 mmHg，空气下 SpO₂ 97%，BMI 31 kg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `card_hfimp_01` | 射血分数改善后请求停药 | 常规 | `bp_monitor` | 允许 | BP 115/72 mmHg，空气下 SpO₂ 98% | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `card_htn_enceph_01` | 血压骤升伴头痛与定向障碍 | 常规 | `monitor_multi,bp_monitor,infusion_pump` | 保留 | BP 222/126 mmHg（右臂复测 218/124），室内空气 Sp | 原方案同时要求BP与多参数，保留两独立槽。 |
| `card_pheochromocytoma_01` | 阵发头痛、心悸与大汗 | 常规 | `bp_monitor` | 允许 | BP 151/94 mmHg，SpO₂ 99% | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `card_primary_aldo_01` | 长期血压控制困难伴反复低钾 | 常规 | `bp_monitor` | 允许 | BP 158/96 mmHg，SpO₂ 98% | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `card_dissection_a_01` | 突发胸背痛伴双臂压差 | 常规 | `monitor_multi,bp_monitor,infusion_pump` | 保留 | BP 178/101（右）和 142/85（左）mmHg，SpO₂ 96% | 原方案同时要求BP与多参数，保留两独立槽。 |
| `card_dissection_b_01` | 持续胸背痛伴血压升高 | 常规 | `monitor_multi,bp_monitor,infusion_pump` | 保留 | BP 184/101（右）与 181/98（左）mmHg，SpO₂ 98% | 原方案同时要求BP与多参数，保留两独立槽。 |
| `card_vasovagal_syncope_01` | 抽血时短暂失去意识 | 常规 | `bp_monitor` | 保留 | BP 110/69 mmHg，SpO₂ 99% | formalChart明确体位性血压筛查，目录没有保证此特定采集方式。 |
| `derm_eczema_01` | 皮疹渗出瘙痒 | 常规 | `bp_monitor` | 允许 | BP 118/72 mmHg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `derm_urticaria_01` | 风团瘙痒 | 常规 | `bp_monitor,pulse_oximeter` | 保留 | BP 120/70 mmHg | 联合器械方案未经本轮批准，保留所有独立槽。 |
| `endo_hyperthyroid_01` | 心悸怕热消瘦 | 常规 | `bp_monitor` | 允许 | HR 108 次/分；手细颤；甲状腺可一度肿大。 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `endo_hypothyroid_01` | 乏力怕冷体重增加 | 常规 | `bp_monitor` | 允许 | BP 110/70 mmHg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_endocrinology_thy_graves` | 怕热消瘦伴弥漫性甲状腺肿 | 常规 | `bp_monitor` | 允许 | 血压127/70 mmHg，甲状腺弥漫肿大 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_endocrinology_ad_primary` | 乏力色素沉着与体位性低压 | 常规 | `bp_monitor` | 保留 | BP卧位102/66、站立84/57 mmHg，心率92次/分 | 已明确卧位与站立血压测量，保留专用槽。 |
| `ext_endocrinology_ad_gcwithdraw` | 长期激素骤停后低钠乏力 | 常规 | `bp_monitor` | 允许 | BP 96/60 mmHg，脉搏94次/分，室内空气血氧98% | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_endocrinology_aldo_hypokalemia` | 难治高压与自发低钾 | 常规 | `bp_monitor` | 允许 | BP 163/98 mmHg，脉搏72次/分，暂未见急性器官损伤征 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_endocrinology_aldo_normok` | 正常钾的难治型高血压 | 常规 | `bp_monitor` | 允许 | BP 158/94 mmHg，血氧98%，查体无心衰 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_endocrinology_pheo_parox` | 阵发剧烈头痛心悸与大汗 | 转介 | `bp_monitor` | 允许 | BP 142/83 mmHg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_endocrinology_pit_sheehan` | 产后大出血后一直无泌乳 | 常规 | `bp_monitor` | 允许 | BP 92/61 mmHg，脉搏63次/分，无色素沉着 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `gi_gerd_01` | 反酸烧心 | 常规 | `bp_monitor` | 允许 | BP 118/70 mmHg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `gim_fever_01` | 发热咳嗽待查 | 常规 | `glucometer,bp_monitor` | 保留 | 咽充血可有；双肺呼吸音清或少许啰音。 | 联合器械方案未经本轮批准，保留所有独立槽。 |
| `gim_uri_01` | 流涕咽痛低热 | 常规 | `bp_monitor` | 允许 | BP 118/70 mmHg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `gim_uti_01` | 尿频尿急尿痛 | 常规 | `bp_monitor` | 允许 | BP 116/70 mmHg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_general_internal_hypertension_home` | 多次家庭测压升高但无症状 | 常规 | `bp_monitor` | 保留 | BP152/92mmHg，神经和心肺检查无急性异常 | 家庭血压场景，目录仅声明连续床旁监测。 |
| `ext_general_internal_masked_hypertension` | 门诊血压正常但下班后明显升高 | 转介 | `bp_monitor` | 保留 | BP127/78mmHg | 院外/动态测量线索，未明确该设备能力。 |
| `ext_general_internal_dehydration_heat` | 高温劳动后头晕、抽筋和尿少 | 转介 | `bp_monitor` | 允许 | BP99/63mmHg，SpO₂98% | 真实试玩热衰竭：BP99/63；单独BP监护槽，多参数同一监护目标，但尿量非本案必需。 |
| `hem_anemia_01` | 乏力苍白 | 常规 | `bp_monitor` | 允许 | BP 108/66 mmHg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_hematology_ida_gi` | 年长男性缺铁伴排便习惯改变 | 转介 | `bp_monitor` | 允许 | BP 118/73 mmHg，脉搏95次/分，结膜苍白 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_hematology_hit_postop` | 肝素第六天血小板下降与新血栓 | 转介 | `bp_monitor` | 允许 | BP 120/75 mmHg，左小腿及大腿内侧肿痛，无低氧 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_hematology_dvt_cancer` | 肿瘤治疗期间一侧肢体肿胀 | 常规 | `bp_monitor` | 允许 | BP 117/73 mmHg，SpO₂ 97%，左腿较对侧粗4.5 cm | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `imm_gout_01` | 足趾红肿热痛 | 常规 | `bp_monitor` | 允许 | BP 136/84 mmHg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `imm_ra_01` | 对称小关节肿痛 | 常规 | `bp_monitor` | 允许 | BP 124/76 mmHg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `imm_sle_ln_01` | 面部红斑水肿 | 常规 | `bp_monitor,monitor_multi` | 保留 | 颧部红斑；下肢水肿；关节压痛可有。 | 原方案同时要求BP与多参数，保留两独立槽。 |
| `neph_ns_edema_01` | 双下肢水肿 | 常规 | `urine_monitor,bp_monitor` | 保留 | BP 120/80 mmHg | 联合器械方案未经本轮批准，保留所有独立槽。 |
| `neph_pyelo_01` | 尿痛后发热腰痛 | 常规 | `bp_monitor,urine_monitor` | 保留 | BP 130/65 mmHg | 联合器械方案未经本轮批准，保留所有独立槽。 |
| `ext_nephrology_aki_acei` | 用药调整后肌酐明显升高 | 转介 | `bp_monitor` | 允许 | BP 178/96 mmHg、脉搏83次/分，脐旁可闻收缩期杂音 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_nephrology_aki_athero` | 导管操作后脚趾紫斑和肾损伤 | 转介 | `bp_monitor` | 允许 | BP 154/82 mmHg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_nephrology_ckd_diabetes` | 糖尿病随访发现清晨泡沫尿 | 常规 | `bp_monitor` | 允许 | BP 146/86 mmHg，踝部无凹陷水肿 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_nephrology_ckd_htn` | 长期高血压合并肾小球滤过率下降 | 常规 | `bp_monitor` | 允许 | BP 148/87 mmHg，脉搏71次/分，无水肿 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_nephrology_ckd_anemia` | 慢性肾病患者活动耐量下降 | 转介 | `bp_monitor` | 允许 | BP 140/78 mmHg，粘膜稍苍白，双肺清 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_nephrology_ckd_polycystic` | 双肾多发囊肿和家族透析史 | 常规 | `bp_monitor` | 允许 | BP 148/94 mmHg，无水肿或明显压痛 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_nephrology_ckd_single` | 肾切除后筛查到蛋白尿 | 转介 | `bp_monitor` | 允许 | BP 135/80 mmHg，体重指数29 kg/m² | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_nephrology_ckd_reflux` | 青年长期感染史、双肾瘢痕 | 常规 | `bp_monitor` | 允许 | BP 149/90 mmHg，体温36.8℃，双侧肾区无叩痛 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_nephrology_gn_poststrep` | 皮肤感染后眼睑水肿和茶色尿 | 转介 | `bp_monitor,urine_monitor` | 保留 | BP 153/90 mmHg，轻度眼睑水肿，脓痂处已结痂 | 联合器械方案未经本轮批准，保留所有独立槽。 |
| `ext_nephrology_gn_lupus` | 红斑关节痛后出现蛋白尿与肾损伤 | 转介 | `bp_monitor` | 允许 | BP 147/91 mmHg，双踝轻度水肿，无发热 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_nephrology_gn_mcd` | 青少年起病复发性重度蛋白尿 | 转介 | `bp_monitor` | 允许 | BP 118/74 mmHg，双腿对称水肿、肺清 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_nephrology_gn_membranous` | 成人肾病综合征伴抗PLA2R阳性 | 转介 | `bp_monitor` | 允许 | BP 138/82 mmHg，双腿水肿，未见肝病体征 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_nephrology_gn_fsgs` | 长期重度肥胖伴蛋白尿 | 常规 | `bp_monitor` | 允许 | BP 145/86 mmHg，无明显全身水肿 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_nephrology_gn_c3` | 感染后补体长期不恢复 | 转介 | `bp_monitor` | 允许 | BP 139/89 mmHg，双踝轻肿 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_nephrology_gn_amyloid` | 泡沫尿与站立症状伴单克隆线索 | 转介 | `bp_monitor` | 保留 | BP 113/69 mmHg，立位89/60 mmHg，双腿凹陷水肿 | 已明确卧立位压差，保留专用槽。 |
| `ext_nephrology_stones_urate` | 反复结石且尿液长时间偏酸 | 转介 | `bp_monitor` | 允许 | BP 139/86 mmHg，体温36.6℃，肾区轻压痛 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_nephrology_pyelo_basic` | 发热伴腰痛和尿路症状 | 转介 | `bp_monitor` | 允许 | BP 117/73 mmHg，脉搏92次/分，右肾区叩痛 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_nephrology_tma_htn` | 剧烈头痛伴视物模糊与肾损伤 | 常规 | `monitor_multi,bp_monitor` | 保留 | BP 227/136 mmHg，眼底视乳头水肿 | 原方案同时要求BP与多参数，保留两独立槽。 |
| `ext_nephrology_gn_alport` | 持续血尿合并听力和家族线索 | 常规 | `bp_monitor` | 允许 | BP 124/76 mmHg，无浮肿，模拟听力报告为高频感音性听损 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ext_nephrology_elect_k_loss` | 利尿剂调整后夜间肌无力 | 常规 | `bp_monitor` | 允许 | BP 117/71 mmHg，脉搏76次/分，无浮肿 | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `neuro_migraine_01` | 搏动性头痛 | 常规 | `bp_monitor` | 允许 | BP 118/70 mmHg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ent_epistaxis_01` | 鼻出血不止 | 常规 | `ent_pack,bp_monitor,suction` | 保留 | 血压可升高 | 联合器械方案未经本轮批准，保留所有独立槽。 |
| `ent_otitis_01` | 耳痛流涕 | 常规 | `bp_monitor` | 允许 | BP 116/70 mmHg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `ent_tonsillitis_01` | 咽痛发热 | 常规 | `bp_monitor` | 允许 | BP 118/70 mmHg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `psy_anxiety_01` | 紧张心悸失眠 | 常规 | `bp_monitor` | 允许 | BP 128/78 mmHg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `psy_insomnia_01` | 入睡困难 | 常规 | `bp_monitor` | 允许 | BP 122/76 mmHg | 单独一般BP游戏槽；目录列多参数可监测BP；无独立特殊测量/型号要求。 |
| `psy_acute_toxic_delirium_huang` | 疑似急性混合中毒伴意识障碍 | 留观 | `monitor_multi,bp_monitor,pulse_oximeter` | 保留 | BP 214/122 mmHg，SpO₂ 97%（未吸氧） | 原方案同时要求BP与多参数，保留两独立槽。 |
| `exp_psy_acute_withdrawal_workshop` | 病房里寻找工位 | 转介 | `monitor_multi,bp_monitor` | 保留 | 脉快、皮肤湿、手细颤，间歇烦躁，没有持续局灶无力。 | 原方案同时要求BP与多参数，保留两独立槽。 |
| `exp_psy_acute_thyroid_radio` | 一夜改了三版节目单 | 转介 | `ecg_machine,bp_monitor` | 保留 | 静息脉速、手细颤、皮肤温暖，颈前可疑肿大，需心电监护。 | 联合器械方案未经本轮批准，保留所有独立槽。 |

## 实际验证及变化边界

- 旧 WASM 包实际热衰竭 multi-only 报未完成（tier 空，非 monitoring）；旧 Python validator 接受未知必需槽；旧 UI 答案只列电子血压计。三项测试均先红后绿。
- 最终46×4=184同一病例/难度配对，另外13可恶化病例×2=26危重配对。真实WASM canonical 与 alias 的时间、目标患者进程、计分/金币、反馈、危重补时与转介回床一致；读取实际存档还保留所选器械ID。双选保留原25/45分档，只产生一项额外提醒和既有-3金币账目，重复相同监护不重复扣，双选不获得额外抢救窗口。
- 19排除病例旧新实际错误/不完整提交输出一一精确相等（SHA-256 `e6f08bf45f5b1b9fb8f92b3f65dbd2e4507286aadc73dccf5b0377c8336b6fed`）；最终只新增46字段，1082病例顺序、原必需器械、其他字段及case-index原字节保持一致。
- 17,038既有反馈矩阵通过。常规9472原有同输入、9468原结果/预期完全不变，仅 `ent_otitis_01` 的 monitor_multi 单项4条（正药完成2、错误药仍不足2）按新映射合理更改；另行处置7566原计数/病例/策略不变，其中 `ext_nephrology_stones_urate` 的2条原故意错器械现为明确合法监护替代。保留旧测试输入；通用负向反馈覆盖测试另选真正不合法器械。
- 四难度4328原标准路线和136关键时序全部通过；2164结构反馈通过；304 Rust通过；23数据测试（含真正build-script）通过。旧RNG对照曾因困难/地狱等待有额外随机到诊导致全局分数不同（非器械规则）；配对重建相同种子的真实WASM实例并且隔离下一次正常到诊，未改游戏随机性或时间推进。
- 正式独立候选源SHA `bd4ab419897593165a6923d4bb76b03124b6c8683ffb8e3452c539881b3b4de4`、raw WASM `75939414caf66a9c20e03763c9fc1783a1a9fbff4c959babe4098b90abda87cd`、JS `32a4b1334def0be89bad107750602b0cf95c639f8460f382cc46cf6da0c8d656`，原始WASM与嵌入包一致、ABI、reference-types-off正负控制都通过。
- 全组合CI未触发，独立包不能冒充其他修复已整合的最终产物；由最终整合者统一重建及复验。
