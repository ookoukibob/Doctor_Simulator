# Clinic in Session · Web 分层重构评审与实施计划

> 基线设计/评估归档。这里保留评审时的合同、方案、任务和验收条目；实际阶段进度请看 [重构入口](README.md)，实测记录见 [持续审计日志](../continuous-audit-log.md)。

> 根据真实原评估（`Clinic-in-Session-PR29-47e38d8-重构评估.md`，161 行、31,291 字节）重新校验。裁决范围：保留现有游戏规则和 Web 离线入口；按业务边界渐进抽取，让结构可读、可测、可维护。**本机独立工作树、测试与独立复审；不推送、不触发/等待远端 CI、不删除现有 CI 配置。** 本报告不实施修改。
>
> 执行实施阶段应采用 Superpowers brainstorming（先确认口径）、writing-plans、TDD、systematic-debugging、verification-before-completion 和小步独立复审。

## 1. 真实证据

本机 Linux，最新工作树 `d1df47b9eb2f9f78a28f43cb15d1e35710d5a0dd`，从该 commit git archive 全量提取为独立快照，复跑原报告的 `ui-settled.cjs`、`notify.cjs`、`edges.cjs`、`perf.cjs`；Node 26.15.1、Playwright 1.66.0、Chromium 160.0.8195.19，独立浏览器上下文、offline，合成或新开局，无用户存档。四个命令均实际 exit 0（观测脚本打印差异，**不代表缺陷测试通过**）；快照文件哈希清单前后一致，真实工作树 Git status 未改变。日志在本目录，运行命令 `cd src; NODE_PATH=现有Playwright目录 node ../probes/<name>.cjs`。

| 原报告问题 | 最新实测 | 归属/优先级 |
|---|---|---|
| P1 提示失败回滚 | 模拟仅一次主存档 QuotaExceededError，真实 UI 开启失败：ui=true，disk=false，snapshot=false，used=false；重选患者、等待后仍展示提示横幅。 | Web P1，独立实际失败测试；不要改扣分 |
| P1 同刻补床收据不一致 | 固定 RNG 21；950 分钟，患者0出院、患者9补 op-01；操作前 rating59/score847，receipt50/784，最终48/782。 | Rust owner P1；Web 负责呈现/集成测试，不自行算分 |
| P2 提前交班恢复差异 | 普通精神科开 TSH，496 到期，480 finish；examining/[]/false → 从本版本原始存档恢复 → waiting/[]/true。 | Rust owner，现有离岗规则不变；选定一致终止语义 |
| P2 暂不开药混用风险 | 固定种子0x66656564，第8次肿瘤开局 patient1 `onc_rectal_01`。no_drug=45/+29；loperamide=0/+0；混合=35/+26、风险1、正确治疗+1，账本“有效用药”+9、多余−3；提示暂不开药。 | Rust 账本 owner + Web 解释；只修显示语义，禁止改有效子集、金币、风险或药物选择规则 |
| P2 同缩放 | 设125%→CSS1.25，重复125%→CSS1但存档125%，然后100%正常。 | Web P2；设置边界后修 |
| P2 未读保留 | false/true 的真实通知处理器均执行导航，未读2→1，readNoticeIds 加入本条。 | Web P2；补真实 DOM 指针测试 |
| P2 局部药名 | 神经科 `neuro_seizure_01` 的 haloperidol 选项“氟哌啶醇注射液”，全局“氟哌啶醇注射液/片”。 | Web P2，保留科室语境；不是数据统一清洗 |
| 4.5 消息膨胀 | Node 原实例，初次view 5,696,513 B；第15次等 18患者，回复332,947 B，其中options288,820 B、非在床224,081 B；交班19人、350,708 B。 | 性能；单独量化，不直接删历史所需 options |
| 4.5 图鉴同步/渲染 | 220条 sync 中位0.32ms、render3.7ms；满1,082条 sync1.34ms、render44.5ms、p95 46.5ms；所有条目实际构造。 | 性能；低风险 id Map+按科单遍分组，保持顺序，先证明收益 |
| 4.6 旧评估 CI缺项 | 当前工作流已包含固定 Rust 构建、WASM 精确差异、reference-types-off 检验、lab-guide；仍用 legacy 的 Playwright 依赖运行 active tests。 | 本轮不运行/重构远端CI；保留既有配置，独立本机 active test依赖与命令 |
| 4.6 发布清单 | `.assetsignore` 排除 engine/database/legacy/tests/tools，但未显式排除 docs 或新增 .cargo。没有线上可访问的实证。 | 仅本地清单核验与最小排除规则；不发布 |

