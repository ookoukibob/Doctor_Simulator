# R9 · 数据与测试目录整理、主线行为保持及最终实包复验

本阶段是R8完整重构验收后用户新增的可读性要求（数据库和测试子目录、耳鼻喉目录与其他科室统一专业英文命名）。不重做规则/评分、不改治疗反馈、不改科室内部 `ent` ID、病例编号或真实数据、不新增或维持旧路径别名。所有检查在本机隔离工作树运行；未推送、未触发/等待远端CI、未修改用户主工作目录。[完整R8规则与压力验收](final-report.md) 冻结其被测精确生成包43c887a，非本次R9压力重跑证据。

## 最终结构

| 对象 | R8 | R9 |
|---|---|---|
| 仓库根 | 6根文件+7目录、无平铺JS | 不变 |
| database/ | 7根JSON、16科平铺目录 | 1个README、4个职责目录（55 JSON 均保留，53原冻结源字节相同） |
| tests/ | 53根文件（48可运行脚本+5配置/文档）、2目录 | 5根配置/文档、7目录（48原脚本均入类，support/legacy保持独立） |

```
database/
├── README.md
├── departments/        16科，每科 cases.json / drugs.json / exams.json，共48源数据
│   └── otorhinolaryngology/（原内部 ID ent，显示名称完整英文）
├── shared/             catalogs.json / general.json / simulated-lab-refinements.json
├── generated/          simulated-labs.json
└── manifests/          specialties.json / case-index.json / release-baseline.json

tests/
├── data/               3个数据/布局/资源验证入口
├── wasm/               16个真实引擎、ABI、病例与时间矩阵入口
├── auxiliary/          9个Node/VM/桥接、局部UI及runner入口
├── browser/            18个真实Chromium回归入口
├── observations/       2个独立可复现观察
├── support/            4个共享适配器（语法检查、不独立运行）
└── legacy/             29个原跟踪文件、独立运行和依赖
```

测试分类由 `tests/local-suites.json` 登记、runner递归核验，实际48个登记的旧测试顺序、参数与分组保持。独立比较R8/R9默认134条命令：路径映射后完整命令多重集相同，非语法步骤顺序不变（语法因路径排序可变化），plan-equivalence.json SHA `f94a56e22510089dcab4599b39c2f6f59f584e8fffa936e2ce8114b5cb4c143d`。旧53源数据逐一映射到新路径且SHA-256和原Git blob均一致；独立脚本对全部旧/新清单验证，仅16个 `directory` 和冻结发布53个路径键变化，case-index 本身原字节、病例稳定索引1082行、原指纹值及其他JSON字段顺序/值不动。数据库 `README.md` 是唯一新增数据库文档，所有JSON仍53冻结+2元数据；生成检验字节保持。55个JSON无丢失，16科（精神科220）不变；`otorhinolaryngology` 真目录通过manifest连接 `ent`，不复制 `ent`。现役静态发布39项闭包仍不包括测试或数据库、文档。真实数据证明：frozen-migration.json SHA `131356833c1124bd578f7d20e6adc9f3e1edcd9379c21da55254e08bfcf8849a`，原病例/药物/检查文本无修改。

## 可复现源提交和正式包身份

| 精确对象 | Git commit / SHA-256 |
|---|---|
| R8验收文档 commit | 396c586aef79a82dd139c4f694a27d293a940fb3 |
| R9路径生产源（含最终专业全名） | c8770db2e97989ff10eb9dee093852d4e8c25bb2 |
| R9独立fresh官方实包生成提交 | 37b8b3f91b4cb8bb225180e2fda564e3eff53c13 |
| R9最终被测源+测试（只补manifest夹具路径） | a34efa61099106c2165b22c6d56c4e32552108b9 |
| R9 JS SHA-256 | b40c0bff23037b0a450473f95bc06937bf8bd4e74a6da8c863c3381fdd53afcc |
| R9 原始 WASM SHA-256 | d701d39f243802226ac76099ccd708fb92382de5791d412e6dcc10fa03b2b5ef |

