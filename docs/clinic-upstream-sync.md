# Clinic in Session 桌面数据库同步记录

- 来源：[Antaresvy/clinic-in-session 973cd13100ae](https://github.com/Antaresvy/clinic-in-session/tree/973cd13100aed87dc584815fe8a2a568e3a67dec)；锁定的共同基线 [Doctor Simulator c563c5a](https://github.com/tianxiao123456/doctor-simulator/tree/c563c5ac8edf07003640b8090713dcb37ab910ed)。
- 上游 README 说明根级 database 已不作为现役构建输入；其 1,082 个旧索引与本项目冻结前缀完全一致。真正的现役输入为 vendor/doctor-simulator/database，加 desktop/overlay.json 登记的独立数据库补丁。
- 共同基线的 56 个数据库 Git blob 与上游镜像完全相同；九个补丁逐文件核对基线 SHA-256、上游 Git blob 与衍生输出 SHA-256。仅导入数据库部分，不导入桌面端引擎、UI、安装包或旧根级数据。
- 本次同步更新 109 个已有病例，不新增或删除患者槽。保留 17 科 2,032 例、200 例急诊、黄春风、共享目录、药品/检查目录、原始病例 ID/baseCaseId、数组顺序及全部冻结索引。
- 上游撤下 48 例未核实手术方案与 2 例未核实药物方案，保留原已有其他游戏处置；这些内容并非真实医疗建议，不代表经临床专家验证。其他更新涉及病历、检查回报和转介文字。
- 原数据集署名及许可保持原样，桌面项目自身 MIT 声明见 [上游 LICENSE](https://github.com/Antaresvy/clinic-in-session/blob/973cd13100aed87dc584815fe8a2a568e3a67dec/LICENSE)（Copyright (c) 2026 TianxiaOMO）。本项目同版权 MIT 已随仓库保留，[第三方声明](third-party-notices.md)不变。

## 导入的现役数据库文件

| 路径 | 更新病例数 | 与上游 overlay 声明完全一致的 SHA-256 |
|---|---:|---|
| database/departments/cardiology/cases.json | 30 | `a4a9d24b5abce34855e38e69a19d46e95373f54a639e56a679904337187195cb` |
| database/departments/endocrinology/cases.json | 29 | `2f4bdbb7ddc914c0a17350ace4f20872f721475e48dc372cec153a80149621c6` |
| database/departments/general_surgery/cases.json | 8 | `34fa8f5699ccd91430c4e214214fbbc806dcb5e7718c7858608ede36a5e3920e` |
| database/departments/hepatobiliary/cases.json | 8 | `6e446c7b6cb9f8adfd9a17ec7af72c680f99c2f53fa690af605f802c62a91c40` |
| database/departments/neurology/cases.json | 8 | `4f44adf064d7ecfd0a5af3bfcd5c9bf267a7d7e5b6870217f8d6bd43a0fcb813` |
| database/departments/neurosurgery/cases.json | 8 | `5f0290a02b716551c29e2a142226e3638a1f5fbf2d41750219485f82fecd3a25` |
| database/departments/oncology/cases.json | 2 | `3ca60e9463208f0a74dfdd8fa1967857343022ea646e693b2257d5ba448e4332` |
| database/departments/otorhinolaryngology/cases.json | 8 | `0d8bb4f0fc6e8ca9a8f70a42493e295fb3da4c52ad987d4c9c3a7454b909e3be` |
| database/departments/pulmonology/cases.json | 8 | `226982aaa8f3e92a9052d8ecdf34095dfe35102abacaca8e9f93d5acfd3a76ab` |

## 验收

- 普通结构/引用检查：2,032 个唯一病例 ID、149,536 专科及 16,500 精神科检查组合，共 166,036；数据七组通过。
- 检验生成结果不变；WASM 源与 ABI 指纹验证通过，两次独立重建与正式 bundle 一致。
- Rust 318/318；新测试验证 48 个未核实手术和 2 个未核实药物方案不再提供错误入口，四难度 200/200 游戏处置、结算 100 分和存档恢复。
- 新测试第一次将慢速检查置于治疗前，在地狱难度发生既有时间推进恶化；按真实游戏动作先稳定患者再完成工作检查后通过，不改变业务规则。
- 现役奶蛙公告浏览器回归及病例报告、引擎契约已通过；补充手术20例四难度、跨班次也通过。全库四难度8,128条治疗路径及136条时序路径零死亡、零意外；普通反馈16,772/16,772，替代反馈12,379/12,379。两例转介路径变更对应的旧计数预期已按准确病例ID更新。

此记录是一次固定提交同步的历史证据，不冻结未来合法的病例改动。