证据：`ui-settled.log`、`notify.log`、`edges.log`、`perf.log`；原报告行 33–63、102–125。本次未借旧日志冒充新证据。图鉴时间仅同步 JS/DOM 构造，不代表完整绘制、真机输入或网络性能。

## 2. 设计选择

A. 只打补丁：快，但 settings 本地乐观更新与 engine committed 状态仍重复。无法完成“项目结构更可读”。
B. **推荐，按业务责任将经典脚本移入可读的 web 层次，逐阶段保持合同，然后处理跨层协议、性能。** 以纯函数、依赖注入与小型显式入口减少全局耦合。无需网络服务、打包器或框架迁移。
C. 全量重写/ESM/新框架：触及离线 file:// 的模块 CORS 和运行时引导，重测成本高。没有证据证明有必要；不选。

### Web 目标目录（可分批完成，不要求每个小 helper 单独文件）

```
index.html                      唯一入口、明确经典 script 顺序
engine.js                       生成的内嵌 WASM，位置及构建合同保持
styles.css / game-ui.css / responsive.css  暂保留现有相对资源路径，避免无关CSS重写
web/
  runtime/
    storage.js                  primary bytes CAS / backup / read error / Web Locks boundary
    engine-host.js              decode/ABI read-write/restore/catalog caching/action host
    viewport.js                 zoom/fullscreen/visualViewport/resize/adaptive layout
  state/
    view-state.js               committed snapshot + derived patient/indices；纯投影及选择身份
    preferences.js              confirmed settings + pending drafts/patch queue + effects/rollback
    action-controller.js       serialized action queue, busy, ack/error/result lifecycle
    session-flow.js             start/retry/next/resume/reset intent; menu/level navigation
  clinical/
    workflow.js                 stable action eligibility/reason IDs + presentation adapter
    dialogs.js                  exam/diagnosis/drug/device/referral/ward/surgery form events
    presentation.js             charts/answers/current orders/history/receipt/feedback text, no mutations
  ui/
    screen-navigation.js        menu/dept/difficulty/briefing/handoff route and transitions
    hud.js                      render coordination + preserve/rebind scroll, focus, selections
    hud-components.js           queue, slot, narrative/chart/action-bar templates
    mobile-ui.js                drawer/gesture/backdrop/keyboard viewport/gesture lifecycle
    settings-panel.js           DOM settings controls/render/draft intent, no direct persistence
    tutorial.js                 existing steps/targets/position/temporary hint rules + explicit action gates
    modal.js                    modal lifecycle/focus trap/escape/popover
    game-ui.js                  common SVG/small visuals + feedback animation adapters
  features/
    notifications.js            notice dedup/model, timer/read policy, rendering/interaction
    encyclopedia.js             case index & collection group; read-only detail/drug reference
    skills.js                   skill modal UI
    audio.js                    audio engine; consume preference values, no write to confirmed setting
  i18n.js                       translation functions/messages
  boot.js                       initializes state/host/dispatch+first view once
tests/
  helpers/                     deterministic RNG, raw WASM harness, VM script loader, isolated browser factory
  fixtures/                    versioned minimal actual-save repros and visible golden outputs
  package.json + lock           active Playwright dependency (local run independent of legacy)
```

