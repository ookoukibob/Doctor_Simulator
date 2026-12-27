# Clinic in Session 架构与本机开发入口

当前 Web 游戏保留 Rust/WASM 负责规则、静态经典脚本负责界面、file:// 可直接打开的架构。页面支持离线游戏；这里的医学名称、处置、计分及既有风险标签是游戏模拟规则，不是临床建议。本轮是依据原 Codex 评估的渐进职责整理和少量已验证缺陷的修复，不是游戏重写。

## 根目录与入口

```
.github/                  4个独立CI作业的工作流配置
database/                 16科病例、药械检查目录、稳定索引、冻结发布基线
  departments/<科室目录>/  16科、各 cases/drugs/exams.json（ent → otorhinolaryngology）
  shared/                 catalogs、general、手工化验修订输入
  generated/              simulated-labs.json确定性生成表
  manifests/              specialties、case-index、release-baseline
docs/                     架构、Agent规则/知识地图、变更记录、第三方许可
engine/                   Rust模型、命令、临床、时间线、WASM构建与锁文件
index.html                唯一现役静态入口，明确经典script/CSS依赖
tests/                    现役实包/真实浏览器/VM/数据回归与独立依赖
  data/                   4个数据/生成器/发布布局回归
  wasm/                   22个实际内嵌引擎、领域规则及完整矩阵脚本
  auxiliary/              11个VM、节点桥、HUD模型和runner检查
  browser/                20个真实Chromium回归
  observations/           2个独立可复现观察，不混进默认断言统计
  support/                ABI、固定随机、存档、真实context和动作完成夹具
  legacy/                 独立历史应用及测试，不是现役路径的兼容副本
tools/                    本地测试分组、数据/发布检查和确定性生成
web/
  assets/images/           当前入口实际引用的图片
  generated/engine.js      官方构建的压缩WASM（不编辑、不留根别名）
  runtime/                 存储、宿主、窗口、唯一宿主bootstrap
  state/                   已确认状态投影、设置与会话、串行动作和唯一页面bootstrap
  ui/                      工作流、队列、病历、HUD、事件、移动、设置、教程、复盘
  features/                图鉴、通知、音乐、技能等独立功能
  styles/                  页面主CSS、游戏界面、响应式CSS
```

根还含 .assetsignore、.gitignore、LICENSE、README.md、wrangler.jsonc，共6个tracked文件和7个tracked目录。无需启动额外框架服务器即可打开根 index.html；静态部署同样读取此入口。旧 root engine.js、browser.js、bridge.js、screens.js 等不保留复本。使用全部明确相对路径，不依赖联网动态加载。用户授权移除158份无运行时引用的tracked演示媒体；旧未跟踪残留保留且明确忽略/不发布。实际发布资源由入口/CSS递归闭包核对（当前39个），没有把docs、tests、database、engine源码或旧版应用发布出去。

## before → after：职责结构，而非机械分文件

原 d1df47b 的根为12个平铺 JS（含生成包）、3个CSS、图片、演示媒体、多目录和独立旧应用；27个根文件、10目录、334 tracked。现正式代码+生成包提交43c887a为根6+7、0根JS、277 tracked（R8验收文档另计）。R9追加用户要求的二级目录：`database/` 从7个根文件+16个根目录变为1个README+4个职责目录（55个JSON全保留），`tests/` 从53个根文件+2个目录变为5个根文件+7个职责目录（48个独立脚本分类原样）。最终被测R9提交a34efa6根仍6+7、280 tracked（最终验收文档另计）。

