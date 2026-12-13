# 许可与版权边界说明 / License & Brand Scope

应用名为「文件时光机（File Time Machine）」，发布主体为 `Tao-of-Sailing`（航道 Tao.S）。

## 1. 原创代码、插件模板、测试与文档：Apache License 2.0

本仓库中的原创 Rust 核心与命令行源码（`reader/`）、Tauri 桌面审阅程序与前端页面（`reviewer/`）、Codex 与 Google Antigravity Desktop 插件模板及构建/校验脚本（`integrations/`、`scripts/`、`tests/`）、项目文档以及书页装饰图 [whale.png](reviewer/web/whale.png) 均采用 **Apache License 2.0** 开源（见根目录 [LICENSE](LICENSE) 与 [NOTICE](NOTICE)，`Copyright 2026 Tao-of-Sailing (航道 Tao.S)`）。

## 2. 品牌标识、签章与含签章应用图标：保留版权（All Rights Reserved）

依据 Apache License 2.0 第 6 条（商标与名称条款）及本项目明确声明，**航道 Tao.S** 相关品牌标识保留全部版权，不随 Apache-2.0 自动授予商标权、冒名使用权或独立商用再分发权，涵盖：

- `航道 Tao.S` / `Tao.S` 名称、`L1` 一气双帆标志与 `Z1`《说文》小篆竖印；
- 书页签章 [signature-primary.svg](reviewer/web/signature-primary.svg) 与聊天面板 [launcher.html](integrations/file-time-machine/launcher.html) 中的内联亮/暗签章；
- 右下角含 `Tao.S + Z1` 落款的应用图标（[icon.png](reviewer/icons/icon.png)、[icon.icns](reviewer/icons/icon.icns)、[icon.ico](reviewer/icons/icon.ico) 及 [Antigravity 插件图标](integrations/antigravity/assets/icon.png)）；
- 托管于 `Tao-of-Sailing/Tao-of-Sailing` 的项目横幅与通用署名 SVG。

**品牌素材使用政策（不造成官方背书误认）：**
- **允许情况：** 开发者或打包者可原样编译官方源码、原样镜像官方发布包，或在评测、教程、演示截图中展示上述画面与标识。
- **修改版要求：** 若基于本项目源码二次修改并向第三方发布衍生应用，请更换应用名称与图标，移除 `signature-primary.svg`、面板内联签章及含 `Tao.S` 落款的图标文件，避免与官方版本混淆。

## 3. 第三方组件、开源字体与预发布签名说明

- 本仓库 `LICENSE` 仅覆盖原创文件，不覆盖也不改变任何第三方组件的原有许可。目标平台涉及的 262 个 Rust 依赖（含 5 个 `MPL-2.0` crate）、Unicode 大小写折叠数据（Unicode License v3）、Windows 内嵌的 Microsoft Edge WebView2 Loader x64 以及横幅/篆印所用 5 套 SIL OFL 1.1 开源字体，完整索引与原文位置见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) 与 [ASSET_PROVENANCE.md](ASSET_PROVENANCE.md)。
- 预发布测试 ZIP 中，macOS 包采用本地 `ad-hoc` 签名（无 Apple Developer ID 证书与公证），Windows 包未经 Authenticode 正式代码签名；首次启动前请务必核对 `.sha256` 校验摘要并按文档说明处理系统安全提示。
