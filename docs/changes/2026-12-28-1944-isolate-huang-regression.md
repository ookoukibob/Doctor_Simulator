# 隔离黄春风专项目标与随机并发患者（2026-12-28 19:44）

## 1. 修改目标
- 修复合并 PR #35 后 main 原生回归的偶发失败，保留黄春风真实开局、事件驱动处置、存档回读及四档难度计分断言。

## 2. 修改原因
- Main CI 307/308：`huang_ward_public_actions_return_report_and_score_across_difficulties` 在患者操作处报“请先开始值班”。独立 Mac 临时副本复现：困难难度 1140 分钟时黄春风仍为 active/stabilized，但两个不相关随机患者死亡，触发游戏既有的两例死亡值班失败规则。测试只处理目标患者，不能同时把随机分诊纳入预期成功路线。
- 仅隔离该测试夹具中的随机额外负担，保留真实 start 和三位开局患者断言；不取消生产的危重倒计时、死亡/失败或等待规则。既有跨患者事件和失败边界测试保留。

## 3. 修改内容
- `engine/src/tests.rs`：真实 campaign start 后断言开局共3人且第一个为目标病例；仅在本测试夹具保留该患者并停用后续随机到诊，不修改目标病例的时间、检查结果、诊疗动作、留观、计分、保存/恢复与结案断言；失败诊断保留对应动作、难度、阶段、分钟。
- `web/generated/engine.js`：测试源也是构建指纹的输入；执行正常构建并核验编译产物，没有手工编辑。

## 4. 影响范围
- 变更只涉及测试隔离与由此产生的 WASM 指纹；不修改临床、急诊科、6秒引导、真实随机患者规则、存档结构或 ABI；知识地图职责未变。

## 5. 验证结果
- 未修正的测试在重复运行中复现错误，诊断表明两位无关危重患者死亡导致 phase=fail；修正后独立运行100/100次目标测试通过。
- `cargo test --locked --offline`：308/308通过。`tools/validate-local.py data --keep-going`：7/7通过。
- `engine/build.py` 与 `tools/verify-engine-bundle.py`：通过；Rust 1.100.1，源码 SHA-256 5f51ab171b3fe88adcd1cb6e2fa93dad0be62cc12012b3dd4c2dd97bfa56473f，原始 WASM e976fd88129deb0bde78d70d67b9728373c133bd1c1602ae08bff85772ebaec8；编译指纹、ABI 3 imports/5 exports、view/start/restore 验证。
- 新生成包 `timing-wasm.cjs` 8/8；`engine-critical-transitions.cjs` 25场景171完整转换通过；`engine-action-eligibility.cjs --exact` 55控制项、48拒绝、223状态路径通过。
- 未在本轮重复完整浏览器/旧版与全部WASM矩阵，交由完整远程CI验收；全部通过前不合并。

## 6. 当前状态
- 修复准备完成，等待独立 PR 的 GitHub CI/Workers 验证。生产游戏规则保持不变。