旧根文件职责合并/移动后，不留下重复实现。配置 `index.html` 顺序：pure helpers + runtime/state definitions → feature/UI/controller declarations → `engine.js` → host ready → `boot.js` 唯一副作用入口。可在中间阶段保留原文件作为薄适配/转发者（测试仍需 `snapshot`, `gameState`, `dispatch`, `sequence` 等全局）；最后删重复实现，而不是在文件路径间制造双份逻辑。**用普通经典 `<script src="web/...">`，不是 type=module/import/fetch JSON，确保静态 file:// 和 HTTPS 都可打开，不引入构建步骤。** 使用闭包/namespace 或明确参数限定可变状态；必须保证顶层词法 `let/const` 与 `window` 不产生两个状态源。CSS 不应为了目录整洁破坏 url 相对路径；如果后续移动，核对全部相对资产。

注意：`repair-browser.cjs:14` 的离线安全 origin routing 正则只放行根脚本/已知 PNG 子目录；目录移动同时修改其 helper 为严格 runtime 路径允许清单、限定快照根内（非任意磁盘路径），不可错误 404。现有 `lab-guide`, `catalog-treatment-feedback`, `patient-status`, `ordinary-consult`, `shift-review-return`, `cardiology-smoke`, `medication-wasm`, `browser-save-conflict` VM 单文件加载 mock 要逐条审查依赖顺序，迁移显式路径；保持原入口脚本和实际断言，同步改用可复用 helpers。不能用新版加载器跳过旧断言、依赖全新执行顺序或把故障隐藏在多脚本大测试中。

### 核心合同

- Rust/WASM 是唯一业务真相。保留 `web.rs` clone→apply→序列化→persist成功才替换 Game；保存失败不能通过 UI 侧重新拟造进度。禁止因减少序列化复制和 UI 改写原地变更 Game。
- “已确认”snapshot/派生 view 是 read-only projection；局部 UI 选择、滚动、modal、教程 spotlight 不存入患者。患者原 Rust index 同时关联 `patients/options/notices`，UI可重排展示副本，严禁原数组重排、uid 提前释放或把 UI 显示顺序作为患者索引。catalog Map 按稳定病例/药物 ID，不删除/重排序现有数据。
- host: `view` 零写零锁；同源所有写动作（含 settings, tutorial, reset）锁名 `clinic-save` 持有至整个 engine.action 与同步 persist 完成，CAS比较原始字符串含 null。没有 Web Locks 仍准只读、拒绝写。首读异常显示重载提示不写空档；无效档备份沿用当前语义，备份写入失败拒绝覆盖，primary成功后才更新 baseline；区分 CAS conflict/配额/拒权/非法命令。
- queue：`dispatch` 对动作只串行一次，保留 busy 阻止重复普通操作、设置允许连续提交。普通 ack 才更新 screen/view/notices/tutorial/audio；区分写前拒绝与写成功后渲染异常（不能因前端报错导致重复临床动作）。错误成功后可继续队列重试；不要把 render 错误当作 WASM 已回滚。恢复/下一班入口意图保持 current next vs restart/换科、门诊/病房携入语义。
- settings：目前 `screens.js:2470,2533` 先改 UI，`bridge.js:445` 发全 settings 快照；较早失败后后续不相关设置可能重新提交其脏值。建立 **按字段 patch** 与唯一序列号，confirmed=`snapshot.settings`，pending draft 仅可编辑显示/音量预览；临床提示资格、推荐高亮、扣分和 used_hints 必须读 confirmed，教程临时提示保留独立规则例外。成功以服务返回的真实 settings/options 更新，失败撤回对应 patch 而不抹除之后意图或已成功值；重新应用已确认媒体、zoom、语言等，显式标记失败，不克隆覆盖整份旧值。音频现有 `audio.js:277,356–357,769–786` 写 gameState.settings，需要迁移到同一个控制边界；HUD music、教程 hint toggle、tutorialPromptSeen 当前直接写也必须迁移。
- 结构化理由：`clinical.rs:196–209,231–251,312–341` 产生中文缺项，`presentation.js:424–428` 和 `screens.js:270` 依赖中文匹配。由 Rust owner 添加 additive stable `missingCodes` 或带 `code/text` 的缺项结构（如 diagnosis_required, correct_diagnosis_required, interview_required, first_monitoring_required, admission_required, pending_exam）；保留原文本和顺序，避免触碰 eligibility 规则。Web owner 按稳定 code 导航；现有可用/禁用一次次提交仍由引擎校验，前端只投影，翻译不应改变跳转。统一 workflow 主/次/已完成动作和按钮提示，不能暴露正确答案。
- 通知：区分进入栈、自动消失、看过、明确跳转、消息盒打开和临床状态，不把 UI read ids 存回引擎。keepUnreadInStack 只在明确成功跳转时保留未读，其余阅读/详情、明确看消息盒按当前语义；病患不可导航时不假装跳转。按 notice id 去重、保持优先级/声音/时间戳/一次动画；reset/resume 清 timer/read 状态沿用目前合同；不重复播已消费通知。
- UI render：保留 DOM ID/class/selector 和 CSS/事件行为，`renderGameHUD` 当前收集前一 DOM scroll→清整页→构建→恢复→绑定（1830起、2079以后）。抽取纯 markup 及 `captureHudUiState/restoreHudUiState/bindHudActions`，逐区渲染；作用域/生命周期明确，避免一次触发双提交或每次重建额外事件。History/queue scroll在相同 uid 保持，切换患者按既有复位规则；drawer compact/mobile 390x844、320x568、844x390；保持焦点 trap、Escape、Tab、键盘科室选择及 tutorial overlay 的 hit-test。
- 图鉴/消息：先用 stable ID Map + 单次分科，保持原 dept 顺序和 collection 条目顺序、命名及记录计数，详情按点击算，不重复全表扫描。若 memoize collector projection，以 collection/variants/catalog 的实际变化为 invalidation，不能造成已收录变体丢失；测试零条/220/1,082、追加和重开。对于 WASM options 消息膨胀，优先设计每科静态检查描述共享+患者动态 hint/选择字段，host 按 ID 投影保持 `options` 对历史展示的含义。只能在同样确定性轨迹、view 值、真实复盘与全套矩阵等价、回复字节与时间显著改善后合并。不同患者检查需求/标志不能共享可变对象；不得删除离院历史标签。虚拟列表/缩减选项若证据不足可以停在索引+基准测试，并在审计说明。

