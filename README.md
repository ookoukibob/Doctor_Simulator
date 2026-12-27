# 值班医生模拟器 · doctor simulator

双击 `index.html` 即可离线运行，也可以整目录放到静态网站。请保留各文件的相对位置。Cloudflare 通过仓库根目录的 `wrangler.jsonc` 直接从根目录发布静态资源（`.assetsignore` 负责排除源码、文档、旧版与媒体素材）。

旧版本作为独立回归及历史快照保存在 `tests/legacy/`，详见 [旧版说明](tests/legacy/README.md)。
进度保存在当前浏览器的本地存储中，和桌面版分开。移动文件、切换浏览器或清除网站数据可能导致原进度不可用。
网页全屏需浏览器授权，普通标签页的外框大小由浏览器控制。

游戏仅供娱乐和教学演示，不作为诊疗或处方建议。

## 玩法与适配

- 当前网页版已开放全部 16 个科室值班与会诊。如需临时限制为单一科室演示，可将 `web/runtime/bootstrap.js` 的 `DUTY_DEPARTMENT_LOCK` 设为对应科室 ID，无需重建引擎。
- 新手教程共 12 步。查体、推荐检查回报、首次正确诊断和有效治疗的基础奖励分别为 10、6、15 和 29 金币。第 11 步可在「医生状态 → 技能升级」中亲手学习技能。前三等级分别花费 60、140、240 金币，可跨班保留。
- 诊断、治疗各自每满 3 连击可得 20 金币、减压 8、士气加 5。简单和普通难度下，每位患者首次错药可获得调整提醒与减罚。
- 「检查通俗解读」默认在简单和普通难度开启，可在设置中覆盖。解读与教程临时指引不影响得分。开启「临床提示」后本班总分 ×0.80。
- 选择闯关或无尽模式、难度、科室和班次。共 16 科、1,082 例，精神科 220 例，其他 15 科 862 例。首次读取旧档时自动转换病例编号，下次保存时先备份原档再写入新档。
- 新接入科室白班 6 个门诊位、夜班 2 个急诊留观位，另有 6 张病床。优先抽取本班未出现的本科病例，耗尽后生成变体。查体、推荐检查、诊断、治疗分别占 10、20、25、45 分。困难及地狱难度开放完整药械选择。精神科保留原有床位、访谈、留观复评和专科评分。
- 所有科室共用检查返诊、医生状态、技能和图鉴。开检查后可处理其他患者或待命，检查全部回报后患者重新分床。预约手术时三选一，正确 +50 分并抵消同一患者之前的手术失误，错误或无指征手术 −60 分，重复手术 −30 分。
- 闯关共 8 班，本班危重死亡达到 2 人失败；无尽模式在交班时可从已开放的科室中选择，累计危重死亡达到 3 人失败。医生压力达到 100 也会结束挑战。
- 桌面点击床位查看病历。手机点床位展开详情，向下拖动顶部把手或点 × 收起；“⋯”内可待命或离开。横屏时病历与操作并排。手机建议通过静态站点用浏览器打开，存档不会跨设备同步。

存档以 `case_index_version: 1` 标记新版编号。`database/manifests/case-index.json` 每行记录 `[病例 ID, 旧编号]`，数组下标就是新编号。0–1081 按科室连续分配，今后只在末尾追加 `[病例 ID, null]`。请保留已有行的顺序和旧编号，供无版本存档迁移使用。浏览器备份键为原存档键加 `.before-case-index-v1.bak`。

引擎源码和数据库在 `engine/` 和 `database/` 中。仅修改引擎或数据库后需要重建：
安装 Rust 和 `wasm32-unknown-unknown` 目标，再运行 `python3 engine/build.py`。新版 `web/generated/engine.js` 内嵌压缩后的 WebAssembly，无需额外引擎文件；网页启动需要支持 DecompressionStream 的现代浏览器。

数据库目录与数据责任详见 [database/README.md](database/README.md)，整体模块边界和统一开发入口见 [架构说明](docs/architecture.md) 与 [本机测试](tests/README.md)。

各临床专科在 `database/departments/<科室目录>/`（耳鼻喉科为 `otorhinolaryngology`，内部 ID 仍为 `ent`） 中分别维护药品、检查及病例三份目录。新病例按公开专业指南创作，非真实病历，检验数值为游戏模拟；不适用或不宜实施的项目明确回报其状态，不虚构阴性结果。

### 项目目录

```text
index.html           唯一现役入口（file:// 与静态托管）
web/
  runtime/           WASM 宿主、存储事务与视口
  state/             已确认快照、偏好、会话与动作队列
  ui/                HUD、导航、病历、对话框、教程与设置
  features/          音频、图鉴、通知、技能
  styles/            三层样式（原级联顺序）
  assets/images/     运行必需的图片
  generated/         build.py 生成的内嵌 engine.js
engine/              Rust 引擎与构建脚本
database/            departments/、shared/、generated/、manifests/（临床数据）
tests/               现役测试、共享 harness、依赖锁
  data/              数据结构、生成器、发布资源和项目布局验证
  wasm/              实际内嵌 WASM 规则、ABI、时间与病例矩阵
  auxiliary/         Node VM、桥接与局部界面模型约束
  browser/           真实 Chromium 流程和兼容性回归
  observations/      独立测量与性能观察（非默认断言）
  support/           共用测试适配器（不独立运行）
  legacy/            旧版完整应用、独立回归与历史快照（不发布）
tools/               本地生成与验证
docs/                重构文档、持续审计
.github/             工作流配置（本地验证不触发远端）
wrangler.jsonc       静态托管配置
.assetsignore        公开静态资源排除规则
```

