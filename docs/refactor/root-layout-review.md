# 根布局独立复审 · 未跟踪残留保护
基线 e79e529c1240e73b2e666378df571be905e51059，根迁移 596113ff0cb0ad204826d29bc74cb31e82f921ec。读取精确Git对象并在自己的archive/worktree上测试，不读取其他代理未提交内容。用户批准的158个tracked非运行素材删除保持不变；不删除未跟踪本地文件，无远端推送或CI。

## 迁移范围独立实证
- 根6文件与7目录准确。158项素材删除全等批准清单：frames 67、keyframes 29、lc2 58、根WAV/MP4 4；54,868,441逻辑字节、154唯一blob。原tracked文本媒体路径扫描仅命中旧.assetsignore目录排除，活跃HTML/CSS/JS及解压WASM无这些引用。
- 46搬迁＝17根运行资产/脚本＋29完整legacy项目；仅两CSS相对PNG路径及旧版README路径调整，其余blob相同。两张运行PNG、LICENSE、旧ZIP、数据库、engine/src原样。旧engine.js与web/generated/engine.js精确同blob，raw WASM SHA256 9ec40ced5b9f0fefc1ed53fdd8d459e75b42f39548377f02c6e1356b45faa7d8。
- 自写HTML/CSS解析和实际D2审计在两个独立archive的闭包均38，映射后集合全等，JS/CSS顺序逐项一致，两PNG相对引用有效；D2原8个负例均通过。原作者2次构建、file/localhost smoke另有证据，此复审不额外启动重型编译或浏览器。

## 复现残留保护问题与TDD
596113f删除tracked旧目录后同时删除.assetsignore的legacy/frames/keyframes/lc2排除，.gitignore旧legacy依赖/诊断规则被新路径替代。干净archive不受影响，但用户仍有未跟踪残留。合并到统一52f4e93时，整合者实际确认旧未跟踪legacy/node_modules被暴露；不删除这类文件。
- RED：私有fixture留置10个旧路径文件，git add -n -A实际列出全部会被stage（没有真正stage）。
- 单独发布负例：38干净资产之外，实际list_assets还纳入frames/local-frame.jpg、keyframes/local-preview.jpg、lc2/local-contact.jpg、legacy/local-notes.txt四份合成文件；既有D2 audit正确拒绝，这不表示已远端公开。
- 最小修复：.assetsignore重加上述四目录，保持*.wav/*.mp4已有排除；.gitignore保留tests/legacy新规则，追加退役根legacy/、frames/、keyframes/、lc2/和四个精准根素材名称。未恢复tracked旧目录/文件，也未删除残留。
- GREEN：项目布局4/4、D2负例8/8；同私有fixture真实dry-run不stage全部10项，git check-ignore逐项确认，实际发布集合与clean相同，fixture内容逐字节保留。真实clean closure与迁移版38资产JSON逐字节一致。测试只复制tracked web资源，未来合法新增运行文件仍可验证洁净/有残留发布集合相等，不固定永远38。

## 后续整合路径合同
- build.py仅生成web/generated/engine.js并创建目录；tests/support/wasm.cjs、wasm-compat.py、verify-generated-local.py等现默认新路径。现有CI verify diff、artifact path、递归语法、legacy cwd/诊断上传已更新，未触发CI。原远端workflow依然使用既有旧版依赖NODE_PATH（已改tests/legacy/node_modules），本轮不改变或删校验；E1实际本地现役依赖与runner独立。
- C1/C2新tests使用共享WASM helper，新测试在tests/local-suites.json对应组唯一注册；C1 engine-action-eligibility.cjs属wasm组。旧response/save/RNG Golden仅允许明确新增C1 missingCodes。显式--bundle可指向任意已授权的本地实包。
- U稳定码接入应在web/ui/workflow.js、tutorial.js、presentation.js等真实拆分模块，旧screens.js仅迁web/ui/initialize.js而非根alias。真实index顺序以及file/HTTP入口保持。
- P2投影应在web/state/view-state.js、web/runtime/engine-host.js等责任文件，原browser.js/bridge.js已迁，不能恢复根入口；运行资源仅从index按classic顺序加载，由D2闭包验证新增资产。旧药库/通知/audio脚本在web/features，药物局部/全局名合同仍在web/ui/presentation。
- tests/legacy/保留旧版全部独立测试和快照，不纳入发布；最终统一分支需要实际本机验证，局部检查不代表远端部署。
