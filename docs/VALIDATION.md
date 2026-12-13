# 验证记录 / Validation Record

本文档明确区分 **历史交接基线** 与 **本轮公开发布实测**，避免混淆不同阶段与不同产物的验证范围。

---

## 一、历史交接基线（2026-12-13 · Codex 工程整理基线）

- 上游本地开发基线为 `2.2.0-preview.4`（本地提交 `ea7c610`，仅作来源区分，原研发仓库与私有历史不公开）。以前的内测与伙伴早期 Windows 试用不直接等同于本轮成品实测。
- 2026-12-13 交接时，在 Apple 芯片 Mac（macOS 26.6 / 25G72、Rust & Cargo 1.100.1、Python 3.13.17、Node.js 26.13.1、LLVM-MinGW 20261117 UCRT）对 109 文件独立交付副本完成以下验证：
  - `python3 -B scripts/verify.py` 通过（109 文件、2 插件、7 Hook 事件、262 目标依赖摘要）。
  - `node tests/panel.cjs` 30 项全通；`reader` 单元测试与 `storage`、`uninstall` 两组隔离套件通过；`reviewer` 10 项安装接入测试通过。
  - `agy plugin validate --strict --json integrations/antigravity` 返回 `findings: []`。
  - `tests/antigravity_desktop.py`、`tests/panel_context.py` 与 `tests/desktop_views.py`（1280×820、1080×700、原生全屏、350/512 面板与偏好隔离重开）通过。
  - Windows `x86_64-pc-windows-gnullvm` release 测试目标构建通过（`--no-run`），检查了 GUI 子系统、中文版本资源与 10 档 ICO，未上机运行。
  - 交接基线临时验证归档 SHA-256：macOS arm64 ZIP `d9b66d8e8021f8eaed0f90fe3d5bf22c735abe8b0bff497ec07b069a9d34586e`；Windows x64 ZIP `0ae90b18b15cf57f459ae6ffcbfebf3c5927485b67eade825f799264e479f424`（仅对应当时未含正式仓库链接与许可文件的本地基线产物，未发布）。

---

## 二、本轮公开发布实测（2026-12-13 · `v2.2.0-preview.4` 公开仓与 Pre-release）

### 1. 环境与改动范围
- 测试主机：Apple 芯片 Mac（macOS 26.6，Rust & Cargo 1.100.1，`aarch64-apple-darwin` & `x86_64-pc-windows-gnullvm`，LLVM-MinGW 20261117 UCRT，Python 3.13，Node.js，FFmpeg）。
- 相对历史基线的限定改动：补充 `LICENSE`（Apache-2.0）、`NOTICE`、`NOTICE.md`；将官方仓库链接同步为 `https://github.com/Tao-of-Sailing/file-time-machine`（`reader/src/mcp.rs`、`launcher.html`、`tests/panel.cjs`）并将 Codex `plugin.json` 作者统一为 `航道 Tao.S`；在桌面「更多」弹窗补充一行版本与许可信息；新增双语 `README.md` / `README.zh-CN.md`、5 套 SIL OFL 1.1 字体致谢与 5 个经校验的合成实窗展示媒体（`docs/media/*`）。所有核心引擎与协议模块保持零改动。

### 2. 本轮实测与复跑结果