## 3. 实施任务、文件所有权与阶段门槛

要求主代理调度，分支小提交，**同一文件同时仅一位 owner**。若根目录路径由结构迁移 owner 操作，其他 agent 不并行编辑旧文件直到其路径/合同落地。Root 审计日志由一位指定汇总者合并其他 agent 的独立记录，避免多写冲突。

|阶段/owner|主文件与具体工作|先决条件/并行关系|本机验收|
|---|---|---|---|
|W0 测试工厂/基础设施|tests/helpers、fixtures、tests/package.json+lock；保留现有测试入口。为3项确定性故障、缩放、通知、药名、追加病例建立 red fixtures。记录最新快照、哈希、UI/规则输出|最先阶段，与 Rust owner 建引擎 fixtures 并行；不可把所有场景合成一个全局实例|原有套件绿；新故障 test 正确失败，不因 DSL/路径问题；独立种子 stream/内存存储/浏览器 context；同源冲突测试才共享|
|W1 设置/更新失败| bridge.js、screens.js、audio.js、dialogs.js（由同一 owner 做最早设置修复）、preferences.js；临床提示读取已确认 settings，字段 patch、回滚、连续动作。缩放同值幂等修复作为后接独立 commit|W0；可与 Rust收据/提前交班/评分文字修复并行；不与HUD/迁移同时改 screens/bridge|red→green：一次失败、成功重试、旧请求失败后较新成功、失败后不同字段成功、开关往返、重载、跨tab冲突无脏设置、真实 UI/hints 与 used/折扣直接对比|
|W2 host/session 拆分|browser.js→web/runtime/storage.js+engine-host.js+viewport.js；bridge action lifecycle/state/session→web/state；仍保留薄入口，专属 host/dispatch ownership|W1完成；两项内部可先在不同新文件实现，但最终旧文件迁移一位owner串行，保持其他 agent调用接口|现有 repair/browser-save-conflict 完整复跑；真实多标签 x2 并发（Web Locks、CAS incl null），两次open/reload 0写，fail primary rollback，retry、备份不覆盖、读错、无锁只读、教程显式继续才1写、跨班继续 vs replay|
|W3 临床工作流|web/clinical/workflow.js（由 presentation.js/screens.js 提取逻辑），Rust owner 协调缺项 code；dialogs只消费 workflow/patient identity；history/本次药物显示 local名称|先定结构化原因契约；Rust owner 原游戏字段、Web owner UI；W1完成后可先实现新增纯测试；迁移冲突同人|四档16科；普通无需查体、留观/转介替代、药械双向、手术资格、危重、检查返床、复评、重开、教程步；中英文文本不同但导航身份相同。局部 haloperidol 显示与选项一致，药品全局参考和其他说明不强行统一|
|W4 界面层可读性|screens.js 分为 screen navigation、tutorial、mobile UI、HUD coordinator/components、settings panel；presentation/dialogs 拆共享 modal；game-ui 保留小图标和消费反馈|W2/W3 合同固定；由于 screens.js 巨型共享文件，一位结构owner分区提交；新增组件草稿可并行但不能同时改接入|DOM ID、布局快照和实际按键点击；每击1提交；4视口横竖屏、reduce motion与普通动画、软键盘viewport、drawer drag、modal焦点/Tab/Escape、历史/队列scroll保持、教程每步定位/入院真实点击|
|W5 通知/图鉴|notifications.js 独立模型+timer/渲染，修 keepUnreadAfterJump。encyclopedia.js/索引接口优化；按科一次分组、详情lazy|二者不同文件可并行；依赖 W2 的 state API 和 W1 confirmed prefs，若改 bridge 通知发布、reset 等由 W2 owner提供接口|真假 setting实际通知按钮跳转，2→2(True)/2→1(False)，自动消失、详情不保留、消息盒明确读完→0、重新开局、notice ring buffer/多标签重开、声音不重复；图鉴同样条目/顺序/变体/药物参考，220/1082同基准 repeated median/p95|
|W6 文件迁移与入口|一位 integration owner 移动经典脚本到目标 web 结构，index、strict HTTP test route、VM路径映射和 README架构说明；本地 assets exclude docs/.cargo 与测试目录、不触发部署|通常每阶段先提取模块后物理移动；若早移动则按迁移顺序协调所有owners。现有 CI 配置保留、不要求运行远端|全部路径存在、file:// 和同源离线 HTTPS 入口无 console/error/404；本地静态清单排除 docs/测试/源码且保留 web runtime 路径；本机独立测试命令，不需要联网，不删除 legacy|
|W7 选项消息优化|Rust owner options.rs + Web host/state投影 owner，基准工具|先 W3/W5 + 原协议合同测试。独立 PR/commit；测不到明显收益不实施激进方案|确定性轨迹每次 action reply/option equality（历史投影、提示与顺序不变），raw bytes/复盘/CPU本机对照；全病例/浏览器全量回归。不得以压缩器或高端机器掩盖无收益|
|W8 最终独立复审|独立 reviewer，root merge各分支到本机候选，不推送|全阶段完结；diff审核无游戏规则改变|记录每阶段 commit、实际 test exit、失败修复、known limitations。重复运行同一输入，报告目录树/Rust和Web模块职责清晰、UI与旧规则对应；持续审核发现问题修复并更新 audit log|

