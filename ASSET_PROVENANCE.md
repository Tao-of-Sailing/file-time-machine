# 非代码素材来源 / Asset Provenance

本表区分源码中的视觉资产、文档展示媒体以及运行测试时才动态生成的合成样本。版权与品牌边界见根目录 [LICENSE](LICENSE)、[NOTICE](NOTICE) 与 [NOTICE.md](NOTICE.md)。

| 文件或位置 | 来源、处理与用途 | 授权与公开状态 |
| --- | --- | --- |
| [鲸尾配图](reviewer/web/whale.png) | 原创 AI 生成的透明水彩图（`2022 × 778`），保留原文件中的 C2PA 内容凭证，用于书页空白装饰。 | 权利人确认可公开分发，随仓库按 **Apache-2.0** 开源（见 [NOTICE](NOTICE)）。 |
| [应用图标 PNG](reviewer/icons/icon.png) | 原创 AI 生成的暖色翻页书页图标（`1024 × 1024`），右下角含 `Tao.S + Z1` 落款。 | 权利人确认可公开分发；含品牌落款，归入 [NOTICE](NOTICE) 品牌标识保留范围（原样编译/官方包可用，外部修改分叉须替换图标）。 |
| [macOS 图标](reviewer/icons/icon.icns) | 从同款应用图标导出的多尺寸 `.icns` 资源。 | 沿用应用图标品牌保留条款。 |
| [Windows 图标](reviewer/icons/icon.ico) | 从同款应用图标导出，含 `16 / 20 / 24 / 32 / 40 / 48 / 64 / 96 / 128 / 256` 像素多倍率图层。 | 沿用应用图标品牌保留条款。 |
| [Antigravity 图标](integrations/antigravity/assets/icon.png) | Antigravity 插件清单引用的本地副本，与 `reviewer/icons/icon.png` 逐字节相同。 | 沿用应用图标品牌保留条款。 |
| [书页签章](reviewer/web/signature-primary.svg) | 「航道 Tao.S」锁定手写签字与《说文》小篆紧框竖印 `Z1` 矢量路径。 | **All Rights Reserved**（[NOTICE](NOTICE) 品牌保留条款；`Z1` 篆字轮廓遵循 SIL OFL 1.1，见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)）。 |
| [面板亮色签章](integrations/file-time-machine/launcher.html) | Base64 内联 SVG，解码后与 `signature-primary.svg` 相同。 | 沿用签章品牌保留条款。 |
| [面板暗色签章](integrations/file-time-machine/launcher.html) | 同一品牌签章的暗底反色稿，解码后 SHA-256 为 `50353ad3efb163ba68885bc07db81c8254da0cecded3c8f10f3e002a0b062929`。 | 沿用签章品牌保留条款。 |
| [书页界面](reviewer/web/index.html)与面板内联图形 | 源码手写 SVG 线条、状态符号与 CSS 绘图，未附第三方图标库。 | 随源码按 **Apache-2.0** 开源。 |
| [中英双语 Hero 主视觉图](docs/media/hero-file-time-machine.jpg) / [中文版](docs/media/hero-file-time-machine.zh-CN.jpg) | 基于真实 Tauri WKWebView 书页与侧栏实窗截取、「清风手札」水彩底纹、锁定 `L1` / `Tao.S + Z1` 签章与 4 套 SIL OFL 1.1 字体渲染（`2400 × 1600`，`625 KB` / `619 KB`，已清 EXIF），画面仅含合成测试样本。 | 原创项目展示主图（含品牌标识元素，适用 [NOTICE](NOTICE) 品牌政策）。 |
| [中英双语演示动图](docs/media/demo-file-time-machine-en.gif) / [中文版](docs/media/demo-file-time-machine-zh.gif) | 由 [tests/desktop_views.py](tests/desktop_views.py) 在隔离账户中运行真实 Tauri WKWebView 截取的 4 帧实窗流程，分别配英文/中文顶部步骤条（`1080 × 708`，`~6.5s`，`646 KB` / `656 KB`），仅含合成测试数据。 | 原创项目文档展示媒体，随仓库文档公开（不含私人路径或真实用户数据）。 |
| [实窗展示截图](docs/media/trace-matrix.png)、[书页差异](docs/media/book-diff.png)、[图片对比](docs/media/picture-diff.png)、[侧栏三视图（英文标注）](docs/media/panel-trio-en.png) / [（中文标注）](docs/media/panel-trio-zh.png) | 同次隔离实窗测试截取的 `1280px` 宽实窗截图及 `350px` / `512px` 亮暗聊天面板中英分语标注拼图，全部使用程序生成的合成样本，已清除 PNG 文本元数据块。 | 原创项目文档展示媒体，随仓库文档公开（合成测试数据，不代表真实科研观测）。 |
| [书页用例](tests/desktop_views.py) | 运行时程序生成两版合成日落 PNG、虚构沿海观测文本、潮位 CSV、长行及 9 轮修改。 | 仅用于功能验证与演示，不得当作真实科研观测或用户案例。 |
| [协议用例](tests/antigravity_desktop.py)、[上下文用例](tests/panel_context.py)、[存储用例](reader/tests/storage.rs)及测试套件 | 固定示例标识、合成任务事件、占位文本、临时目录及稀疏大文件（10 GB 仅表示逻辑长度，不代表写入等量正文）。 | 仅作合成测试；仓库不含真实用户快照、聊天记录或本机账户信息。 |

全部仓库内二进制图片、图标与动图的逐文件 SHA-256 摘要均登记在 [scripts/verify.py](scripts/verify.py) 的 `ASSETS` 字典中；替换任何资源时须同步更新本清单与校验摘要。仓库未随附三维模型、音视频、第三方字体文件或真实科研数据。应用界面通过 CSS 使用本机系统字体（`Songti SC`、`STSong`、`SimSun`、`PingFang SC`、`Microsoft YaHei`、`Georgia`、`Times New Roman`、`Menlo`、`Consolas` 及系统默认字体）；跨仓引用的横幅与签章所用 5 套 SIL OFL 1.1 开源字体致谢见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
