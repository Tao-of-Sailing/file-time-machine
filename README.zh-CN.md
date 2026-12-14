<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/banners/banner-file-time-machine-dark.png" />
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/banners/banner-file-time-machine-light.png" />
    <img alt="文件时光机 PageWake · 航道 Tao.S" src="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/banners/banner-file-time-machine-light.png" width="100%" />
  </picture>
</p>

# file-time-machine

**哪次 AI 任务改了这个文件？点开那一轮，看修改前后。**

**文件时光机（英文显示名 PageWake）** 是面向 **Codex** 与 **Antigravity Desktop** 的本机文件历史与书页审阅应用（单用一个客户端即可使用，同机同目录亦可共享历史）。在源工程外按内容散列留痕，无需先提交 Git。

**[macOS 下载（Apple 芯片）](#下载与首次打开)** · **[Windows 下载（x64）](#下载与首次打开)** · **[60 秒首次成功任务](#60-秒首次成功任务)** · **[隐私数据流与权限边界](#隐私数据流与权限边界)**

*预览版 `v2.3.0-preview.1` · 简体中文 / English 双语界面（首次跟随系统语言）· macOS Apple 芯片临时签名未公证 · Windows x64 未签名（待实机复验）*

[![航道 Tao.S](https://img.shields.io/badge/%E8%88%AA%E9%81%93-Tao.S-C88A3B?style=flat-square&labelColor=1D2F38)](https://github.com/Tao-of-Sailing)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-586B72?style=flat-square&labelColor=1D2F38)](LICENSE)
[![Rust + Tauri](https://img.shields.io/badge/Core-Rust_%2B_Tauri-5C95A8?style=flat-square&labelColor=1D2F38)](#系统结构与从源码构建)
[![Codex + Antigravity](https://img.shields.io/badge/Hosts-Codex_%2B_Antigravity-5C95A8?style=flat-square&labelColor=1D2F38)](#60-秒首次成功任务)
[![Preview v2.3.0-preview.1](https://img.shields.io/badge/Preview-v2.3.0--preview.1-5C95A8?style=flat-square&labelColor=1D2F38)](https://github.com/Tao-of-Sailing/file-time-machine/releases)

[English](README.md) | **简体中文**

---

![文件时光机 2.3.0-preview.1 宣传主视觉图：展示真实中文 Tauri 双栏书页差异窗口突出 09:25 改为 09:40 与深色对话侧栏时间线联动](docs/media/hero-file-time-machine.zh-CN.jpg)

*`2.3.0-preview.1` 真实中文 WKWebView 窗口与深色对话侧栏截取拼合（画面采用程序生成的合成测试样本）。*

### 三步实窗演示（真实中文 WKWebView 截取）

![文件时光机 2.3 真实中文 WKWebView 窗口三步演示：项目线索矩阵、第 08 与 09 轮原文双栏差异 09:25 改为 09:40、以及潮位图片分界对照](docs/media/demo-file-time-machine-zh.gif)

*6 秒中文实窗流程演示（`1080 × 708`）：`1/3` 项目线索矩阵（选中第 09 轮与 `观测/十二月.md`）→ `2/3` 双栏书页比较突出 `09:25 → 09:40` 变化 → `3/3` 切换 `图件/潮位.png` 分界拖动对照。**样本说明：** 画面中的文件、潮位文字与日落图片均为程序生成的合成功能测试数据，不代表真实科研观测或个人历史记录。高清大图：[项目线索](docs/media/trace-matrix.png) · [原文双栏](docs/media/book-diff.png) · [图片对比](docs/media/picture-diff.png) · [聊天侧栏三视图](docs/media/panel-trio-zh.png)。*

---

## 下载与首次打开

预发布 ZIP 解压后各自仅含**一个原生应用入口**，普通用户无需操作命令行即可完成 Codex 或 Antigravity Desktop 接入。请前往 **[GitHub Releases 页面](https://github.com/Tao-of-Sailing/file-time-machine/releases)** 获取对应版本归档与 `.sha256` 校验文件：

| 平台 | 单入口归档（`2.3.0-preview.1`） | 签名与验证状态 |
| --- | --- | --- |
| **macOS Apple 芯片（`arm64`）** | `file-time-machine-2.3.0-preview.1-macos-arm64-adhoc.zip`（附 `.sha256`，内含 `文件时光机.app`） | 本地 `ad-hoc` 签名（无 Developer ID 证书与 Apple 公证）；已在 Apple 芯片 macOS 构建并实窗验证 |
| **Windows（`x64`）** | `file-time-machine-2.3.0-preview.1-windows-x64-unsigned.zip`（附 `.sha256`，内含 `文件时光机.exe`，需系统 WebView2 运行时） | 未经 Authenticode 正式签名；已在 macOS 交叉编译并完成 PE/图标/许可校验，并在 GitHub Actions `windows-2025` 完成 CLI/MCP 冒烟；干净 Windows 实机图形界面复验待补 |

### 1. 打开前先核对 SHA-256 摘要

将官方 GitHub Release 下载的 `.zip` 与同名 `.zip.sha256` 置于同一目录：

**macOS（终端）：**
```zsh
shasum -a 256 -c file-time-machine-2.3.0-preview.1-macos-arm64-adhoc.zip.sha256
```

**Windows（PowerShell）：**
```powershell
$expected = (Get-Content file-time-machine-2.3.0-preview.1-windows-x64-unsigned.zip.sha256).Split()[0]
$actual = (Get-FileHash file-time-machine-2.3.0-preview.1-windows-x64-unsigned.zip -Algorithm SHA256).Hash.ToLower()
if ($actual -eq $expected) { "OK" } else { throw "SHA-256 mismatch" }
```

### 2. 首次启动与系统安全提示

- **macOS（`ad-hoc` 签名提示）：** 解压后保留 `文件时光机.app` 原名拖入 `/Applications`。因预发布版未经 Apple Developer ID 签名与公证，首次打开会触发 Gatekeeper 提示；请先点**取消**（切勿关闭系统全局 Gatekeeper），再进入**系统设置 → 隐私与安全性**点击**仍要打开**（[Apple 官方说明](https://support.apple.com/zh-cn/102445)）。若系统提示来源异常或恶意软件告警，请立即停止运行。
- **Windows（未签名）：** 核对上述 SHA-256 摘要后再运行 `文件时光机.exe`，审慎确认 SmartScreen 提示，不要关闭系统安全防护。
- **首次界面语言：** 未保存过语言偏好时，首次启动自动跟随操作系统语言（中文系统默认**简体中文**，非中文系统默认 **English**）。随时可在首页鲸尾上方或两款聊天侧栏底部的地球按钮切换，三处共用同一本机偏好。

---

## 60 秒首次成功任务

建议先在一个一次性空白目录体验完整流程。**只需接入你本机已安装的一款客户端**（Codex **或** Antigravity Desktop）：

1. **新建一次性测试目录**（例如 `demo-project`），创建 `demo.txt` 并写入：
   ```text
   会议时间 09:25
   ```
2. **接入客户端并本人审核 Hooks：** 打开文件时光机，在「连接与历史」页点选 Codex 或 Antigravity Desktop 完成接入引导，并**逐项亲自查看 Hooks 命令**后再信任/启用（`Codex 设置 → Hooks` 或 `Antigravity 自定义 → 已安装`）。
3. **开启自动记录（第 01 轮）：** 在该客户端打开 `demo-project` 并打开文件时光机侧栏。若新对话尚未识别目录，先发一条只读指令：
   > *只确认当前工作目录，不修改任何文件。*
   待面板显示项目名后点击**开启自动记录**，保存**第 01 轮（起始记录）**。
4. **让 AI 做一处明确修改（第 02 轮）：** 发送指令：
   > *只把 `demo.txt` 中的 `09:25` 改为 `09:40`，不修改其他文件。*
   任务完成后侧栏应仅新增**第 02 轮**（修改 1 个文件）。点开 `demo.txt`，左页 A 显示 `09:25`，右页 B 显示 `09:40`。
5. **验证无净变化不误记：** 发送：
   > *只解释刚才的改动，不要操作任何文件。*
   确认不会多出新轮次。*（可选：接入第二个客户端打开同一目录，将 `09:40` 改为 `09:50`，再回到第一个客户端查看连续共享的时间线。）*

### 五步常见排错自查

若 AI 修改完文件后侧栏没有新增轮次，请按顺序排查：

1. **尚未识别工程目录：** 面板是否仍停留在「等待连接项目」？在聊天发送一条只读指令或点击刷新；使用 Antigravity Desktop 时，确认当前窗口**仅挂载一个**本机目录。
2. **尚未完成插件接入：** 打开应用「连接与历史」页，确认对应宿主状态为**已注册 / 已连接**。
3. **Hooks 未经本人审核或被停用：** 核对宿主设置中的 Hooks 已启用（Codex 为 3 项，Antigravity Desktop 为 4 项）。
4. **项目未开启或当前聊天已暂停：** 核对面板顶栏状态，确保工程已开启自动记录且当前聊天未处于暂停态。
5. **无净变化或命中过滤/超限规则：** 若同一轮内把改动又改回原样，净变化为零，按设计跳过保存；以 `.` 开头的隐藏文件、敏感凭据、构建缓存目录及超限大文件会跳过或仅记录元信息（详见应用「存储管理 → 存储策略」）。

---

## 聊天侧栏与双语保真

<p align="center">
  <img src="docs/media/panel-trio-zh.png" alt="2.3.0 真实中文 WKWebView 截取的聊天侧栏三视图：350px 浅色时间线、350px 深色时间线与 512px 深色文件地图" width="100%" />
</p>

*`2.3.0-preview.1` 真实中文 WKWebView 侧栏三视图（`350px` 浅色时间线、`350px` 深色时间线、`512px` 深色文件地图，底部带地球语言切换按钮）。点击任意轮次或文件即直达独立书页差异窗口。*

### 切换界面语言绝不篡改项目原文

切换 **简体中文** 与 **English** 仅更新界面控件文本，不调用在线翻译、不额外消耗 AI Token，也绝不翻译或改写已保存的文件字节、轮次数、相对路径、任务原文或手工标题：

<p align="center">
  <img src="docs/media/en-preserves-zh.png" alt="英文 PageWake 界面打开中文合成测试项目时，完整保留中文工程名、文件路径、轮次标题与原文差异" width="92%" />
</p>

*双语保真实证：切换为英文 `PageWake` 界面后，中文项目名（`测试时光机`）、路径（`观测/十二月.md`）、轮次标题与差异正文（`早班船 09:25 离港 → 09:40`）均逐字保持原样。*

---

## 隐私数据流与权限边界

- **源工程严格只读：** 审阅历史、查看差异、存储统计与清理卸载均不会向源工程写入文件。
- **本机数据存放位置：**
  - macOS：`~/Library/Application Support/FileTimeMachineRecords`（检查点与内容对象）及 `~/Library/Application Support/FileTimeMachinePlugin/ui-language.json`（共享界面语言偏好）。
  - Windows：`%LOCALAPPDATA%\FileTimeMachineRecords` 与 `%LOCALAPPDATA%\FileTimeMachinePlugin\ui-language.json`。
  - 历史库留存工程原文与图片字节，请按项目源代码同等隐私级别妥善保护。
- **内置敏感与缓存过滤规则（`reader/src/filters.rs`）：** 自动跳过 `.` 开头的隐藏目录和文件（如 `.env*`、`.git`、`.ssh`）、常见私钥/证书/凭据文件名（`.pem`、`.key`、`.p12`、`auth.json`、`kubeconfig`、`id_rsa` 等）、常见构建与依赖目录（`node_modules`、`target`、`dist`、`build`、`venv`、`__pycache__` 等），以及基础 PEM 头部与凭据赋值内容启发式检测。**诚实边界：** 本程序**不会**完整解析任意 `.gitignore` 规则，也不能保证拦截所有自定义命名的敏感文件。
- **MCP 数据流透明声明：** 独立桌面应用本身不主动联网（仅在你手动点击作者/仓库外链时打开浏览器）。但当 AI 宿主在聊天中调用 MCP `review` 工具时，本工具会按请求把对应差异片段返回给当前活跃的 AI 客户端。
- **严格身份边界与非云备份定位：** 工程身份不明或多根歧义时拒绝猜测绑定。全部数据存于本机；删除前未曾留存原文（或因过滤/超限跳过）的文件无法凭空恢复。

---

## 验证状态矩阵

完整基线命令、产物摘要与待验证项见 [`docs/VALIDATION.md`](docs/VALIDATION.md)。

| 验证层级 / 范围 | 当前状态 | 实测证据与诚实边界 |
| --- | --- | --- |
| **离线源码、许可与无品牌分叉检查** | **本机实测通过（`2.3.0-preview.1`）** | `scripts/verify.py`（官方逐字 Apache-2.0 `LICENSE` SHA-256 + 262 依赖摘要 + 卫生检查）、`tests/unbranded_fork.py`（无品牌分叉通过）、`tests/i18n.cjs`（4/4）、`tests/panel.cjs`（34/34）、`reader` 与 `reviewer` 单元及隔离测试 |
| **macOS 原生 WKWebView 与双语实窗（`arm64`）** | **本机实测通过（`2.3.0-preview.1`）** | 隔离账户实测系统英文（`en_US.UTF-8`）与中文（`zh_CN.UTF-8`）首次启动、应用内离线「许可与说明」弹窗、英文界面保留中文原文实证、`tests/antigravity_desktop.py`、`tests/panel_context.py` 与亮屏窗口检查 |
| **双平台单入口打包与包内许可** | **本机 + CI 工作流校验** | macOS `arm64` 与 Windows `x64` 单入口 ZIP 均内置 `LICENSE`、`NOTICE`、`BRAND_POLICY.md`、`THIRD_PARTY_NOTICES.md`、`ASSET_PROVENANCE.md`、`MPL-2.0-SOURCES.txt` 及第三方原文；GitHub Actions 覆盖 `macos-15` 与 `windows-2025` |
| **干净 Windows 实机图形界面与双正式端接力** | **待实机复验** | 合成双端协议接力（Codex ↔ Antigravity）与 CI Windows CLI/MCP 运行时冒烟通过；干净 Windows 10/11 图形界面首装与两款正式客户端真实交替编辑仍待实机确认 |
| **商业代码签名与其他平台** | **暂未配置 / 暂不支持** | macOS 为本地 `ad-hoc` 签名未公证；Windows 未签名；暂不支持 Linux 与 Intel macOS（`x86_64`） |

---

## 系统结构与从源码构建

```mermaid
flowchart LR
  CX["Codex 桌面端<br/>(MCP + Hooks + 面板)"] --> CORE["ftm-reader / ftm-review<br/>(共享 Rust 核心)"]
  AG["Antigravity Desktop<br/>(MCP + Hooks + Skill)"] --> CORE
  CLI["命令行入口 (ftm)"] --> CORE
  CORE --> STORE["源工程外历史库<br/>(检查点 + SHA-256 内容对象)"]
  STORE --> BOOK["Tauri 书页审阅窗口<br/>(只读线索与图文比较)"]
```

源码便携检查仅依赖 Python 3.11+ 标准库且无需联网；产品运行全程为原生 Rust/Tauri 程序，不调用 Python 或 Node.js。GitHub Actions 自动构建、Windows 交叉打包与维护者草稿审核规程详见 **[`docs/BUILDING.md`](docs/BUILDING.md)**。

<details>
<summary><b>源码构建、测试与打包命令（Bash / PowerShell）</b></summary>

### Apple 芯片 macOS（Bash）
```bash
python3 -B scripts/verify.py
python3 -B tests/unbranded_fork.py
work="$(mktemp -d)"
export CARGO_TARGET_DIR="$work/target"
node tests/i18n.cjs
node tests/panel.cjs
cargo test --locked --manifest-path reader/Cargo.toml
cargo run --locked --manifest-path reviewer/Cargo.toml -- --browse
```

### Windows x64（PowerShell — 待实机复验）
```powershell
py -3.11 -B scripts/verify.py
py -3.11 -B tests/unbranded_fork.py
$work = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$env:CARGO_TARGET_DIR = Join-Path $work "target"
node tests/i18n.cjs
node tests/panel.cjs
cargo test --locked --manifest-path reader/Cargo.toml
cargo run --locked --manifest-path reviewer/Cargo.toml -- --browse
```

### 从源码构建单入口预发布包（Apple 芯片 macOS）
```bash
work="$(mktemp -d)"
export CARGO_TARGET_DIR="$work/target"
cargo fetch --locked --manifest-path reviewer/Cargo.toml --target aarch64-apple-darwin
python3 -B scripts/package.py mac --fetch-notices --output "$work/mac"
cargo fetch --locked --manifest-path reviewer/Cargo.toml --target x86_64-pc-windows-gnullvm
python3 -B scripts/package.py windows --fetch-notices --output "$work/windows"
```

### 仓库目录结构
```text
file-time-machine/
├── reader/                    # 共享 Rust 核心、命令行（ftm）、MCP、Hooks 与隔离测试
├── reviewer/                  # Tauri 桌面书页审阅窗口、连接与卸载逻辑、图标与双语前端
├── integrations/              # Codex 与 Antigravity Desktop 插件模板及双平台打包脚本
├── scripts/                   # verify.py（含 --unbranded 无品牌模式）、check_preview.py、package.py
├── tests/                     # 双语（4）、面板（34）、无品牌分叉、双端协议、WKWebView 实窗与卸载测试
├── third_party/               # Rust 许可清单、MPL-2.0-SOURCES.txt、Unicode/WebView2 原文与 unbranded/ 中性图标
├── docs/                      # BUILDING.md、VALIDATION.md 与经校验的合成实窗展示媒体
├── LICENSE / NOTICE / BRAND_POLICY.md / SECURITY.md / CONTRIBUTING.md
├── THIRD_PARTY_NOTICES.md / ASSET_PROVENANCE.md
└── README.md / README.zh-CN.md
```

</details>

---

## 许可、品牌政策与第三方声明

- **原创源码、插件模板、测试、鲸尾与中性占位图标（[`LICENSE`](LICENSE) · [`NOTICE`](NOTICE)）：** 采用 ASF 官方逐字 **Apache License 2.0**（`Copyright 2026 Tao-of-Sailing (航道 Tao.S)`），覆盖全部原创 Rust/Tauri 源码、插件模板、脚本、测试、文档、`reviewer/web/whale.png` 与 `third_party/unbranded/`。
- **品牌政策与非关联声明（[`BRAND_POLICY.md`](BRAND_POLICY.md)）：** 独立于源码许可，明确界定 **PageWake（文件时光机）** 与 **航道 Tao.S (`Tao.S`)** 的名称政策、品牌签章与含签章图标版权保留、与 Apple / OpenAI / Google / Microsoft 的非关联声明，以及第三方公开修改分叉替换中性素材并运行 `python3 -B scripts/verify.py --unbranded` 的方法。
- **第三方组件、MPL-2.0 源码与开源字体（[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) · [`third_party/MPL-2.0-SOURCES.txt`](third_party/MPL-2.0-SOURCES.txt) · [`ASSET_PROVENANCE.md`](ASSET_PROVENANCE.md)）：** 完整索引 262 项目标核验 Rust 依赖（含 5 项未修改上游 `MPL-2.0` crate 的 `crates.io` 源码归档链接与 SHA-256）、Unicode License v3 数据、Microsoft Edge WebView2 Loader x64 分发说明与 5 套 `SIL OFL 1.1` 字体致谢。所有项目与第三方许可均随安装包离线附带，且可在桌面应用内（**··· → 许可与说明**）离线阅读。

---

## 反馈、安全与参与贡献

- **问题反馈与平台实机回执（仅使用脱敏合成样本）：** 请在本仓库提交 [**`file-time-machine/issues`**](https://github.com/Tao-of-Sailing/file-time-machine/issues)。
- **安全漏洞私密上报：** 请按 [**`SECURITY.md`**](SECURITY.md) 使用 GitHub Private Vulnerability Reporting。
- **参与贡献与无品牌分叉：** 请先阅读 [**`CONTRIBUTING.md`**](CONTRIBUTING.md)。
- **思路探讨与开放交流：** 欢迎移步 [**`Tao-of-Sailing` Discussions**](https://github.com/Tao-of-Sailing/Tao-of-Sailing/discussions)。
- **协作署名：** 由维护者 [**Tao-of-Sailing**](https://github.com/Tao-of-Sailing) 与 **OpenAI Codex**（[`@codex`](https://github.com/codex)）及 **Google Antigravity**（GitHub Contributors 侧栏通过官方 [`@gemini-code-assist`](https://github.com/gemini-code-assist) 关联）协同开发与打磨。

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
