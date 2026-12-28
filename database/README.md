# 临床模拟数据库

此目录是 Rust 引擎编译时的 JSON 数据源，不是运行时数据库服务器，也不属于静态网页发布包。所有内容仅供游戏模拟。

```
database/
├── departments/
│   └── <科室目录>/
│       ├── cases.json                 病例、诊断与处置规则
│       ├── drugs.json                 专科药品和反馈规则
│       └── exams.json                 检查、分组与病例回报
├── shared/
│   ├── catalogs.json                  科室字典和共享目录
│   ├── general.json                   既有通用资料及历史病例槽核验
│   └── simulated-lab-refinements.json  手工修订的检验回报输入
├── generated/
│   └── simulated-labs.json             确定性生成，不手工编辑
└── manifests/
    ├── specialties.json               科室注册、相对路径、有序打包
    ├── case-index.json                稳定病例 ID → 新旧槽位
    └── release-baseline.json           原发布冻结前缀及源文件指纹
```

- 17 个科室的目录由 `manifests/specialties.json` 按顺序注册；`directory` 相对于本目录。耳鼻喉科目录采用全名 `otorhinolaryngology`（耳鼻咽喉科学），原引擎科室 ID `ent` 保持不变，其余科室目录名与 ID 相同。新增科室同步共享字典。不要在此目录留未注册的完整病例/药品/检查三文件草稿。
- 已登记病例是权威数据。新增病例在 `manifests/case-index.json` 末尾追加 `[病例 ID, null]`；原 1082 行和旧槽不可换序。
- `shared/general.json` 不替代科室病例源，主要保留原通用资料以及旧槽验证依据。精神科独有的检查分组规则与其他科室不同，保留原语义。
- `generated/simulated-labs.json` 由 `tools/build_simulated_labs.py` 根据源数据和手工修订生成。检验值仅作游戏模拟。
- `manifests/release-baseline.json` 是历史发布内容审计，不是禁止将来合法扩库的固定规模限制。冻结路径相对本目录；移动数据目录只更新路径键，不重算历史内容指纹。

在项目根目录执行：

```sh
python3 tools/validate_specialties.py
python3 tools/validate_specialties.py --release-baseline
python3 tools/verify-generated-local.py labs
python3 tools/verify-generated-local.py specialties
python3 engine/build.py
```

常规验证检查结构、引用及稳定旧槽；冻结发布验证另核对原数据 SHA-256。修改源数据或路径后须重建 `web/generated/engine.js`。纯整理目录不修改病例、判分、药品或检查内容。

### 游戏器械备选方案

病例可选字段 `deviceAlternatives` 仅描述本病例允许的必需器械槽替代，例 `{"bp_monitor":["monitor_multi"]}`。它不是全局设备等价表，也不改变原 `correctDeviceIds`。精确选择优先；每项实际器械最多满足一个槽，未匹配所选项仍按已有额外医嘱规则处理。不得把另一原必需器械、风险/干扰器械、未知设备或多个槽公用的替代项写入映射。原用药、处置、计分和历史实际选择保持独立。

### 急诊科

急诊科注册 ID 为 emergency，包含 200 例公开真实发表病例的中文去标识教学改编。原 1,832 病例索引及原科室目录保持不变。来源、作者和 DOI 见 [病例来源审计](../docs/emergency-case-sources.md)。每例配有专科检查、鉴别及适用的用药／器械／转介／手术或留观复评路径；不适用或未采集的检查使用明确无结果标记，不可作为阴性或正常结果。公开临床资料和游戏补充不构成真实医疗指导。