R9 JS/raw 与R8不是相同文件（R8 JS1139c39…6286/raw e8377fea…32a），源路径改动影响编译内的来源字符串（独立阶段已经核实），而非游戏病例/计算逻辑；R9官方fresh生成与独立已验证R9 database包指纹完全相同，亦未取后者替代统一生成。raw 20,384,928 字节，gzip解压逐字对应编译产物。实际WebAssembly.Module核对3个浏览器 imports、5个exports名称及kind均同，WABT 1.0.39 reference-types-off真实正负控制及R9实际包通过。

同一兼容WABT初次直接调用未显式加入本机已缓存validator路径得到 FileNotFoundError: wasm-validate，保留该环境记录；使用现役 `WABT_BIN` 或已有缓存的PATH后真过，无下载、无更改兼容性断言。

### 目录别名假设的实证修复

1. 旧R8布局合同假定科室ID与具体目录名相同。用户要求专业英文全名，新测试先RED（含中间名过渡后的真正 `otorhinolaryngology` 合同），只搬移3个 `ent` JSON、修改2个manifest中路径键/值，内部ID不改；针对布局GREEN；release-data实际静态 1082病例、66,486非精神科检查组合、16,280精神科组合通过。
2. 新全名使若干测试消费者仍将科室ID直接拼成 `departments/<id>`，在旧观测脚本读取病例实际ENOENT；初轮统一runner第96、97、99项真实WASM测试也出现ENOENT（旧ent/drugs.json）。为不重复重型浏览器，停止的仅是自己该runner的进程组：第103项启动可能未完、104–134未启动，无summary；旧红灯与取消范围完整保存，不算通过。
3. 先新增实际fixture合同：通过内部 `ent` 取登记目录的病例与真正WASM `ent`目录完全一致，未知部门必须明确失败，先RED（helper未实现）再GREEN。`tests/support/wasm.cjs` 增加 `readDepartmentJson` 按 `database/manifests/specialties.json` 实际登记路径读取；五个动态读取脚本及心内/精神科固定场景消费者共用函数，原业务断言、全部原路线、随机参数均不改。已原本按manifest读取者保持。扫描当前engine/tools/workflow及现役测试，剩余 `departments/` 路径仅用于测试具体数据布局的故障注入场景或路径本身；不存在隐性ID路径假设、旧目录兼容或ent专用映射生产逻辑。
4. 重新以正式R9包执行原失败的真实18步观测及新增helper断言，通过。原R8实包与R9相同固定byte21、独立真实WASM：直接实际初始 view 全部病例/共享目录内容、原始响应字节逐字相同（1082病例、raw catalog SHA `12a9b40fb162e4b8ab2a1478a3f96a19a11769d4c438d0b25bff8a4be36c8678`），18步真实start+wait过程逐步原始回复、完整保存字符串及随机字节请求序列完全相同；观察JSON除制品SHA外所有字段相同，第15步完整回复334,734字节、末步352,551字节，未改变P2 full。额外测试报告器初次因尝试hash目录对象而非字符串在写报告时错误，保留环境报告并只改证据脚本为真正raw文本、重跑相同18步成功，不改仓库/游戏。raw parity SHA `ace9b11f4db5475aa5c4628da94f305d4b40384b7994ad38052d49ef198e03d1`；观察对比SHA `fcf109737a6993b05a33303a5fcfceec14b43b72add1ed3a634733717e2e8851`。

## 最终完整本机复验（实际退出0）

同一隔离工作树中实测精确 `a34efa6`（起测git status空、包精确37b8b3f）；实际按 runner 组间串行、保留原各浏览器内部调度及timeout，执行 `python3 tools/validate-local.py all --keep-going --log-dir <证据目录>`。最终真实 **134/134 命令通过、0失败、0未执行**；独立 `release-data` 1/1、`observations` 2/2 同一被测源真实退出0。不是将R8旧报告当作R9结果。

