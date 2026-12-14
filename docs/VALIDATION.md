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

## 三、`2.3.0-preview.1` 双语、合规与国际首屏升级实测（2026-12-14 · `main` 主干与云端 CI）

### 1. 相对 `v2.2.0-preview.4` 的主要变更
- 合并 Codex 独立交付的 `2.3.0-preview.1` 双语架构（`codex/i18n-2.3` @ `4c2da18`）与 GitHub Actions 自动测试、双平台打包与草稿发布保护工作流（`.github/workflows/preview.yml`、`docs/BUILDING.md`）。
- **开源合规与商标边界（P0）：** 逐字节恢复 ASF 官方 Apache-2.0 `LICENSE`（SHA-256 `cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30`）并在 `scripts/verify.py` 锁定；将原 `NOTICE` / `NOTICE.md` 拆分为精简 `NOTICE` 与独立 `BRAND_POLICY.md`；英文公开显示名去风险切换为 **`PageWake`**（中文保留「文件时光机」，仓库名、插件 ID 与历史目录兼容不变）；新增 `third_party/MPL-2.0-SOURCES.txt`、`SECURITY.md`、`CONTRIBUTING.md`、脱敏 Issue 模板、`third_party/unbranded/` Apache-2.0 中性图标与 `scripts/verify.py --unbranded` / `tests/unbranded_fork.py` 无品牌分叉校验；在双平台 `第三方说明.zip` 完整打入项目级许可与 MPL-2.0 源码清单，并在桌面「关于」弹窗新增离线「许可与说明 / Licenses & notices」阅读器。
- **国际化与真实双语首屏（P1）：** 首次无偏好时按操作系统语言自动选择默认界面（中文系统默认简体中文，非中文系统默认 English；已保存偏好优先于系统默认）；使用隔离账户实测并重截纯英文合成样本（`coastal-notes` / `observations/december.md` `09:25 → 09:40` / `charts/tide.png`）与中文样本的真实 `2.3.0-preview.1` WKWebView 画面、中英配对 Hero、3 镜短动图（`467 KB` / `479 KB`，全帧抽图目检）与「英文界面保留中文原文」保真证明图（`en-preserves-zh.png`）；按痛点问句直切结构重写中英文 README 首屏、60 秒快速上手、五步排错与隐私数据流说明。

### 2. 本轮实测结果（严格区分五类证据）

| 验证类别 | 命令与实测结果 |
| --- | --- |
| **离线源码、许可与无品牌分叉** | `python3 -B scripts/verify.py`：**PASS**（148 文件、官方逐字 Apache-2.0 `LICENSE`、2 插件、7 Hook 事件、262 依赖摘要）；`python3 -B tests/unbranded_fork.py`：**PASS**（验证官方校验拒绝替换后资产、无品牌 `--unbranded` 模式全通）；`node tests/i18n.cjs`（4/4 **PASS**）；`node tests/panel.cjs`（34/34 **PASS**）；`agy plugin validate --strict`（`findings: []`）；`audit_repo.py`（0 warnings、0 errors）；去 AI 腔与隐私扫描 0 命中。 |
| **Rust 核心与安装逻辑测试** | `cargo test --locked --offline --manifest-path reader/Cargo.toml`：**PASS**（含新增 `parse_locale` 系统语言解析单测）；`cargo test --locked --offline --manifest-path reviewer/Cargo.toml`：**PASS**（8 passed、0 failed、2 ignored）。 |
| **原生 macOS WKWebView 与双语实窗** | 隔离账户实跑 `2.3.0-preview.1` WKWebView：验证 `LC_ALL=en_US.UTF-8` 默认启动英文 `PageWake`、`LC_ALL=zh_CN.UTF-8` 默认启动中文「文件时光机」、桌面「关于 → Licenses & notices」离线弹窗、英文界面打开中文工程原文零改动，以及 350px 亮/暗时间线与 512px 文件地图（14 组实窗图全部 `CAPTURE_PASS`）。 |
| **双端合成协议与上下文隔离** | `tests/antigravity_desktop.py`：**PASS**；`tests/panel_context.py`：**PASS**（覆盖 `en_US.UTF-8 → en`、`zh_CN.UTF-8 → zh-CN` 首次系统语言跟随、偏好覆盖、符号链接拒绝、多根与迟到目录保护）。 |
| **双平台单入口打包与包内许可** | 隔离临时副本运行 `scripts/package.py mac/windows --fetch-notices` 与 `scripts/check_preview.py mac/windows`：**PASS**（macOS `arm64` 验证 `codesign`、`lipo`、OS 语言双测、包内 `LICENSE` 官方 SHA-256 及全部项目/MPL 许可；Windows `x64` 验证 GUI PE、10 档 ICO、`WebView2Loader.dll` SHA-256 及内嵌项目/MPL 许可；`shasum -a 256 --check` 双方 **OK**）。 |
| **GitHub Actions 云端双平台 CI** | `workflow_dispatch`（Run `#49200041463`，`main` @ `fe40eb8`）4 项验证作业全绿：**PASS**——`Source and tests · macos-15`（2m41s）、`Source and tests · windows-2025`（1m28s，原生 MSVC `cargo test` 含 `storage`/`uninstall` 隔离套件）、`Build and verify both ZIPs`（7m15s，双平台打包 + `antigravity_desktop.py` + `panel_context.py` + SHA-256 核验）、`Test the packaged Rust runtime on Windows x64`（15s，在原生 `windows-2025` 上实跑交叉编译内嵌 `ftm-review.exe` 的启动、CLI、双 MCP 资源、系统语言跟随与跨端偏好持久化）；草稿发布保护按设计在手动运行中跳过。线上浏览器实景复验（`https://github.com/Tao-of-Sailing/file-time-machine` 与 `Tao-of-Sailing` 主页）：EN/ZH 全部图片加载 0 断图，GitHub 自动识别 `Apache-2.0 license`、`Contributing` 与 `Security` 标签。 |