### 最早可交付小阶段（TDD 詳细）

1. 复用本次精确真实故障日志及 probe （本次脚本为观测，实施者将预期变为 assert）。最小 harness: new standard psychiatry actual UI，单次 `Storage.prototype.setItem` 对 primary key抛 QuotaExceeded，等待已排队 `sequence`。断言失败前后三份设置、临床提示横幅消失、选项“不推荐”显示一致、`used_hints` 与分数折扣不变；关闭弹窗、重选、wait后仍一致。然后恢复写入成功，重载三者一致。
2. 独立队列边界测试模拟明确延迟（例如同源锁被临时持有）带来老请求尚未完成，此时提交新 intent。对两个不同字段和同字段连续三次，先失败/后成功只影响对应 patch；较早失败不得清掉新成功，较早失败毒化后续 unrelated patch 也不允许；断言每次真实写入数和内容顺序。跨 tab stale 的 UI ack 与 disk 保持原始 owner值，刷新后再次成功；不提示用户必须清空存档。
3. UI 预览音量、fontScale、language 可即时表现，但提交失败应回滚已确认的 DOM/audio；同值125→125 CSS仍1.25，100→100 CSS1，真实手机视口和 zoom viewport CSS vars 一致。教程临时提示既有例外不改变；只显式继续退出教学才产生写入。
4. Rust并行 owner: 出院收据按一次完整操作，包括同刻补床最终 `ratingAfter,scoreAfter,ratingNet,scoreNet` 与最终快照直接一致；一开始固定无候诊、普通候诊、检查返床、转介返床、加班末床各例，**最终 rating/score、计时、疾病、床位顺序不得变化**。若收据需要拆项，只调整显示明细和平衡等式，不改变公式。提前离岗问题明确仍允许当前规则离岗，写入终态与 restore 终态规范一致，不因 refactor 偷改取消检查规则，复盘标签不误导。no_drug 混合保留 35/+26，账本有效处置语义与风险项分别展示；先独立修解释，风险/治疗选择的新产品决策另议。
5. 收敛 host 和 UI reuse；在每次搬移前后做 deterministic view/state trace 对比。纯搬移应全字段一致，只有经确认的上述 P1/P2 修复对应字段允许变化。

