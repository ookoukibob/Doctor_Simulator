# 重构 D1/D2：病例清单、发布基线与静态入口

基线：`d1df47b9eb2f9f78a28f43cb15d1e35710d5a0dd`。对应原 Codex 重构评估 §4.6、实施计划 D1/D2。只在本机独立分支工作，没有修改游戏处置、药品/检查内容、计分、存档规则、UI、远端 CI 或部署。

## D1：发现、红绿复现和修复

- 旧生成器手列15个普通专科，并对缺目录静默跳过；精神科另以固定 include 路径载入。旧 validator 仅校验15个专科，继承精神科字段交集与固定“新增50”统计。实际 red fixture：在临时心脏科复制合规病例、赋新稳定 ID、追加完整对应检查回报和 `case-index [id,null]` 后，旧工具报 `original IDs and 50 unique new case IDs required`。
- `database/specialties.json` 统一声明有序16科、相对目录、primary/specialty profile。Rust `build.rs` 读取清单、核对展示科室、文件及病例和索引 ID，生成 primary 与 specialty 的 include 引用；现有 `catalog.rs` 使用生成引用加载，保留原样编排与旧槽位映射。缺文件、重复 ID、缺失索引会在生成时明确报错。`serde_json` 是原锁中版本，未升级依赖。实际编译的 build-script 在临时坏目录/重复病例中独立验证退出非零。
- `database/release-baseline.json` 将当前发布16科/1082例（精神科220、其他862）、1082旧槽、既有 index 前缀的 SHA-256 及原53份源数据/索引/生成表指纹分别冻结。常规结构校验允许合法新增病例按顺序追加，且稳定ID/旧编号前缀不可改；`--release-baseline` 专门证明冻结发布内容原样，不是阻止未来扩库的通用数量约束。
- `tools/validate_specialties.py` 对全部16科按真实共同字段显式校验，不从任一科现有字段交集推断schema；按 primary/specialty 检查模式、唯一正确诊断、正确/备选/干扰药物和设备/检查引用、会诊科室、药物规则、转介及复评/分阶段留观/手术的独立结构校验。根据原有命名空间保留例外：精神科 groups 是 checks 子集、某些已编写报告并非“【游戏模拟】”开头、部分普通目录药品保留原标注及数字拼音；wardPlan 选项独立于普通药目录（如 lorazepam_iv）。转介可有多个同分正确选项，普通治疗与转介也能共存；不将它们错误视为互斥。分阶段 wardPlan 和普通 reassessment 是不同观察结构，检查各自必填项。未改变原 mixed no_drug 风险扣分、账本或局部药品名称事实，它们由批准的独立行为修复处理，绝不在数据结构清单阶段改写真实病例。
- `tools/build_simulated_labs.py` 使用同一清单找 primary 来源，但生成逻辑和输出未变：3,801 canonical fills、138 contextual refinements。原53个数据库文件 SHA 完全匹配。数据来源与生成产物关系已经写入 README。

## D2：发现、红绿复现和修复

- 原 `.assetsignore` 对 `docs/` 和未来 `.cargo/` 未明确排除；用空临时仓库的 Git ignore 匹配明确复现这两条路径原始规则均不排除，**并未宣称线上暴露**。最小排除 docs、开发配置和 Python cache。
- `tools/published_assets.py` 从实际 `wrangler.jsonc assets.directory` 本机枚举资源，用同语义 Git ignore 匹配处理嵌套目录，递归扫描 index HTML 和 CSS 引用，保障经典 script 与相对路径可供文件入口；不写生产仓库 Git ignore、不调用 Wrangler 部署。运行时新 web/ 子目录路径由入口自动纳入检查，不硬编码根目录全部 JS。错误忽略、丢失、外链/module、跨根路径与未引用资源均明确失败。若以后确实有 JS 动态加载的资产，旁置不发布的 runtime-assets.json 可明确声明动态相对文件，避免任意多余文件混入。
- 本次真实发布集合与静态依赖闭包均为18个文件。使用两个隔离 Chromium 160.0.8195.19 页面，一次实际 `file://`、一次安全同源但仅允许该18个本机发布文件的离线HTTPS路由，皆从真实菜单开始普通精神科值班、点击等待，实际请求18个文件、无额外请求、零页面错误。动态资源尚无；未来 Web 目录重排时须重新运行本地发布校验和实际页面测试。

## 制品、行为及本机验证

- 两个独立 CARGO_TARGET_DIR 按原 release 生成流程重建的 JS 与 raw WASM 字节分别完全一致，且解压为真实原始 WASM。JS SHA-256 `dc61dd25d24385eea0b8e86837e4575173774e7aec838e48a2f61524943944a4`，raw SHA-256 `0cbb849f6962e32edd6a34b952311e2b05ce801b883eed106139db4f1163f76b`。本机 Rust 1.99.1，**不声称不同 CI 工具链生成包相同**。WABT 1.0.39 `--disable-reference-types` 的正负控制与整包验证通过；原 debug WASM 构建也通过。
- 新旧真实 WASM ABI 导入/导出与初始完整 view 深度相等，按 case-index 将1082病例逐个与全部原始 JSON 深比，均相等。独立固定随机流对16科×4难度启动及等待，共378个动作（已自然终局的路径停止），每一步回复和值序列化得到的真实持久化原文逐项完全相同。最初对照探针未处理部分回合自然结束，继续等待而被引擎合法拒绝，修正探针停止条件后全部通过；不视为游戏缺陷。
- D1 17个独立测试（设置实际构建脚本环境，未跳过其坏输入检查），D2 7个独立测试，Rust 285/285；data 发布精确基线、数据生成、现代 WASM 实际加载、JS 语法均通过。普通 validator 保留原单科参数但全局索引/引用同时检查，不能通过选择过滤器隐藏冲突。
- 本轮只提交工具、清单、Rust 生成/载入结构、测试和文档；本机重建 engine.js 用于上述验证而不纳入独立分支提交，以免覆盖其他并行重构的引擎。整合负责人应从最终合并后的源码重新生成 WASM，并重复数据精确基线及发布集合检查。

- 本机实际全部15个现役 Node 脚本、9个现役 Chromium 脚本、legacy 51个单元用例和12个端到端用例通过（legacy E2E零重试）。四难度1,082病例的4,328处理路径及136时序用例均无意外失败，17,038治疗反馈、2,164结构化反馈和82,707检查报告分别通过。测试之间没有读取玩家存档；静态测试只在本机，远端 CI 或部署未触发。