| 入口/编排文件 | d1df47b LOC | 当前 LOC | 职责 |
|---|---:|---:|---|
| engine/src/lib.rs |728|539|serde模型/状态和入口注册，命令拆 action.rs |
| engine/src/action.rs |无|185|命令解析、患者/当前可选 ID 与资格校验 |
| engine/src/clinical.rs |2655|112|临床命令编排，明确即时动作/一次时间推进 |
| engine/src/options.rs |386|483|纯查询与型别化选项共享投影 |
| engine/src/doctor.rs |294|49|真实 serde 医生/活动模型，记账/状态处理拆分 |
| engine/src/shift.rs |2941|242|班次生命周期、advance 编排 |
| engine/src/web.rs |91|91|WASM ABI、clone/persist/commit 顺序 |
| screens.js → web/ui/initialize.js |2680|7|入口安装，HUD等职责独立 |
| bridge.js → web/state/bootstrap.js |486|35|唯一页面初始化、首个只读 view |
| browser.js → web/runtime/bootstrap.js |230|24|宿主初始化及原兼容式 invoke ABI |

LOC包含各文件自身测试/注释的变化，仅作导航参考，不是质量/速度指标。实际所有原测试及行为规则继续独立验收。

## 调用链、模块边界及唯一写入责任

1. index.html 依赖顺序加载经典script。HUD、patient-details、workflow、dialogs 只投影和收集动作，clinical-workflow 把引擎缺项稳定码映射到原文字和入口；提示未确认/失败动作时，不得浏览器自行授予资格。当前选中、过滤、滚动、焦点、通知等纯界面状态由 state/ui/features 各自管理。
2. state/action-controller 串行请求、busy门闩、确认与失败流程；preferences 表单草稿不等于已确认设置；session-flow 中start/retry/next/continue导航按原语义。runtime/bootstrap 保留唯一兼容 invoke 入口，engine-host负责 bytes/恢复反馈/完整目录缓存/已定义的完整投影协议，runtime/storage 负责同源WebLock和原文比较写入，过期标签/被拒绝保存不覆盖新存档。
3. WASM web.rs 的 action() 调用 Game::apply（action.rs），后者验证当前患者及 offered IDs。clinical/eligibility.rs 提供同一纯资格查询用于 options.rs 及真实提交复校；稳定 missingCodes 与旧 ordered missing 原文一一对应（仅原有段存在时增加对应码），不按文案或浏览器按钮决定可执行。失败不提交新状态。临床调用依据原规则返回 ClinicalEffect：Immediate（不再由路由推进）或 Advance(minutes)（按原耗时恰好一次推进）。
4. 临床处理位于 engine/src/clinical/{diagnosis,orders,services,ward,surgery,disposition,discharge}.rs。orders 中只读 assess_orders 得到状态/命中/风险/阶段分/奖励决策，apply_order_assessment 才写患者与治疗结果；regimens.rs 提供真实 authored 方案；assessment.rs 计算完整性/临床得分及报告；feedback.rs 负责反馈；rescue.rs 维持实际新episode补时资格与+10/+20/+25总额；rewards.rs 管首次信用/连击/有效处置账本来源，不重发已获得的治疗奖励。doctor/activity 负责恢复/疲劳/倍率等活动影响，doctor/ledger 唯一记录金币/实际已定义的奖惩。混选 no_drug 的处置命中、危险药扣分与金币数字保持既有规则，仅报告和账本解释一致。
5. shift 按实际时间运行。shift/services 是检查/转介/留观/手术到期与跨班时钟查询/换算的责任边界；placement 管床及返床队列；timeline 管原逐分钟、同刻死亡优先/全返床后分床再新到诊；patient_transition 管死亡终结和新危重发作的唯一状态转换；arrivals 管到诊，monitoring 管离院监测/复诊，rating管班次评价及星级。满床返回继续倒计时、智能等待下一实际事件、术前倒计时继续而术中保持原暂停、独立抢救/续诊和60分钟cap按已获准规则。不把结果回报等同于即时占床。取消检查历史只在当前合法结束/保存时规范，正常跨班不丢服务。
6. web.rs 以原有 **clone current→apply→serialize→持久化成功→replace current** 次序提交，仅成功动作写存档。options.rs/render_state投影给JS（历史摘要所需信息保留）；状态/view-state 从真实快照派生 gameState，只重排展示副本、保留WASM数组i稳定索引。UI按依赖方向渲染，不能重复推进时钟/记分。低风险持久化失败和拒绝后的UI确认、最终收据与快照、缩放/通知、局部药名/混选复盘是已批准的修复例外；没有新增医学或数值规则。
7. catalog.rs/build.rs 读 database/manifests/specialties.json 有序清单并校验路径、ID和病例索引；database/manifests/release-baseline.json 独立冻结发行16科1082病例、稳定旧索引前缀和原数据文件。通用路线校验允许后续合法扩库不僵化要求固定总数；R9以全称目录 `database/departments/otorhinolaryngology/` 对应原内部ID `ent`，其余目录由同一manifest明确注册；原53数据文件和Cargo.lock指纹保持。tools/build_simulated_labs.py 和 validator 共用目录规则但发布内容仍原样。仅真实局部药品显示名由病例科室选项决定，全局药库资料继续采用全局目录名。无旧存档迁移工程要求；当前版自产存档必须正确往返。

