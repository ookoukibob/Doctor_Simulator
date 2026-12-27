# Agent 文档入口与公开链接修正（2026-12-27 22:54）

## 1. 修改目标
明确 Agent 必读入口，修正公开仓库知识地图链接、文件计数及架构文档的历史引用。

## 2. 修改原因
清理历史文档后，知识地图包含仅本机可用的链接与旧文件计数，架构说明残留已删除的报告路径和过时 CI 描述。改用仓库相对路径或固定 Git 版本链接，保留历史证据而不依赖本机路径。

## 3. 修改内容
- `README.md`：新增 Agent 必读开发约定，链接规则、代码知识地图及变更记录目录。
- `docs/AGENT_CODE_MAP.md`：替换11个机器本地链接，修正耳鼻喉科误写的 Markdown 链接，并使三处标题锚点稳定对应既有的五个引用；区分 `a4bf5e1` 的308文件源码基线与本次待提交集合（268文件、8份文档），注明未重新扫描全部源码符号。
- `docs/architecture.md`：同步当前测试目录计数和四独立 CI 作业事实；原 R8/R9/P2 等历史文档转为固定 `a4bf5e1` 版本链接。

## 4. 影响范围
仅文档，无运行规则、数据库、测试代码、WASM/ABI、存档或发布资源变动，不需重建引擎。

## 5. 验证结果
- 实际解析现役 README、Agent 文档、架构、第三方声明及变更记录：31 个相对路径链接、38 个文档内标题锚点、5 个固定 Git 历史文档 blob 均核对通过；不再包含本机 `file:///home/…` 链接。
- `python3 tests/data/project-layout.py`：4/4 通过。`python3 tools/published_assets.py`：39/39 发布资源闭包通过。
- `python3 tools/verify-engine-bundle.py --bundle web/generated/engine.js`：实际来源指纹 `0040cc7e…`、3 imports/5 exports、view/start/restore 均通过。
- `python3 tools/validate-local.py all --list`：清单可解析，列出154条命令；未实际执行全量 Rust/WASM/Browser 套件，未触发远端CI（纯文档变更）。
- `git diff --check` 通过，无其他源码或生成制品变化。

## 6. 当前状态
- 文档修订及最小充分本机检查完成。当前文档批次尚未暂存、提交或推送。
