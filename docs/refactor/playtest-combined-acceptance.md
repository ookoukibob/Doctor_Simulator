# R10 实玩问题修复：统一整合与验收清单

当前整合基线 d39b8af8f2d1bfe21bf2d762c562b6d66f2c68d6（修复前已签入包及其合法来源）。独立工作分支仅合入经授权的源码、数据、测试与审计记录；各实现者独立生成的 WASM 只供专项证据，不作为统一发版构建。所有项合并及差分确认后，由全组合源码官方 fresh release 重建一次以上，再执行完整本机验证。未调用远端 CI/推送，未访问真实用户存档。

## 源码整合记录

| 域 | 原独立源码提交 | 整合提交 | 状态 |
|---|---|---|---|
| 空手术/空仪器/转介资格和风险/危重历史显示 | 1efe34c0d3a99ed38ed11b101381119e4a292080 | bf344ff | 已合入；专项红绿已记录 |
| 普内病例错科及完成检查无值反馈 | 93cef5053b5cf148bbc0834a9f7afa47958e614a | 4c93560c954d750fca5b5165eb49c44d5895f377 | 已合入；专项红绿已记录 |
| 历史/复诊、复盘手术状态与紧急通知 | 55005bd007aad16e9a18e4fe44745edc34d35c2b | 36fd6a8 | 已合入；独立旧新26步和171轨迹证据见专项日志 |
| 20 个明确需手术病例的计划 | 52e4fb5628a7e64dfef2503bdc770c4f6ceb12e5 | 8aa5968 | 已合入，20 supplemental、原48保留、7新增虚构术式 |
| 病例级器械等价 | b6162c31bf8fa8ead41da9a199f524bb88807d28 | 7485e4f | 已合入实际46，19排除，非初议47 |
| 481 转介干扰项：B 组 | 5531b80304941af7921376d0af8f14bce91bf1cf + 7daca543f5d704fdaee00f2b6b3f27afc7d540d4 | f93e612 + 820ade7 | 已精确核对235病例470个label |
| 481 转介干扰项：A 组及最终独审 | cee301fdd9af3c21db939c15ef540ffbce980140 + aed4a6bd1cbf14f8b571e42ba4dd7707d5cedced + 70eb5630c0d794fdd31dda292af92b7f12d4dd83 | 7c31c7d + ec78184 + fede781 | 已合入246病例492个label，功能性消化不良消歧最终版 |

初始整合两个冲突：tests/local-suites.json 仅在 wasm 分类末尾新增测试，保留二者及其余分类；docs/continuous-audit-log.md 双方仅追加，完整保留两段。services.rs 的 open_referral 复用 Patient::referral_missing_requirements，而 settle_exams 真实结算文字转换不侵入转介函数；已核对双方修改。database 活跃普内案例与共享历史数据仅 gim_fever_01 / gim_hyponatremia_01 两病例原批准字段，两个相关文件SHA更新准确；其它原 manifest 键、计数、稳定case-index以及旧生成包均逐字不变。

## 验收项

| 用户问题/风险 | 可观察通过条件 | 最终验收 |
|---|---|---|
| 预约手术无响应 | 无公开术式时明确禁用；直接开启有解释；新增合法术式仍可使用；旧精神科故意错误术式行为保留 | 待全组合 |
| 器械空选 | 初始、取消最后一项均禁止提交；有效非空集合不改原下单行为 | 待全组合 |
| 转介监护前置 | 同源 reason code 与实际拒绝一致；原先后顺序、错误文本、0时间/写档语义和fallback保留，满足后可提交 | 待全组合 |
| 危重转介 | 尚未稳定且时间≤转介预计时仅提示实际风险；合法动作不被禁；同刻终点优先规则不改；稳定/正常无误警 | 待全组合 |
| 危重已稳定 | 顶部区分已稳定和即时危重；原始engine critical字段、数值不变 | 待全组合 |
| 病例报告与检查 | 普内模板修正且未新增未经批准的临床数值；已完成无值标记不再说未安排；具体无值/不适用理由、正常真实结果、推荐性、分数和时序保留 | 待全组合 |
| 历史/复诊 | 待独立实施者交付具体合同；无重复首诊奖励、真实历史病历和已完成诊疗显示不误导 | 待全组合 |
| 手术计划新增 | 20目标准确，公开术式与配置一致、合法正负例保留；必须用该新数据实际包验证 | 待全组合 |
| 器械等价 | 仅授权病例级设备替代，必需集合及结算/监护 readiness 使用同源规则；普通/替代方案、重复/多余及风险语义重新审查 | 待全组合 |
| 转介选项 | 新增/修改仅授权481目标，稳定选择ID和正确项保留；错误选项真实可提交并原样计分/反馈，不靠固定顺序泄露答案 | 待全组合 |
| 数据稳定 | 16科/1082病例与原case-index保持；批准的字段差分之外不改；最终真实冻结文件SHA与当前内容匹配；生成模拟报告表一致或批准变动明确说明 | 待全组合 |
| 组合真实构建 | 官方fresh Rust 1.99.1源码来源 tag、ABI、raw与JS、WABT禁reference-types所有正负对照 | 待全组合 |
| 全量本机验证 | validate-local all --keep-going 实际完整退出，release-data与observations另验；新增专项、移动和桌面真实浏览器、游戏规则/时序矩阵，根据变更范围审查 | 待全组合 |