| 分组 | 本次结果 |
|---|---|
| syntax | 80/80（完整当前 web/ 和 tests/ 递归脚本） |
| data | 6/6；4项目布局、20真实生成器/数据保护、8发布资产；生成化验3,801 fills+138 refinements，与旧生产字节完全相同（c459f3b…571f） |
| rust | 303/303 原生测试，0失败/忽略 |
| build | 两独立fresh release准确匹配R9上述JS/raw、debug真正成功 |
| wasm | 16/16包括6项harness合同，1082×4病例路线4,328、136时序、结构反馈2164/2164、普通9472/9472+替代7566/7566；55控制/48拒绝、171+223+129=523真实回复/存档/RNG完整轨迹 |
| auxiliary | 9/9；runner目录拒绝错组/漏项等8测试、82,707检查报告、VM真实规则反馈/复盘/会诊/跨标签状态 |
| browser | 18/18真正Chromium：file://与loopback HTTP、旧四视口web/medication/clinical-feedback、F4混选复盘双视口、局部药名、设置/并发/通知相关合同、图鉴、真实U四视口80态等 |
| legacy | 3/3（51/51 Node单测、语法、12/12真实浏览器E2E） |
| release-data | 1/1（原冻结53文件，现16科/1082索引，66,486+16,280检查组合） |
| observations | 2/2（真实固定18状态、完整目录及图鉴1082/220同DOM复用观测p95 0.04ms；render在计时分辨率以下，并非冷构造或零CPU） |

另外逐一复核最初真实ENOENT的096、097、099已经各自完整通过（2,164结构反馈、9,472普通反馈、全4,328路线及136时间），局部药名真实双来源回归可读取所有16科登记目录。此轮没有跳过或降低原任意断言。图鉴最终R9的辅助热路径测量不冒作R8独立旧新冷DOM配对；P2两次候选性能门禁否决的原决定保持。

完整记录摘要SHA-256：

| 实证 | SHA-256 |
|---|---|
| all/summary.json | bab670a280bbf24df98f883bd5e2a6c9dabb49f1d2468afa3cbea8599335b854 |
| release-group/summary.json | fac54d936ed9fabc78dc2fc9eb04cb0598e85649aa5d283e1e08f37480b58cc7 |
| observations/summary.json | f4ee41ec1b4c016bea05a7504e7c76569b0a48fb817ed16a0466e166a52f05c0 |
| all/122-browser.log（F4双视口） | 0d7b6f997e47b34c9ea0ffbb71c7719a7f00755fb5c41f5c2df0756a5c18d741 |
| all/131-browser.log（U80态） | fcf39f5b66a81a669de140b88add08bba99e5ba90fb3c64627a273e48fab6183 |
| all/088-build.log（真实双重建与debug） | b1100e0a07462c7e148c8cd27581ccaf3ced4314a0498d9bff063291acea3129 |
| all/087-rust.log（303/303） | db50c9d7ea10d5840c0445bf3f99b792fb2bf2195d4781b3da295fd130335358 |

证据目录包含完整134条及额外组逐条退出码、独立原始数据路径/冻结指纹对照、标准化原始完整实包证据、最初失败及停止记录，没有用模拟替代。与R8部分相同日志的指纹是实际相同输出，不是复制历史测试；本次真跑、路径变更和环境分别有实际执行记录。

## 边界

R8已完整执行并冻结精确上一包上的64+64+128压力、24战役、880种受控顺序、8班实际页面；R9仅地址迁移与统一读取路径，**不宣称这些压力全部重跑**，R9实际以本机完整runner、独立发布冻结和真实WASM前后逐字节等价覆盖变化。未修改任意临床/评分/等待/返床或旧版政策，不保证任意复杂随机牌局无死亡；未部署，原CI配置调整仅真实路径，不拆解或触发远端CI。原历史审计中的旧路径仍是当时真实运行位置，现行入口以 [当前架构](../architecture.md)、[当前测试目录](../../tests/README.md)、[数据库职责](../../database/README.md) 为准。R9最终被测工作树与用户本机主目录彼此隔离，由协调者在用户明确同意下后续独立同步。
