# 值班医生模拟器 · Doctor Simulator

**16 个科室 · 1,082 个模拟病例 · 白班与夜班**

一款以医院值班为主题的浏览器模拟游戏。你需要在有限的时间内接诊患者，阅读病历、安排检查、作出诊断并选择合适的游戏处置方案，同时管理床位、危重倒计时和医生压力，争取顺利交班。

**[开始游戏](https://doctor-simulator.tianxiao0502.workers.dev/)**

> 游戏中的病历、检查结果、用药和处置规则仅用于娱乐和教学演示，不构成现实诊疗、用药或处方建议。

## 游戏玩法

| 模式 | 内容 |
| --- | --- |
| 闯关模式 | 完成 8 个班次，按每班表现获得星级并解锁后续关卡。 |
| 无尽模式 | 持续值班，在交班时选择已开放科室，挑战更长的生存记录。 |

两种模式均有简单、普通、困难、地狱四种难度。

科室包括精神科、心内科、肾内科、神经内科、神经外科、内分泌科、消化内科、肿瘤科、免疫科（风湿）、呼吸内科、耳鼻喉科、皮肤科、普内科、普外科、血液科、肝胆内科。

- **专科接诊**：16 个科室、1,082 个模拟病例，其中精神科 220 例。不同患者具有各自的病历、检查结果、鉴别选项和处置路线。
- **完整值班流程**：从查体、诊断到用药、器械、转介、留观和适用病例的手术。检查和转介会在游戏时间内完成，期间可以接诊其他患者。
- **危重与时间管理**：处理并发危重患者、安排床位和返诊；没有即时操作时，点击「等待」推进至下一实际事件。
- **成长与挑战**：完成接诊获得金币，在医生状态中升级技能；平衡疲劳、压力和士气，并在交班后查看诊疗记录与结算。
- **学习辅助**：12 步新手教程、病例图鉴、检查通俗解读和可选临床提示。开启临床提示时，本班总分乘以 0.80；检查通俗解读本身不扣分。

## 运行游戏

### 在线

通过 HTTPS [进入网页](https://doctor-simulator.tianxiao0502.workers.dev/)，支持电脑和手机浏览器。无需安装客户端。

### 本地与离线

如已有授权的完整项目副本，可直接双击根目录的 `index.html`，无需后端服务或重新编译。请保留目录结构，并使用支持 `WebAssembly` 和 `DecompressionStream` 的现代浏览器。

如浏览器限制本地文件访问，可从项目根目录启动静态服务器：

```sh
python3 -m http.server 8000 --bind 127.0.0.1
```

在浏览器中访问 <http://127.0.0.1:8000/>。

游戏进度保存在当前浏览器的本地存储中，不会跨设备或网站地址自动同步。更换浏览器、移动本地文件或清除站点数据后，原进度可能不可用。

## 项目结构

```text
.
├── index.html             # 唯一现役网页入口
├── web/                   # 浏览器运行时与界面
│   ├── runtime/           # WASM 宿主、存档、视口
│   ├── state/             # 状态投影、会话与操作队列
│   ├── ui/                # 病历、床位、菜单、交班与对话框
│   ├── features/          # 图鉴、音频、通知、技能
│   ├── styles/            # 样式与响应式布局
│   ├── assets/            # 运行资源
│   └── generated/engine.js # 内嵌压缩 WebAssembly
├── engine/                # Rust 引擎与构建脚本
├── database/              # 编译时的游戏数据
│   ├── departments/       # 专科病例、药品、检查
│   ├── shared/            # 共享目录与检验修订输入
│   ├── generated/         # 确定性生成的检查结果
│   └── manifests/         # 科室清单、稳定病例索引与冻结基线
├── tests/                 # 数据、WASM、辅助、真实浏览器、观察与旧版测试
├── tools/                 # 数据生成、制品校验与本机测试入口
├── docs/                  # 架构与持续审计文档
├── .github/workflows/     # GitHub Actions 测试工作流
└── wrangler.jsonc         # Cloudflare 静态托管配置
```

Rust 引擎负责诊疗资格、时间推进、患者状态和计分；网页负责状态展示、交互、存档持久化与视口适配。病例数据在编译时进入 WebAssembly，网页只需加载内嵌引擎，无需额外运行数据库。

进一步阅读：[架构说明](docs/architecture.md) · [病例与数据结构](database/README.md) · [测试指南](tests/README.md) · [持续审计日志](docs/continuous-audit-log.md)

## 开发与构建

开发需要 Python 3.11+、Rust 与 `wasm32-unknown-unknown` 编译目标。GitHub Actions 当前使用 Rust 1.100.1、Node.js 22 和 WABT 1.0.39。

在项目根目录执行：

```sh
rustup target add wasm32-unknown-unknown
python3 tools/validate_specialties.py
python3 engine/build.py
python3 tools/verify-engine-bundle.py
```

修改引擎或病例数据库后，需要由 `engine/build.py` 重新生成 `web/generated/engine.js`。请勿手工编辑其中的压缩 WASM 或来源信息。只修改前端界面或样式时，无需重建引擎。

各科室由科室清单注册。新增病例时，在对应科室维护数据，并在 `database/manifests/case-index.json` 末尾追加 `[病例 ID, null]`，保持原有病例索引顺序不变。检验生成结果由 `tools/build_simulated_labs.py` 维护，详见[数据库说明](database/README.md)。

## 测试

首次运行完整测试，需要安装 Node.js 22+、锁定的 Playwright 依赖、Chromium 及 WABT（`wasm-validate`、`wasm-objdump`）。现役和旧版测试使用各自的依赖锁。

```sh
npm --prefix tests ci --no-audit --no-fund
npm --prefix tests/legacy ci --no-audit --no-fund
(cd tests && npx --no-install playwright install chromium)
python3 tools/validate-local.py all --keep-going
```

`all` 运行标准现役与旧版回归。还可按需运行单独的测试组：

| 命令 | 用途 |
| --- | --- |
| `python3 tools/validate-local.py data` | 数据、生成器、目录、发布资源验证 |
| `python3 tools/validate-local.py rust` | 原生 Rust 测试 |
| `python3 tools/validate-local.py wasm` | 实际内嵌 WASM 规则、ABI 与回归 |
| `python3 tools/validate-local.py browser` | 真实 Chromium 交互与端到端测试 |
| `python3 tools/validate-local.py release-data` | 已冻结的发布数据基线核验 |
| `python3 tools/validate-local.py observations` | 行为对照和性能观察 |

GitHub Actions 分别验证已提交的发布包和独立重建的候选包，核对编译输入、实际 WASM、ABI 与兼容性，再运行现役测试。不以不同工具链产生的字节差异判定来源过期。源码与原生测试、历史版本测试也各有独立作业；候选包不会自动替换发布包。

更多测试入口与浏览器配置参数见[测试指南](tests/README.md)。

## 静态部署

授权部署环境可使用仓库现有的配置发布至 Cloudflare：

```sh
python3 tools/published_assets.py
npx wrangler deploy --config wrangler.jsonc
```

`wrangler.jsonc` 与 `.assetsignore` 共同限定静态发布资源；Rust 源码、数据库源文件、文档和测试不属于公开运行资源。旧版应用留存在 [`tests/legacy/`](tests/legacy/README.md)，不随现役游戏发布。

## 来源与许可

本项目源自 [tianxiao123456/Doctor_Simulator（值班医生模拟器）](https://github.com/tianxiao123456/Doctor_Simulator)。感谢 TianxiaOMO 及上游贡献者。

软件采用 **专有闭源许可协议（保留一切权利）**，版权所有 © 2026 TianxiaOMO。未经版权持有人事先书面许可，不得复制、修改、发布、分发或以其他方式使用软件。具体条款见 [LICENSE](LICENSE)。

部分模拟病例改编自以下数据集，经过中文改写或转换为游戏病例结构，来源记录保留在病例中：

- [MentalBench（Hoyun Song 等，CC BY 4.0）](https://huggingface.co/datasets/hysong/MentalBench)
- [CMB（Apache 2.0）](https://github.com/FreedomIntelligence/CMB)
- [medical-o1-reasoning-SFT（Apache 2.0）](https://huggingface.co/datasets/FreedomIntelligence/medical-o1-reasoning-SFT)

上述第三方数据集继续适用各自的许可协议。