## 初始两项合并的静态复核（并非新版WASM验收）

4c93560 源码对应：syntax 84/84 命令，生产 JS VM 共12/12（新 UI 与现役 clinical-workflow-ui），lab-guide 已实际扫描16科1082病例82,707回报，生成检验表3,801 fills + 138 refinements（SHA c459f3bff37c4aad2dcc3c23f10af672ac1ed70778bd9e4181d406263472571f）逐字一致。release-baseline 通过，66,486专科组合及16,280精神科组合；case-index 和旧签入生成包逐字不变。没有使用仍旧的包运行所谓新引擎专项成功断言；最终统一清单中的真实组合测试待全部获批源码合并。

## 第二批源整合静态验收

820ade7 源码：历史/通知修改与已有转介资格共存。options.rs 只新增独立的 option_seed_name_bytes() 种子使用，careRequirements 投影保留；history/通知两处现役 VM 2+7/7均通过，UI 合同VM12/12；全部语法87/87，常规16科1082病例校验通过。tests分类三项新增及审计append完整合并，旧bundle和case-index逐字不变。B组TSV SHA256 7544aefea895f77ec9adeeb30f3bb72a570c78ccca4b95075579e594a2413b89；按case ID和option ID对照历史合并版本的JSON结构，精确235例470个原错误选项label变更，正确项、ID、选项顺序、其余字段逐项相等；原gim_fever_01/gim_hyponatremia_01报告修正仍精确保留。B组独立freeze提交未pick；在所有批准数据合入后最终一次统一更新实际当前内容的哈希，不将目前尚待更新的release-baseline当作全绿。

## 第三批转介干扰项合并核验

fede781 源码，合入A组246例492个错误选项及最终消歧，无其它数据字段变化；A-gastroenterology.tsv 新SHA 8ffa7cbb2cc72807d5e7ac5b1f97d620775be66741a697760f050dec1b7d1d79。A/B共14科481病例962个错误项，全部按case ID/option ID逐项与最终授权TSV吻合，NFKC规范化后962条全唯一，原正确项、ID、顺序、correct标记及其它病例字段无一变化。对16科源病例文件逐字逆替这962个label后与4c93560（两例已批准普内报告修正；其它15科则为原d39）完全相同。仓库永久 tests/data/referral-distractors.py 实际GREEN，常规数据结构/引用/稳定索引1082全过，旧bundle仍逐字不变。release-baseline哈希暂保留之前的审计快照，待剩余批准数据合入后统一刷新。

## 第四批 A/B 独审后最终措辞

e1e1ca1 来源：A 独审小修 99eb71978b31dc0450d323ad1657477460fb76bc → dc534e2（60个既有错误label），B 独审 e557c69323ea23ed747a046a72547c6672789444 → 887eb88（血管瘤2个、局灶性结节性增生1个），B审计9dfd7e58c2587ef57f7da2d316e6a2f8cc73c6f7 → e1e1ca1（6行append），独立冻结61c14dd未合入。独立审核最终文件哈希清单与每个最新TSV重新验证；A delta 60个准确对应 old/new，B delta 3个准确对应授权case/option ID，新旧除这63个label之外所有病例结构逐项相等。最新B TSV SHA256 58493344951c820fc64008eaaed4e4545aa1bd58465d57e6a667a9453ff4e522；实际肝胆cases文件SHA 5b0ec328b5f60c19b532130e0b4e55b6a36903e72346dce00b84dac026ce650c。全481病例962唯一错误选项永久合约再次实际GREEN；逆替全新962个label后16科源文件仍逐字等于先前批准的4c93560，没有覆盖任何报告、数据、选项正确标记、顺序或诊疗规则。常规16科1082/66486+16280组合再次通过。最终release-baseline刷新和实际组合生成包仍待设备/手术获批源。

## 全部批准源码已齐：最终数据联合审计及冻结指纹

8aa5968 源码合入最后两批。验收者从旧真实 d39b8af 源数据独立构造预期：93cef505 两病例报告文本、全部最终A/B 481×2 正确ID对应错误label、b6162c31 审批46个 singleton BP 的 deviceAlternatives、52e4fb56 新增20个 surgeryPlan supplemental:true 和七个抽象游戏术式；按全部16科1082病例逐JSON对象对比最终源结构，**完全相同**，无隐性字段/原正解/分数/时序/设备实际ID等篡改。既有48计划一律不动（新增后68），原19需保留严格辨别病例仍无等价字段（含最终撤回复查的体位性病例）。补时 forced_joint_route 保持旧资格，设备matcher及补充手术标记同存；缓存病例索引 SHA ae72c2c6a36098e165b5b863a80b02e72d57442759309527911d678909ec3b4b 逐字不变、1082稳定槽。原 sourceRevision d1df47b9eb2f9f78a28f43cb15d1e35710d5a0dd 是历史审计锚，不伪装成此次提交 ID；53个文件仅17个实际授权变更文件的SHA更新，另外36逐字不变。最终正式 release-baseline、常规病例引用校验、永久481/962回归通过。下面记录从原d39审计hash到现行实际hash，留历史指纹可追溯：