### 3. 本地候选取证产物摘要（`2.3.0-preview.1` 隔离构建，待 CI 实跑与创始人审定后发布）

| 本地候选归档（ASCII 命名，包内单入口） | 大小 | SHA-256 |
| --- | --- | --- |
| `file-time-machine-2.3.0-preview.1-macos-arm64-adhoc.zip`（内含 `文件时光机.app`） | `9,362,502` bytes | `a8014055b8a923ce85a56950460dfd08e8cdb61b9998e389c50f664b8b504fe5` |
| `file-time-machine-2.3.0-preview.1-windows-x64-unsigned.zip`（内含 `文件时光机.exe`） | `8,277,552` bytes | `64efd823ccf8c98a62ca244c7ceb0102d32f7f2e96e5832f53829a030613f2c0` |

*(注：GitHub Actions 每次构建的 ZIP 因时间戳等差异可能产生不同散列，正式发布以最终发布页面公布的 `.zip.sha256` 为准。)*

---

## 四、待验证项（诚实边界）

1. **全新账户端到端安装与卸载实测：** 在干净 macOS 与 Windows 实机账户上，直接从 GitHub Release 下载最终 ZIP，完整复验首次解压、Gatekeeper / SmartScreen 安全确认、双端插件接入、Hooks 审核、离线重开、升级与卸载保留历史。
2. **双正式桌面客户端真实接力：** 在同一临时工程目录中用正式版 Codex 与正式版 Antigravity Desktop 交替修改同一文件（`09:25 → 09:40 → 09:50 → 10:00`），核验每轮仅记一次、前序与来源准确、首条消息前无身份等待以及单聊暂停恢复。
3. **Windows 实机图形界面与原生构建：** GitHub Actions `windows-2025` 可验证内嵌 `ftm-review.exe` 的 CLI 与双 MCP 协议，但干净 Windows 10/11 实机的真实 WebView2 窗口渲染、SmartScreen 首次打开、PowerShell 原生构建与高 DPI 缩放仍待实机复验。
4. **亮屏复验未改首帧回执的 Mac 正式包：** 需在亮屏交互会话中直接双击打开最终打包的 `文件时光机.app` 验证首帧回执与窗口响应。
5. **分发签名与公证：** macOS 当前为本地 `ad-hoc` 签名，Windows 当前未做 Authenticode 签名；正式版分发签名与 Apple 公证尚未配置。
6. **其他平台与极限规模：** 未验证 Linux、Intel macOS（`x86_64`）或超大规模工程性能表现。
