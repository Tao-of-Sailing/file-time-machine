<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/banners/banner-file-time-machine-dark.png" />
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/banners/banner-file-time-machine-light.png" />
    <img alt="文件时光机 file-time-machine · 航道 Tao.S" src="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/banners/banner-file-time-machine-light.png" width="100%" />
  </picture>
</p>

# file-time-machine

**跨 Codex 与 Google Antigravity Desktop 的本机文件历史、对话时间线与书页差异审阅工具。**

**文件时光机（`file-time-machine`，`v2.2.0-preview.4`）** 由共享 Rust 核心、Tauri 跨平台桌面窗口以及双宿主插件（MCP、Lifecycle Hooks、Skills）组成：

- **同一工程跨双客户端共享本机历史：** 同一台电脑上的 Codex 与 Antigravity Desktop 共用外置历史库，支持按工程开启自动记录与按单会话暂停。
- **按文件内容散列识别真实变化：** 以 SHA-256 摘要判断净变化，无净变化时跳过保存；在源工程之外留存检查点、文件原始字节与任务来源。
- **聊天侧栏与独立书页窗口联动：** 侧栏提供时间线与文件地图，点选即由独立书页窗口按文件或按路径追踪变更、溯源移动，并双栏对照原文与图片差异。
- **双平台预发布安装包：** **[下载 `v2.2.0-preview.4`（macOS Apple 芯片与 Windows x64 单入口 ZIP）](https://github.com/Tao-of-Sailing/file-time-machine/releases/tag/v2.2.0-preview.4)** *（预发布版本，含 ad-hoc / 未签名说明，请见下方验真与首次打开步骤）*

[![航道 Tao.S](https://img.shields.io/badge/%E8%88%AA%E9%81%93-Tao.S-C88A3B?style=flat-square&labelColor=1D2F38)](https://github.com/Tao-of-Sailing)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-586B72?style=flat-square&labelColor=1D2F38)](LICENSE)
[![Rust + Tauri](https://img.shields.io/badge/Core-Rust_%2B_Tauri-5C95A8?style=flat-square&labelColor=1D2F38)](#从源码构建与自检)
[![Codex + Antigravity](https://img.shields.io/badge/Hosts-Codex_%2B_Antigravity-5C95A8?style=flat-square&labelColor=1D2F38)](#功能范围与数据边界)
[![Release v2.2.0-preview.4](https://img.shields.io/badge/Pre--release-v2.2.0--preview.4-5C95A8?style=flat-square&labelColor=1D2F38)](https://github.com/Tao-of-Sailing/file-time-machine/releases/tag/v2.2.0-preview.4)

[English](README.md) | **简体中文**

**源码新增双语界面 · `2.3.0-preview.1`**

在首页鲸尾上方选择**简体中文**（默认）或 **English**，也可以点击两个聊天侧栏页脚的地球图标。应用和两个面板共用本机偏好。自动标题跟随任务语言。切换界面不会翻译任务、手动标题、路径、笔记、图片和原文，也不会调用在线翻译或额外消耗模型 Token。[自动构建与草稿审核](docs/BUILDING.md)

---

![文件时光机宣传主视觉图：展示 Tauri 双栏书页差异窗口与深色对话侧栏时间线联动](docs/media/hero-file-time-machine.zh-CN.jpg)

*产品主视觉总览：基于真实 Tauri WKWebView 窗口与聊天侧栏截取拼合（`v2.2.0-preview.4`，全部内容为 [`tests/desktop_views.py`](tests/desktop_views.py) 程序生成的合成测试数据）。*

### 实窗功能演示（真实 WKWebView 截取）

![文件时光机真实 Tauri WKWebView 窗口演示：项目线索矩阵、第 08 与 09 轮原文双栏差异、跳转下一处差异与潮位图片分界对照](docs/media/demo-file-time-machine-zh.gif)

*6.5 秒带中文分步标注的实窗流程演示（`1080 × 708`，`656 KB`）：`1/4` 项目线索矩阵（选中第 09 轮与 `观测/十二月.md`）→ `2/4` 双栏书页比较突出 `09:25 → 09:40` 变化 → `3/4` 点击「下一处」定位到第 `2 / 5` 处变更 → `4/4` 切换 `图件/潮位.png` 分界拖动对照。**样本说明：** 画面中的文件、潮位文字与日落图片均为程序生成的合成功能测试数据，不代表真实科研观测或个人历史记录。高清大图：[项目线索](docs/media/trace-matrix.png) · [原文双栏](docs/media/book-diff.png) · [图片对比](docs/media/picture-diff.png) · [聊天侧栏三视图](docs/media/panel-trio-zh.png)。*

---

## 功能范围与数据边界

| 用户提供的输入 | 文件时光机的输出 |
| --- | --- |
| 用户主动开启的本地工程目录、目录内可读取的文件，以及 Codex / Antigravity 宿主提供的工程与任务上下文 | 存放于源工程之外的本机历史库（检查点、SHA-256 内容对象、轮次元数据、移动关联与只读图文差异） |
| 手动命令行操作（`ftm snapshot` / `ftm diff`）或桌面窗口浏览 | 可复现的本地检查点、纯文本差异输出与源工程只读审阅 |

### 系统结构

```mermaid
flowchart LR
  CX["Codex 桌面端<br/>(MCP + Hooks + 面板)"] --> CORE["ftm-reader / ftm-review<br/>(共享 Rust 核心)"]
  AG["Antigravity Desktop<br/>(MCP + Hooks + Skill)"] --> CORE
  CLI["命令行入口 (ftm)"] --> CORE
  CORE --> STORE["源工程外历史库<br/>(检查点 + SHA-256 内容对象)"]
  STORE --> BOOK["Tauri 书页审阅窗口<br/>(只读线索与图文比较)"]
```

### 聊天侧栏面板（亮暗双色与文件地图）

<p align="center">
  <img src="docs/media/panel-trio-zh.png" alt="真实 WKWebView 截取的聊天侧栏面板：350px 浅色时间线、350px 深色时间线与 512px 深色文件地图" width="100%" />
</p>

*真实 WKWebView 截取的聊天侧栏三视图（`350px` 浅色时间线、`350px` 深色时间线、`512px` 深色文件地图，使用合成测试数据）。点击任意轮次或文件可直接打开独立书页窗口定位到对应差异。*

### 诚实边界与安全约定

- **源工程严格只读：** 审阅历史与查看差异不会写入源工程。存储清理与卸载仅在用户二次确认（并可选先校验备份）后操作外置历史库或宿主插件注册。
- **身份不明时拒绝误绑定：** 工程绑定依赖真实目录信号。新聊天若缺少可信身份，面板先保持中性等待，同时允许只读浏览本机已有历史，不猜测同名或最近目录。多根歧义、符号链接、敏感过滤项、超限文件（仅记录信息）与失联来源均会明确标示。
- **按任务边界记录，无需额外模型调用：** 自动记录以任务结束时的真实净变化为准，无净变化时不增加轮次；并发编辑导致归属不明时如实保留未知状态。
- **非云同步或任意恢复工具：** 全部数据仅存于本机。删除前未曾留存原文的文件（或因超限/敏感规则跳过的文件）无法凭空恢复；历史库可能包含工程正文，请按项目数据级别妥善保护。
- **界面语言与插件接入方式：** 已发布的 `v2.2.0-preview.4` 提供简体中文。本次源码新增英文界面。宿主插件依赖应用「连接与历史」页完成安装绑定，并须由用户本人审核 Hooks；请勿直接把 `integrations/` 下的源码模板复制到宿主目录当作已安装插件。

---

## 下载与首次打开（`v2.2.0-preview.4` 预发布）

预发布 ZIP 解压后各自仅含一个原生应用入口（macOS 为 `文件时光机.app`，Windows 为 `文件时光机.exe`），普通用户无需操作命令行即可完成双客户端接入。

| 平台 | 预发布归档（`v2.2.0-preview.4`） | 签名与验证状态 |
| --- | --- | --- |
| **macOS Apple 芯片（`arm64`）** | **[`file-time-machine-2.2.0-preview.4-macos-arm64-adhoc.zip`](https://github.com/Tao-of-Sailing/file-time-machine/releases/download/v2.2.0-preview.4/file-time-machine-2.2.0-preview.4-macos-arm64-adhoc.zip)**（[`.sha256`](https://github.com/Tao-of-Sailing/file-time-machine/releases/download/v2.2.0-preview.4/file-time-machine-2.2.0-preview.4-macos-arm64-adhoc.zip.sha256)） | 本地 `ad-hoc` 签名（无 Developer ID 证书与 Apple 公证）；已在 Apple 芯片 macOS 26.6 构建并实窗验证 |
| **Windows（`x64`）** | **[`file-time-machine-2.2.0-preview.4-windows-x64-unsigned.zip`](https://github.com/Tao-of-Sailing/file-time-machine/releases/download/v2.2.0-preview.4/file-time-machine-2.2.0-preview.4-windows-x64-unsigned.zip)**（[`.sha256`](https://github.com/Tao-of-Sailing/file-time-machine/releases/download/v2.2.0-preview.4/file-time-machine-2.2.0-preview.4-windows-x64-unsigned.zip.sha256)） | 未经 Authenticode 正式签名；已在 macOS 交叉编译并完成 PE/图标资源与 CRC 校验，`v2.2.0-preview.4` 待 Windows 实机复验 |

### 1. 核对下载包 SHA-256 摘要

**macOS（Zsh / Bash）：**
```zsh
shasum -a 256 -c file-time-machine-2.2.0-preview.4-macos-arm64-adhoc.zip.sha256
```

**Windows（PowerShell）：**
```powershell
$expected = (Get-Content file-time-machine-2.2.0-preview.4-windows-x64-unsigned.zip.sha256).Split()[0]
$actual = (Get-FileHash file-time-machine-2.2.0-preview.4-windows-x64-unsigned.zip -Algorithm SHA256).Hash.ToLower()
if ($actual -eq $expected) { "OK" } else { throw "SHA-256 mismatch" }
```

### 2. 首次启动与连接宿主

- **macOS（`ad-hoc` 签名提示）：** 解压后将 `文件时光机.app` 拖入 `/Applications`。因预发布版未经 Apple Developer ID 签名与公证，首次打开会触发 Gatekeeper 提示；请先点**取消**（不要关闭系统全局 Gatekeeper），再进入**系统设置 → 隐私与安全性**点击**仍要打开**（[Apple 官方说明](https://support.apple.com/zh-cn/102445)）。
- **Windows（未签名，需系统已具备 WebView2 运行时）：** 解压得到 `文件时光机.exe`，核对上述 SHA-256 摘要后再按需通过 SmartScreen 确认运行。
- **接入双客户端：** 打开应用后在连接页选择 Codex 与/或 Antigravity Desktop，按引导完成插件接入并由本人审核 Hooks，再到需要追踪的工程中开启自动记录。

---

## 从源码构建与自检

源码便携检查仅依赖 Python 3.11+ 标准库且无需联网。编译 Rust 核心与桌面窗口需要 Cargo、目标平台编译工具链与系统 WebView（初次拉取依赖需联网）。Node.js 仅用于运行面板单元测试。产品运行全程为原生 Rust/Tauri 程序，不调用 Python 或 Node.js。

建议在干净副本与隔离临时目录中运行开发测试，避免影响个人历史记录。

### Bash（Apple 芯片 macOS）

准备 Xcode 命令行工具、Rust、Python 3.11+ 与 Node.js：

```bash
python3 -B scripts/verify.py
work="$(mktemp -d)"
export CARGO_TARGET_DIR="$work/target"
node tests/i18n.cjs
node tests/panel.cjs
cargo test --locked --manifest-path reader/Cargo.toml
cargo run --locked --manifest-path reader/Cargo.toml --bin ftm -- --help
cargo run --locked --manifest-path reviewer/Cargo.toml -- --browse
```

### PowerShell（Windows x64 开发入口，待实机复验）

准备 Python 启动器、Rust、Visual Studio C++ 构建工具、Windows SDK、WebView2 与 Node.js：

```powershell
py -3.11 -B scripts/verify.py
$work = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$env:CARGO_TARGET_DIR = Join-Path $work "target"
node tests/i18n.cjs
node tests/panel.cjs
cargo test --locked --manifest-path reader/Cargo.toml
cargo run --locked --manifest-path reader/Cargo.toml --bin ftm -- --help
cargo run --locked --manifest-path reviewer/Cargo.toml -- --browse
```

### 手动验证两个检查点（Bash）

```bash
work="$(mktemp -d)"
export CARGO_TARGET_DIR="$work/target"
cargo build --locked --manifest-path reader/Cargo.toml --bin ftm
bin="$CARGO_TARGET_DIR/debug/ftm"
mkdir "$work/sample"
printf 'test1\n' > "$work/sample/obs.txt"
a=$("$bin" --store "$work/history" snapshot "$work/sample" --round-name 甲)
printf 'test2\n' > "$work/sample/obs.txt"
b=$("$bin" --store "$work/history" snapshot "$work/sample" --round-name 乙)
"$bin" --store "$work/history" diff "$a" "$b" obs.txt
```

### 从源码构建单入口预发布包

[`scripts/package.py`](scripts/package.py) 当前在 Apple 芯片 macOS 上运行。构建 Windows 目标需预装 `x86_64-pc-windows-gnullvm` 标准库，并将 LLVM-MinGW 工具目录加入 `PATH`（或在未追踪的本地配置 `scripts/build.local.json` 中指定，参考 [`scripts/build.example.json`](scripts/build.example.json)，严禁提交私有配置）。

```bash
work="$(mktemp -d)"
export CARGO_TARGET_DIR="$work/target"
cargo fetch --locked --manifest-path reviewer/Cargo.toml --target aarch64-apple-darwin
python3 -B scripts/package.py mac --fetch-notices --output "$work/mac"
cargo fetch --locked --manifest-path reviewer/Cargo.toml --target x86_64-pc-windows-gnullvm
python3 -B scripts/package.py windows --fetch-notices --output "$work/windows"
```

`--fetch-notices` 仅拉取缺失的上游许可原文并按固定 SHA-256 校验后写入 `第三方说明.zip`。构建会在 `reviewer/gen` 产生本地文件，请务必在临时工作副本中执行打包。

---

## 验证状态矩阵

完整基线命令、本轮实测记录、归档摘要与未验证项见 [`docs/VALIDATION.md`](docs/VALIDATION.md)。

| 目标 / 范围 | 当前状态 | 实测内容与边界说明 |
| --- | --- | --- |
| **macOS 26.6（`arm64`，Rust 1.100.1）** | **本机实测通过（`v2.2.0-preview.4`）** | `scripts/verify.py`、`tests/panel.cjs`（30/30）、`reader` 单元及 `storage`/`uninstall` 隔离套件、`tests/antigravity_desktop.py`、`tests/panel_context.py`、真实 WKWebView `tests/desktop_views.py`（`browse`/`book`/`preferences`/`panel`、原生全屏、1280×820 与 1080×700、350/512 侧栏）、`agy plugin validate --strict` 与 `audit_repo.py` |
| **Windows `x64`（`x86_64-pc-windows-gnullvm`）** | **已交叉构建与资源校验；`v2.2.0-preview.4` 待实机复验** | 已在 macOS 完成 release 交叉编译、GUI PE 子系统、中文版本资源、10 档 ICO、`WebView2Loader.dll` SHA-256、452 份内嵌许可与 ZIP CRC 校验。早期预览版曾由伙伴在 Windows 实机试用通过，但本次公开的 `v2.2.0-preview.4` 成品与 Windows 原生 PowerShell 构建仍待实机复验 |
| **双正式客户端交替接力（Codex ↔ Antigravity）** | **合成协议已验证；正式双端实操待复验** | `tests/antigravity_desktop.py` 已覆盖 Codex → Antigravity → Codex 接力、前序、去重、暂停与改名；同一临时目录在两款正式客户端交替修改仍待实机复验 |
| **分发签名与公证** | **未做商业分发签名** | macOS 归档为本地 `ad-hoc` 签名；Windows 归档未签名 |
| **Linux / Intel macOS（`x86_64`）** | **暂未支持 / 未测试** | 当前打包与桌面接入面向 Apple 芯片 macOS 与 Windows x64 |

---

## 许可、品牌边界与第三方声明

- **原创源码、插件模板、测试与文档（[LICENSE](LICENSE) · [NOTICE](NOTICE)）：** 采用 **Apache License 2.0**（`Copyright 2026 Tao-of-Sailing (航道 Tao.S)`），覆盖原创 Rust 核心、Tauri 审阅窗口、插件模板、构建/校验脚本、文档与水彩鲸尾图（`reviewer/web/whale.png`）。本协议仅覆盖仓库原创文件，不覆盖也不改变任何第三方依赖的原始许可。
- **品牌标识与签章保留版权（[NOTICE.md](NOTICE.md)）：** 依据 Apache-2.0 第 6 条，`航道 Tao.S` / `Tao.S`、`L1` 双帆标志、`Z1`《说文》小篆竖印、内嵌签章 SVG、含 `Tao.S + Z1` 落款的应用图标与项目横幅保留全部版权。允许原样编译官方源码、镜像官方发布包与展示评测截图；若二次修改并对外分发衍生应用，请更换产品名称与图标并移除品牌签章。
- **第三方组件与字体致谢：** 详见 [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)（262 项经目标构建核验的 Rust 依赖，含 5 项 `MPL-2.0` crate；Unicode License v3 大小写折叠数据；Microsoft Edge WebView2 Loader x64 分发说明；横幅与篆印所用 5 套 `SIL OFL 1.1` 开源字体致谢）及 [`ASSET_PROVENANCE.md`](ASSET_PROVENANCE.md)。

<details>
<summary><b>仓库目录结构</b></summary>

```text
file-time-machine/
├── reader/                    # 共享 Rust 核心、命令行（ftm）、MCP、Hooks 与隔离测试
├── reviewer/                  # Tauri 桌面书页审阅窗口、连接与卸载逻辑、图标与前端页面
├── integrations/              # Codex 与 Antigravity Desktop 插件模板及双平台打包脚本
├── scripts/                   # verify.py（离线源码检查）、package.py 与 build.example.json
├── tests/                     # 面板（30 项）、双端协议、会话上下文、WKWebView 实窗与卸载测试
├── third_party/               # Rust 依赖许可散列清单、Unicode 与 WebView2 许可原文
├── docs/                      # VALIDATION.md 与合成实窗演示素材
├── README.md / README.zh-CN.md
├── LICENSE / NOTICE / NOTICE.md
├── THIRD_PARTY_NOTICES.md
└── ASSET_PROVENANCE.md
```

</details>

---

## 交流与反馈

- **问题反馈、Windows / macOS 实机验证记录与工程建议：** 欢迎在本仓库提交 [**`file-time-machine/issues`**](https://github.com/Tao-of-Sailing/file-time-machine/issues)。
- **思路探讨与开放交流：** 欢迎移步 [**`Tao-of-Sailing` Discussions**](https://github.com/Tao-of-Sailing/Tao-of-Sailing/discussions)。

---

<table width="100%">
  <tr>
    <td align="left" valign="middle">
      <a href="https://github.com/Tao-of-Sailing">
        <picture>
          <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/logo/logo-icon-inverse.svg" />
          <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/logo/logo-icon.svg" />
          <img alt="航道 Tao.S" src="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/logo/logo-icon.svg" width="26" align="absmiddle" />
        </picture>
      </a>
      &nbsp;<strong>航道 Tao.S</strong> · 顺风轻舵，自然而为。 · <em>Light on the helm, moving with the wind.</em>
    </td>
    <td align="right" valign="middle" width="210">
      <a href="https://github.com/Tao-of-Sailing">
        <picture>
          <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/signature/signature-inverse.svg" />
          <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/signature/signature-primary.svg" />
          <img alt="Tao.S 航道签名" src="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/signature/signature-primary.svg" width="184" />
        </picture>
      </a>
    </td>
  </tr>
</table>