| 文件 | 原 SHA-256 | 最终 SHA-256 |
|---|---|---|
| departments/cardiology/cases.json | b3be009d00b96566f7150dbde5fcf1d71fa36eb24ec5d9e7cdc316fd187aa5c0 | 4371285eea3062035ebe66dbbda00cb2e3b7dcafefb912729479cc2e8ca8911d |
| departments/dermatology/cases.json | 33e11e05d8ebd574621e11813b40eeeb38d73ecad60fdf3b79d8be72d3a0ed0d | 00d2185b9d890c3da049fb7fb5edada4292e47073f67613efd476c7b06e8657c |
| departments/endocrinology/cases.json | 447a571100039cdf2adef18beab84b3aa11b386f7b6f0735cb8c081ecf00ecc8 | 064e17b7a95121ef9c2deeae3ec4aacb3d92718838d64db7a1b94fd7d3efdedc |
| departments/otorhinolaryngology/cases.json | 12cc241c038c21aff83fc2c2c58c8831a7c6e216bd25a753e0b0b9e1caf04d0e | 1ceb2f8ca4e6d2df98528634f79b62eac56650036010a5a954d8773a96b7cc66 |
| departments/gastroenterology/cases.json | 58194dc7feb896cb6fd2ce61d183145c0b6949c51f5d3e9da56564d734c79cbe | 8b30234edbb1f1cba3a912c56c0c63f4da45784d9be2aff6b179b3411abcbb88 |
| shared/general.json | cb2f0c0de14a54fe4fb440827a0a9d02377e5c1f99dde048ade380dda3c8361e | 8fb132ae183ad9899879cc2d1d241de337bb030fb8fe01e4d0e565e5291dc4ba |
| departments/general_internal/cases.json | 5e98bff56c2788cf9d56449710bd36321f7f86f94a26189402a60ce59d19e49a | 6975276942aa2077a2780f95854377ba841147fb6cfa00ad9c8db2b4ce4647e6 |
| departments/general_surgery/cases.json | e1a4be1263a3f51eeb6404e46d51d60be4ad265d55a4c83829c18ca7d7fc3884 | bfdd4bc61c5199e24d55f85fc91f6468d7f1d5ed71ae1b51886d6351edd58b1e |
| departments/hematology/cases.json | 75b98bf38745b2ade3c1e37dc4923f481e095ca9bcd1e354078f614501f1f8c6 | 1544574cce43edfbb0538e8649a880f3f28783dec7bafe6a98f49261ac2b9a75 |
| departments/hepatobiliary/cases.json | 478cb95ed904d10332446d457db145b3f021c0455e066c274760e3c2ac433993 | b2a3ec09554d3d3b6efffc763375439ff1517548e6e9a029fe2c6a7512870cd1 |
| departments/immunology/cases.json | 9d2720faec6741f637cc394a2e4e2d537cea8db671ffe816041a400f15595f30 | 1e34a8053199e856d8cfa50872c93aedf50b6df10393946aefbc605e1666fd83 |
| departments/nephrology/cases.json | e68ea372905ec2e05a508181226a77c41798f53f27291a31b7cfc041d75fd3d2 | 2942267d3ea3316c1b4da86f41823b5c1508c5ad0b94319e9044a07bf56d170a |
| departments/neurology/cases.json | 49d0f0bed1dd0eaf9107eda1282d86aa5903e2c22075d11802da32ff57eed9b7 | 319834e40624d273bc1578a80a2f799a36667ef420caf8cfc06d1cdec40ca569 |
| departments/neurosurgery/cases.json | 2d1aa1d9c64c01537365406f9de77693bdda21ffb63cc0f2e899453f8760deb1 | 2a2b961d7f7ebbc144332939f17e92d9652241b946f68712b695dfccbf8b2a7a |
| departments/oncology/cases.json | 470ea91b87827c40131179b117768dff63dd9844af1d02fb26ae11744e81dd30 | 331166088196c8a49795de61312f69bc68462e3196645a356753563506e97c1b |
| departments/psychiatry/cases.json | 60ce4665c1292596dcc602c148bdfb815181856007457a8808d1989a2c21655d | 04eb0113b497448dc025e02a9a916e896b2b21cf1d2931e1b113d80126aeff7d |
| departments/pulmonology/cases.json | 8871c74fa3e2fb6cc801671f21df9576d87e179c8e39b99347c82013a66c45d3 | 370fd77f90ede48a1328f00eee597f977b2847a561d68c521012f7b12648f962 |

真正全组合包需官方 fresh release + ABI/provenance/WABT + 本机 all、release-data、observations；不能以任何独立包或旧签入包代替。真实新郭璐病例的补充计划从实际预约按钮选择和确认，保留肛周瘘无计划按钮的负例。