## 测试、生成包与证据

- 现役和旧版依赖与入口分开。tests/support/wasm.cjs 默认真实 web/generated/engine.js、独立seed/存档，并提供 readDepartmentJson 按唯一注册清单取科室文件（不按 ID 拼实际目录）；browser-bridge.cjs 用真browser经典脚本组与实包做窄VM测试；browser.cjs 用真Chromium/真实index和独立context，按实际 bridge sequence 完成等待，只有明确测试冲突的才共享。tests/support/web-script-order.cjs 从index获取相关classic脚本顺序，不借根文件别名。
- `python3 tools/validate-local.py all --keep-going --log-dir <本地日志目录>` 是本地统一入口；`release-data` 单独核冻结发布基准；`observations` 单独做确定性报表和性能观察。新增 CJS/Python 测试必须放入对应职责目录、在 tests/local-suites.json 以组内相对路径恰一次分类；runner递归发现漏登文件，且拒绝错组、重复或无效路径。详见 tests/README.md。
- 依官方 engine/build.py 生成 web/generated/engine.js，不手工改压缩字节；现有 Rust/Cargo.lock与当前本机工具链，release 兼容性通过 tests/wasm/wasm-compat.py（真实WABT），同时debug仍支持，两个 fresh target重建核对。
- 性能：P1采用实测有益的图鉴Map、单次分组、按需详情与无数据变化时DOM复用；P2真实完整/投影候选两次配对，虽第15步回复量下降60.64%，UI p95未过已批准门禁，不保留任何协议/候选源码或包，继续完整消息协议。完整数字/保留原因见 [P2 历史评估](https://github.com/tianxiao123456/doctor-simulator/blob/a4bf5e1f6fe3181baf188a40c35509aef65877fa/docs/refactor/p2-payload-plan.md)。
- [CI 工作流](../.github/workflows/ci.yml) 现有四个独立作业：`source`（数据、原生 Rust 与 debug WASM）、`active-committed`（真实签入包）、`active-rebuilt`（独立重建候选包）、`legacy`（独立旧版依赖及测试）。两份现役包各自验证来源和兼容性并运行现役测试，候选不自动发布。本机运行器不触发远端。历史重构材料仍可查阅 Git 固定版本：[原重构任务](https://github.com/tianxiao123456/doctor-simulator/blob/a4bf5e1f6fe3181baf188a40c35509aef65877fa/docs/refactor/README.md)、[持续审计记录](https://github.com/tianxiao123456/doctor-simulator/blob/a4bf5e1f6fe3181baf188a40c35509aef65877fa/docs/continuous-audit-log.md)、[R8行为验收报告](https://github.com/tianxiao123456/doctor-simulator/blob/a4bf5e1f6fe3181baf188a40c35509aef65877fa/docs/refactor/final-report.md)、[R9目录迁移与最终复验](https://github.com/tianxiao123456/doctor-simulator/blob/a4bf5e1f6fe3181baf188a40c35509aef65877fa/docs/refactor/r9-layout-verification.md)。