| 检查项 | 命令与实测结果 |
| --- | --- |
| 离线源码与素材校验 | `python3 -B scripts/verify.py`：**PASS**（涵盖全部新增文档、`.gif`/`.png` 摘要、双插件版本一致性、7 Hook 事件与 262 目标依赖摘要）。 |
| 品牌与仓库审计 | `audit_repo.py`：**PASS**（0 warnings、0 errors；UTF-8 无 BOM、相对链接完整、零本机路径泄露）。 |
| 聊天面板测试 | `node tests/panel.cjs`：**PASS**（30 / 30 通过，覆盖更新后的仓库外链断言与亮暗签章）。 |
| Rust 核心与隔离测试 | `cargo test --locked --offline --manifest-path reader/Cargo.toml -j4`（隔离临时副本）：**PASS**（4 个单元测试 + `storage` 与 `uninstall` 隔离套件全通）。 |
| 官方清单校验 | 隔离 `HOME`/`CODEX_HOME` 下执行 `agy plugin validate --strict --json integrations/antigravity`：**PASS**（`findings: []`）。 |
| 双端合成协议接力 | `python3 -B tests/antigravity_desktop.py "$CARGO_TARGET_DIR/release/ftm-review"`：**PASS**（Codex → Antigravity → Codex 接力、前序、去重、纯讨论、暂停、改名与会话边界全通）。 |
| 原生窗口与双上下文 | `python3 -B tests/panel_context.py "$mac_zip"`：**PASS**（`antigravity.google/conversation_id` 与 `threadId` 首帧、迟到目录、多根与歧义保护通过）。 |
| 真实 WKWebView 窗口与双语展示素材 | `python3 -B tests/desktop_views.py "$CARGO_TARGET_DIR/release/ftm-review" "$shots" browse book preferences panel`：**PASS**（4 组场景全部 `QA PASS`，实测 1280×820、1080×700、原生全屏 1470×923、350/512 侧栏与图片对照）；基于本次实窗截取生成中英配对的 `2400×1600` Hero 主视觉（`hero-file-time-machine.jpg` / `hero-file-time-machine.zh-CN.jpg`）、中英分语标注侧栏三视图（`panel-trio-en.png` / `panel-trio-zh.png`）与中英双语步骤条演示动图（`demo-file-time-machine-en.gif` `646 KB` / `demo-file-time-machine-zh.gif` `656 KB`），并逐帧 `ffmpeg` 抽图目检无裁切与色带。 |
| 双平台单入口 Release 构建 | 隔离副本运行 `scripts/package.py mac --fetch-notices` 与 `scripts/package.py windows --fetch-notices`：**PASS**（macOS `arm64` 含 389 份 Rust 许可及 Unicode 原文；Windows `x64` 检查 GUI PE 子系统、中文资源、10 档 ICO、`WebView2Loader.dll` SHA-256 及 452 份 Rust 许可 + Unicode/WebView2 原文；上传归档采用 ASCII 安全命名，包内保留单一中文应用入口）。 |
| 线上页面与 Release 下载复验 | 发布后核验 `Tao-of-Sailing/file-time-machine` 公开仓库、亮暗横幅 raw URL（HTTP 200）、`gh release download v2.2.0-preview.4` + `shasum -a 256 -c` 校验通过，以及浏览器只读核验中英文首页渲染、动图与截图加载无断图。 |

### 3. 本轮公开发布产物摘要（`v2.2.0-preview.4` Pre-release）

| Release 资产文件（ASCII 命名，包内单入口） | 大小 | SHA-256 |
| --- | --- | --- |
| `file-time-machine-2.2.0-preview.4-macos-arm64-adhoc.zip`（内含 `文件时光机.app`） | `9,277,772` bytes | `b72b9393420041ec943a144868332b64c432536c922f536aeb99286b2752360f` |
| `file-time-machine-2.2.0-preview.4-windows-x64-unsigned.zip`（内含 `文件时光机.exe`） | `8,196,915` bytes | `ced90a850cdd51fe5eeb6ef75f1c6c5364b2fbfc7fd12939f4b74e88acdf8bca` |

---

## 三、待验证项（诚实边界）

1. **全新账户端到端安装与卸载实测：** 在干净 macOS 与 Windows 实机账户上，直接从 GitHub Release 下载上述 ZIP，完整复验首次解压、Gatekeeper / SmartScreen 安全确认、双端插件接入、Hooks 审核、离线重开、升级与卸载保留历史。
2. **双正式桌面客户端真实接力：** 在同一临时工程目录中用正式版 Codex 与正式版 Antigravity Desktop 交替修改同一文件，核验每轮仅记一次、前序与来源准确、首条消息前无身份等待以及单聊暂停恢复。
3. **Windows 实机与原生构建：** 早期预览版虽经伙伴在 Windows 实机测试通过，但本轮公开的 `v2.2.0-preview.4` Windows ZIP、PowerShell 原生构建、真实 WebView2 渲染与高 DPI 缩放仍待 Windows 实机复验。
4. **分发签名与公证：** macOS 当前为本地 `ad-hoc` 签名，Windows 当前未做 Authenticode 签名；正式版分发签名与 Apple 公证尚未配置。
5. **其他平台与极限规模：** 未验证 Linux、Intel macOS（`x86_64`）或超大规模工程性能表现。
