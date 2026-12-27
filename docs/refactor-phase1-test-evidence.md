# 第一阶段重构证据：现役测试基础设施

固定源码基线 d1df47b9eb2f9f78a28f43cb15d1e35710d5a0dd；本机 Node 26.15.1、Rust 1.99.1、Chromium 160.0.8195.19、Playwright 1.66.0。原 engine.js SHA-256 37d6d776e77d7c4f09a7cc35350809c3d274c05447a8f0d67d98bb0f5b74b015，解压 raw WASM SHA-256 182c1822fe54694465495b18229f7f70657a1698bad8363af87880089c04737b。测试只用进程内/隔离浏览器的游戏合成存档；不使用玩家现实存档。

## 行为等价证据

- 测试基础设施新增前，harness-isolation 和 browser-harness-isolation 以缺少工厂接口失败；随后真实 WASM 工厂通过 5/5（包括真实 browser.js 的 Node VM 适配器默认独立存储），实际离线 Chromium 测试通过独立 context、显式共享、完成动作等待和关闭隔离范围。故意拒绝一次持久化后活跃 Game、原始存档均不改变；固定随机源复现全开局。
- 九个现役 Node/WASM 脚本只迁移重复的 ABI/随机/存档/启动代码；原有病例期望、处置和断言保留。迁移前跑原版、迁移后按不同脚本顺序运行，全部通过。普通 9,472、替代 7,566（17,038项），四难度路线 4,328，三个完整机器报告**逐字节相同**：

| 报告 | 字节 | 前后均相同的 SHA-256 |
|---|---:|---|
| ordinary-feedback-matrix | 8,574,006 | 96527daf2427f3885ce78fa204c9877fbce04e5d7eb7cae274aa1ad8595d7e82 |
| alternate-feedback-matrix | 133,214 | 9a54e647692b722d0c4733043e961f9d22652922b61ff5f221b35d12d5244474 |
| treatment-routes --expect-fixed | 3,736 | c84491b74d00335b43925b176f191e0cc4f51b5152a1c0c281879d65e4a1f68f |

结构化反馈 2,164/2,164、事件时序8/8、playtest 3/3，危重救护两方向原断言全部绿。9/9现役真实浏览器脚本迁移统一 Chromium 启动/隔离上下文/等待 action sequence 后全部通过，另有新真实浏览器工厂隔离测试通过。未改变生产 JS、Rust、病例、计分、WASM 或 CI 配置。
- 工厂不是另写的引擎；实际 embedded WASM、实际 browser.js 和真实 HTML UI 分层保留。随机流/存档默认独立，只有冲突专区显式共享。现役依赖锁由本机 npm offline 真实生成并执行 npm ci，Playwright 1.66.0；legacy独立。

## 固定输入输出基线（后续重构/性能对照，不给当前已知缺陷背书）

命令 node tests/characterization-baseline.cjs --json /tmp/clinic-fixed-trace.json。固定随机字节21，easy psychiatry endless level2，连续等待下个事件至交班；两独立实例18步（start+17 wait）完整轨迹逐字段相同，case-index排序下1082个实际打包病例深比相同。报告包含每次行动、时间、患者状态/床位/危重倒计时、统计、通知、存档/回复的SHA、实际回复UTF8长度而非重新stringify估算。当前报告SHA d0e1b11961de8ecdc083eaea718fc04a9c9d31006010f63ca1574e1d6f2dc863。

| 时点 | 实际回复字节 | options再编码字节 | 非在床options字节 | 存档字节 |
|---|---:|---:|---:|---:|
| 开始，1020分钟 | 65,027 | 48,871 | 2 | 6,419 |
| 第15次等待，1875分钟 | 332,947 | 288,820 | 224,081 | 34,390 |
| 第17次等待，1920交班 | 350,708 | 304,705 | 239,966 | 36,266 |

首次空状态view实际回复5,696,513字节，观测WASM内存容量94,044,160字节。这些不代表网络流量、常驻内存或泄漏。候诊/活跃状态保持现有游戏语义，不宣称该纯等待策略可代表真人主动游玩。

## 图鉴性能基线

命令 node tests/encyclopedia-perf.cjs --json /tmp/clinic-encyclopedia-perf.json。实际 Chromium 160.0.8195.19，1366×850，预热3，sync 30×5、render20，单位毫秒。仅同步JS/DOM生成，不含合成绘制/真机触摸或网络。该轮在本机其他测试任务并行时测量；后续同机同负载交替比较更公平。

| 收藏 | 同步中位 / p95 | 渲染中位 / p95 | 按钮数 |
|---|---|---|---:|
| 0 | 0 / 0 | 0 / 0.10 | 0 |
| 220 | 0.42 / 0.70 | 2.40 / 4.60 | 220 |
| 1082 | 2.64 / 5.42 | 47.00 / 57.80 | 1082 |

具体测量报告SHA 2170912bf924c7f7696bd04925a27f4c7f156d2faf94e1de260d368c5b567ac9（每次计时会不同，不能作为固定性能期望）。尚未做图鉴或WASM消息优化；此文档提供后续 A/B 对照，而非已完成优化的宣称。

## 统一本机验证入口

python3 tools/validate-local.py all --list 显式展示各组；data、rust、build、wasm、auxiliary、browser、legacy，以及单独的 observations。缺测试、重复分类、未分类脚本、缺依赖均明确报错，不自动安装/调用远端 CI。测试说明见 tests/README.md。runner 索引当前全部28个必测根脚本和2个观测脚本，含 local-runner 分类测试2/2；合并其他代理新增脚本时须在 tests/local-suites.json 注册归属，不能靠无视新增脚本获得绿灯。Runner data 2/2（含1,082ID、66,486组合、实验报告生成散列相同）；native Rust 285/285；syntax 43/43 命令、auxiliary 7/7、wasm 11/11、legacy 3/3（51单测/12 E2E）。上述“命令”与业务断言数口径不同，不相加。

- 独立生成包校验实际通过：两全新目标目录重建得到上文同一 engine.js 和 WASM 指纹、解压与原始一致；在独立目录进行 debug wasm32 构建成功。wasm-compat.py 对正反控制和已提交实际包验证均通过。在此过程中没有替换项目 engine.js，未调用 GitHub Actions 或部署。