### 数据入口与生成关系

| 文件 | 职责 |
|---|---|
| `database/manifests/specialties.json` | 科室清单、相对数据目录、稳定打包顺序及 primary 精神科/补充专科的校验模式。新增科室先更新清单和 `catalogs.json`；缺已登记目录、源文件或未登记的完整三文件科室目录均在校验和 Rust 生成阶段报错。草稿完整目录留在数据库外，普通非科室参考文件不受此规则限制。 |
| 各科目录的 `cases.json`、`drugs.json`、`exams.json` | 可编辑游戏病例、药品/规则、检查及回报来源；病例 ID、药械引用和明确诊断答案应与同科目录一致。 |
| `database/shared/catalogs.json`、`database/shared/general.json` | 共享目录与既有通用/迁移资料。科室数据进入引擎时保留本地药品名称，不强行统一专科语境。 |
| `database/manifests/case-index.json` | 按稳定 ID 排定真实引擎病例槽位；新增病例只追加 `[新 ID, null]`，不要改既有记录的顺序或旧编号。 |
| `database/manifests/release-baseline.json` | 独立冻结原发布16科/1082病例、稳定旧槽和发布索引前缀的结构化列表及固定指纹、原发布源文件 SHA-256。Python 校验和 Rust 生成共享相同冻结前缀；新病例可追加，不允许交换旧行，也不强制未来固定病例数量。 |
| `database/shared/simulated-lab-refinements.json` + `tools/build_simulated_labs.py` | 手工可编辑的检验文字修订及确定性生成器；输出 `database/generated/simulated-labs.json`，不要手改生成结果。精神科保留独立检查分组与原有报告规则。 |
| `engine/build.rs` → Cargo OUT_DIR 的 `specialty_index.rs` | 读取科室清单、检查实际来源与 ID；生成静态 Rust include 引用，非手工编辑目标。 |
| `engine/build.py` → `web/generated/engine.js` | 将 release WASM 压缩并内嵌；数据和引擎源码改变需重建，避免修改生成的 JS 载荷。 |

普通结构与引用验证：`python3 tools/validate_specialties.py`。它允许合规新增病例；原发布的精确内容审计用 `python3 tools/validate_specialties.py --release-baseline`。两种校验用途不同。生成检验后应核对 `simulated-labs.json` 的实际 diff。阶段性回归可运行 `python3 tests/data/specialties-manifest.py`，含结构、引用、合法追加和原发布完整性。

### 静态入口与本机发布文件检查

`index.html` 使用有序经典脚本（不用必须联网或依赖 Web 模块加载的启动器），以相对路径读取 JS、CSS、图片，内嵌的 `web/generated/engine.js` 提供全部引擎和病例数据。Web 资源按上述目录组织；HTML/CSS 全部相对引用，入口和依赖仍可直接从 `file://` 加载。

本机运行 `python3 tools/published_assets.py`，根据 `wrangler.jsonc` 的实际资产目录和 `.assetsignore` 枚举发布集合、检查 HTML/CSS 所引用的本地依赖，识别错误排除、未经引用的多余文件和文档/构建/测试等开发文件混入；若以后确实有仅在运行时由 JS 动态加载的资源，可在旁置（本身不发布）的 `runtime-assets.json` 用 `{"schemaVersion":1,"dynamic":["web/相对资源路径"]}` 显式追加，不能用宽泛目录豁免。当前所有资源均能从入口及 CSS 静态发现。 `--json` 可获得完整清单。再运行 `python3 tests/data/published-assets.py` 校验嵌套目录和错误路径。该检查只推导本地资产集合，不部署或声称线上内容已经更新。

现役CI已提交包与独立重新构建包分别执行同一清单测试组 `python3 tools/validate-local.py package --keep-going`；后者在隔离目录生成并校验来源、原始WASM与ABI后在其专属工作树实际运行，不以不同编译器的字节差异误报。两包真实测试失败均保留失败；重建候选和诊断产物不自动发布。原生、数据与debug及旧版独立CI作业，现役和旧版分别使用自己的锁。详见 [本机测试文档](tests/README.md)。

测试：先运行 `python3 tools/validate_specialties.py`，再运行 `cargo test --locked --manifest-path engine/Cargo.toml --lib`；运行 `node tests/auxiliary/lab-guide.cjs` 和 `node tests/wasm/cardiology-smoke.cjs`。配有 Playwright 和 Chromium 时运行 `node tests/browser/web.cjs` 和 `node tests/browser/tutorial.cjs`（可用 `CHROMIUM` 指定浏览器路径）。

## 上游与致谢

本项目改编自 [tianxiao123456/Doctor_Simulator（值班医生模拟器）](https://github.com/tianxiao123456/Doctor_Simulator)。桌面版沿用上游的诊疗玩法，将游戏逻辑移植到 Rust，通过 Tauri 接入桌面界面。感谢 TianxiaOMO 和上游贡献者。本软件采用闭源专有许可协议，详见 [LICENSE](LICENSE)。

部分模拟病例改编自 [MentalBench（Hoyun Song 等，CC BY 4.0）](https://huggingface.co/datasets/hysong/MentalBench)、[CMB（Apache 2.0）](https://github.com/FreedomIntelligence/CMB) 和 [medical-o1-reasoning-SFT（Apache 2.0）](https://huggingface.co/datasets/FreedomIntelligence/medical-o1-reasoning-SFT)。这些内容经过中文改写或转为游戏病例结构，来源信息保留在病例记录中；相关第三方数据集继续适用各自的许可协议。

