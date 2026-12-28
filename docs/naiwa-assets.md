# 奶蛙音效接口、公告维护

- 十张表情使用 web/assets/images/faces/naiwa-f0.png 至 naiwa-f9.png。仅在设置中选奶蛙皮肤时显示，临床规则不变。
- 用户已提供两份原声音效，独立的 laugh 和 hola 音频副本已放入 web/assets/audio/，在 web/features/audio.js 中配置 NAIWA_SFX_ASSETS 对应路径（相对于 index.html）。用户原始文件保持不变，仅进行轻微降增益及剪除 Hola 开头的少量静音。若以后缺失源文件，使用 null 配置以避免请求不存在文件。保留原有游戏音效，不修改 BGM。大笑同一通道重播、Hola 独立通道，可同时播放。二者遵守总音量和音效开关。
- 公告内容在 web/ui/dialogs.js 的 startupAnnouncement（id/title/items）和 web/ui/i18n.js 的 announcement.* 翻译键内。每次文档真正加载且读档成功后显示一次；返回菜单不再次显示。当前为用户确认的“震撼美味奶蛙公告”正式文案；250ms 印章确认，公告笑声循环独立通道，使用用户提供的大笑；确认时停止，浏览器自动播放受限时等待真实手势。

- 敲章音效为已接入的 CC0 Freesound 362624 单次敲击，资源与出处见 web/assets/audio/；离线字体及 OFL 许可见 web/assets/fonts/。