## 4. 最终验收本机清单

- 实包，非 mock：本机 Rust/Cargo锁定构建后用实际内嵌 engine；若引擎未动，保持旧包原始哈希；若重建，记录工具链/包哈希，不声称本机和CI跨编译器一致。保留已有 WABT reference-types-off validator及控件，本机执行。旧版浏览器兼容性不扩大承诺。
- 运行原 native、Node 全部本机脚本、active Chromium 9套、legacy E2E12项及旧单测（不把历史 CI 当本次通过）。新增真实 Playwright cases：独立 profile/存档、新开局和 reload、同源两tabs、无Web Locks，配额/权限/CAS错误、显式 backup、readonly view、XSS-safe escape（保持原 escapeHtml 不变），所有测试保留实际随机/真实WASM路径。
- 测试矩阵必须明确 1,082×4=4,328 处置路径、17,038反馈、2,164结构化反馈、82,707报告、136时序对照各自口径，不混算自然整班；难度精神科真实固定策略、危重补时、检查到期/转介/等待/术前术中、正常下一班携入、收据等重放一致，患者身份与options绑定无泄漏。
- UI视口桌面1366×768/850、390×844、320×568、844×390；移动紧凑drawer和横屏、键盘焦点、scroll复原、模态屏蔽＋Escape、无障碍按钮label/disabled/aria-pressed、设置标签、消息链接。actual pointer hit-tested tutorial 完整所有12步、入院与病房处置实际完成。重构仅改变结构，现有 DOM ID/文案/视觉保留（明确修复例外）。
- 图鉴性能：相同预热、30×5 sync、20次render，收集 median/p95，而非只比较一次。必须验证实际顺序、变体计数，复盘报告；options共享仅当确定性数据量/CPU有收益、历史完整性等价。
- 文件边界：实际 index script 引用都能 local file:// 载入；同源安全离线 route 允许新 runtime 路径且不允许测试/源码外路径；保留 Web Locks 与已有 host adapter。图片/样式/资源引用核查；assetsignore本地排除 docs/新增构建配置、测试等非运行资源。项目目录树和 README 标注每个模块职责及唯一入口。
- 对每个功能修复仅在独立变更提交修改对应预期，纯搬移回归无行为变化；最后独立 reviewer 重新跑关键用例+抽查所有变更。发现失败进行修复并再次审查，不以“没有已发现问题”声称全世界所有浏览器无缺陷。
