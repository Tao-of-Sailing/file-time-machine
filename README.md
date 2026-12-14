<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/banners/banner-file-time-machine-dark.png" />
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/banners/banner-file-time-machine-light.png" />
    <img alt="file-time-machine · 航道 Tao.S" src="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/banners/banner-file-time-machine-light.png" width="100%" />
  </picture>
</p>

# file-time-machine

**Local-first file history, chat timeline, and book-spread diff viewer across Codex and Google Antigravity Desktop.**

**File Time Machine (`文件时光机`, `v2.2.0-preview.4`)** pairs a shared Rust core, a Tauri desktop reviewer, and native plugins (MCP, Lifecycle Hooks, Skills) for Codex and Antigravity Desktop:

- **Shared history across Codex and Antigravity Desktop:** Track the same local directory from both coding clients with per-project auto-recording and per-chat pause controls.
- **Content-hash change tracking stored outside the project:** Detect real net file changes via SHA-256 digests, skip rounds with zero net change, and record checkpoints, original bytes, and task provenance outside the source folder.
- **Linked chat sidebar and side-by-side book reviewer:** Switch between timeline and file map inside the chat sidebar, then open the standalone book window to trace files by identity or path, follow moves, and compare original text or images side by side.
- **Pre-release binaries:** **[Download `v2.2.0-preview.4` (macOS Apple Silicon & Windows x64)](https://github.com/Tao-of-Sailing/file-time-machine/releases/tag/v2.2.0-preview.4)** *(pre-release; ad-hoc / unsigned — see verification & first-launch steps below)*

[![航道 Tao.S](https://img.shields.io/badge/%E8%88%AA%E9%81%93-Tao.S-C88A3B?style=flat-square&labelColor=1D2F38)](https://github.com/Tao-of-Sailing)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-586B72?style=flat-square&labelColor=1D2F38)](LICENSE)
[![Rust + Tauri](https://img.shields.io/badge/Core-Rust_%2B_Tauri-5C95A8?style=flat-square&labelColor=1D2F38)](#build-from-source--verify)
[![Codex + Antigravity](https://img.shields.io/badge/Hosts-Codex_%2B_Antigravity-5C95A8?style=flat-square&labelColor=1D2F38)](#what-it-does--boundaries)
[![Release v2.2.0-preview.4](https://img.shields.io/badge/Pre--release-v2.2.0--preview.4-5C95A8?style=flat-square&labelColor=1D2F38)](https://github.com/Tao-of-Sailing/file-time-machine/releases/tag/v2.2.0-preview.4)

**English** | [简体中文](README.zh-CN.md)

**Bilingual interface in source · `2.3.0-preview.1`**

Choose **简体中文** (default) or **English** above the whale on the home screen, or select the globe in either chat panel. The app and panels share one local setting. Switching language leaves tasks, titles, paths, notes, images and file contents alone. Titles use the task language. There is no translation service or extra model call. [Automated builds and draft review](docs/BUILDING.md)

---

![File Time Machine editorial product hero showing the Tauri side-by-side book diff spread paired with the linked dark chat sidebar timeline using synthetic coastal test fixtures](docs/media/hero-file-time-machine.jpg)

*Editorial overview pairing real WKWebView captures of the standalone book diff window and linked chat sidebar (`v2.2.0-preview.4`, Simplified Chinese UI with synthetic test data from [`tests/desktop_views.py`](tests/desktop_views.py)).*

### Interactive Walkthrough (Real WKWebView Capture)

![6.5-second English-annotated real Tauri WKWebView walkthrough showing the project trace matrix, Round 08 vs 09 side-by-side text diff, next-change jump, and split-slider image diff](docs/media/demo-file-time-machine-en.gif)

*6.5-second walkthrough with English step captions (`1080 × 708`, `646 KB`): `1/4` Project Trace Matrix (Round 09, `观测/十二月.md`) → `2/4` side-by-side book diff highlighting `09:25 → 09:40` → `3/4` jumping to the next change (`2 / 5`) → `4/4` split-boundary image diff on `图件/潮位.png`. **UI & fixture note:** `v2.2.0-preview.4` renders a Simplified Chinese interface; all displayed files, dates, and sunset images are programmatically generated synthetic test data, never real research observations or user history. Full-resolution views: [Trace Matrix](docs/media/trace-matrix.png) · [Book Diff](docs/media/book-diff.png) · [Image Diff](docs/media/picture-diff.png) · [Chat Side Panel Trio](docs/media/panel-trio-en.png).*

---

## What It Does & Boundaries

| You Provide | What File Time Machine Produces |
| --- | --- |
| A local project directory you explicitly enable, readable files inside it, and host task/workspace signals from Codex or Antigravity Desktop | An external history store (outside the source project) holding checkpoints, SHA-256 content objects, round metadata, move links, and read-only text/image diffs |
| Manual CLI commands (`ftm snapshot`, `ftm diff`) or desktop reviewer navigation | Reproducible local snapshots, plain-text diffs, and read-only inspection without modifying source files |

### Architecture Overview

```mermaid
flowchart LR
  CX["Codex Desktop<br/>(MCP + Hooks + Panel)"] --> CORE["ftm-reader / ftm-review<br/>(Shared Rust Core)"]
  AG["Antigravity Desktop<br/>(MCP + Hooks + Skill)"] --> CORE
  CLI["Manual CLI (ftm)"] --> CORE
  CORE --> STORE["External History Store<br/>(Checkpoints + SHA-256 Objects)"]
  STORE --> BOOK["Tauri Book Reviewer<br/>(Read-Only Trace &amp; Diff)"]
```

### Chat Side Panel & Image Diff

<p align="center">
  <img src="docs/media/panel-trio-en.png" alt="Chat side panel rendered in WKWebView across 350px light timeline, 350px dark timeline, and 512px dark file map views with English labels using synthetic test fixtures" width="100%" />
</p>

*Real WKWebView captures of the chat side panel (`350px` light timeline, `350px` dark timeline, `512px` dark file map) using synthetic test fixtures. Click any file or round to open the standalone book reviewer directly at that comparison.*

### Scope & Honesty Notes

- **Read-only source directory:** Reviewing history never writes into the tracked project. Storage cleanup and uninstall routines only affect the external history store or plugin registrations after explicit confirmation and optional verified backup.
- **Strict identity boundary:** Project binding relies on a verified real workspace path. When a new chat lacks trusted identity, the panel waits neutrally while allowing read-only browsing of existing local history. Multi-root ambiguity, symlinks, ignored/sensitive filters, oversized files (metadata-only above limits), and disconnected sources are surfaced rather than guessed.
- **Task-boundary recording with zero extra model calls:** Recording triggers at task boundaries and skips saving rounds with zero net content change. Attribution stays marked as unknown whenever concurrent edits cannot be assigned unambiguously.
- **Not a cloud backup or arbitrary recovery tool:** Everything stays on the local machine. Deleted files whose original bytes were never saved before deletion (or skipped due to size/filter limits) cannot be reconstructed. Because history objects may contain sensitive project contents, protect the external history directory with the same care as your project files.
- **Language & plugin installation scope:** The downloadable `v2.2.0-preview.4` has a Chinese UI. This source revision adds English. Host plugins require user-confirmed setup and explicit user review of lifecycle Hooks through the app's Connections view; do not copy raw templates under `integrations/` manually as installed plugins.

---

## Download & First Launch (`v2.2.0-preview.4` Pre-release)

Each archive unpacks to a single native entry (`文件时光机.app` on macOS, `文件时光机.exe` on Windows) so end users do not need a command line to connect Codex or Antigravity Desktop.

| Platform | Pre-release Archive (`v2.2.0-preview.4`) | Signature & Verification Status |
| --- | --- | --- |
| **macOS Apple Silicon (`arm64`)** | **[`file-time-machine-2.2.0-preview.4-macos-arm64-adhoc.zip`](https://github.com/Tao-of-Sailing/file-time-machine/releases/download/v2.2.0-preview.4/file-time-machine-2.2.0-preview.4-macos-arm64-adhoc.zip)** ([`.sha256`](https://github.com/Tao-of-Sailing/file-time-machine/releases/download/v2.2.0-preview.4/file-time-machine-2.2.0-preview.4-macos-arm64-adhoc.zip.sha256)) | Ad-hoc signed (no Developer ID / Apple notarization); built & verified on Apple Silicon macOS 26.6 |
| **Windows (`x64`)** | **[`file-time-machine-2.2.0-preview.4-windows-x64-unsigned.zip`](https://github.com/Tao-of-Sailing/file-time-machine/releases/download/v2.2.0-preview.4/file-time-machine-2.2.0-preview.4-windows-x64-unsigned.zip)** ([`.sha256`](https://github.com/Tao-of-Sailing/file-time-machine/releases/download/v2.2.0-preview.4/file-time-machine-2.2.0-preview.4-windows-x64-unsigned.zip.sha256)) | Unsigned (no Authenticode certificate); cross-compiled & PE/resource/CRC verified on macOS, awaits physical Windows verification of `v2.2.0-preview.4` |

### 1. Verify Archive Integrity

**macOS (Zsh / Bash):**
```zsh
shasum -a 256 -c file-time-machine-2.2.0-preview.4-macos-arm64-adhoc.zip.sha256
```

**Windows (PowerShell):**
```powershell
$expected = (Get-Content file-time-machine-2.2.0-preview.4-windows-x64-unsigned.zip.sha256).Split()[0]
$actual = (Get-FileHash file-time-machine-2.2.0-preview.4-windows-x64-unsigned.zip -Algorithm SHA256).Hash.ToLower()
if ($actual -eq $expected) { "OK" } else { throw "SHA-256 mismatch" }
```

### 2. First-Launch Security & Host Setup

- **macOS (`ad-hoc` signed):** Unzip `文件时光机.app` and move it to `/Applications`. Because this pre-release lacks a Developer ID certificate and Apple notarization, macOS Gatekeeper will warn on first launch. Click **Cancel** (do not disable system-wide Gatekeeper), then open **System Settings → Privacy & Security** and click **Open Anyway** ([Apple support guide](https://support.apple.com/en-us/102445)).
- **Windows (`unsigned`, requires system WebView2 Runtime):** Unzip `文件时光机.exe` and review any Windows SmartScreen prompt carefully after checking the SHA-256 hash above.
- **Connect hosts:** Open the app, choose Codex and/or Antigravity Desktop on the Connections page, complete the guided plugin setup and review the Hooks yourself, then enable recording per project.

---

## Build from Source & Verify

Offline source checks require Python 3.11+ standard library only (zero network access). Building the Rust binaries requires Cargo, platform build tools, and the system WebView (`WKWebView` on macOS, `WebView2` on Windows); the initial `cargo fetch` downloads crates from crates.io. Node.js is only needed for panel unit tests. The packaged product runs purely as native Rust/Tauri binaries and invokes neither Python nor Node.js at runtime.

Always run development tests against an isolated working copy and temporary `CARGO_TARGET_DIR` to avoid mixing test data with personal history.

### Bash (Apple Silicon macOS)

Prerequisites: Xcode Command Line Tools, Rust/Cargo, Python 3.11+, Node.js.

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

### PowerShell (Windows x64 — awaits physical machine re-verification)

Prerequisites: Python launcher (`py -3.11`), Rust/Cargo, Visual Studio C++ Build Tools, Windows SDK, WebView2, Node.js.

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

### Runnable Two-Checkpoint CLI Example (Bash)

```bash
work="$(mktemp -d)"
export CARGO_TARGET_DIR="$work/target"
cargo build --locked --manifest-path reader/Cargo.toml --bin ftm
bin="$CARGO_TARGET_DIR/debug/ftm"
mkdir "$work/sample"
printf 'test1\n' > "$work/sample/obs.txt"
a=$("$bin" --store "$work/history" snapshot "$work/sample" --round-name round-a)
printf 'test2\n' > "$work/sample/obs.txt"
b=$("$bin" --store "$work/history" snapshot "$work/sample" --round-name round-b)
"$bin" --store "$work/history" diff "$a" "$b" obs.txt
```

### Building Single-Entry Release Packages from Source

[`scripts/package.py`](scripts/package.py) currently runs on Apple Silicon macOS. Cross-packaging Windows requires the `x86_64-pc-windows-gnullvm` Rust target and LLVM-MinGW binaries on `PATH` (or configured locally in an untracked `scripts/build.local.json` copied from [`scripts/build.example.json`](scripts/build.example.json); never commit `build.local.json`).

```bash
work="$(mktemp -d)"
export CARGO_TARGET_DIR="$work/target"
cargo fetch --locked --manifest-path reviewer/Cargo.toml --target aarch64-apple-darwin
python3 -B scripts/package.py mac --fetch-notices --output "$work/mac"
cargo fetch --locked --manifest-path reviewer/Cargo.toml --target x86_64-pc-windows-gnullvm
python3 -B scripts/package.py windows --fetch-notices --output "$work/windows"
```

`--fetch-notices` downloads any missing upstream third-party license texts and verifies their pinned SHA-256 digests before embedding them into `第三方说明.zip`. Always build inside a disposable copy so generated Tauri files under `reviewer/gen` stay out of your clean source tree.

---

## Verification Status Matrix

Full baseline commands, release digests, and remaining verification items are documented in [`docs/VALIDATION.md`](docs/VALIDATION.md).

| Target / Scope | Status | Details & Boundaries |
| --- | --- | --- |
| **macOS 26.6 (`arm64`, Rust 1.100.1)** | **Verified locally (`v2.2.0-preview.4`)** | `scripts/verify.py`, `tests/panel.cjs` (30/30), `reader` unit + isolated `storage`/`uninstall` suites, `tests/antigravity_desktop.py`, `tests/panel_context.py`, real WKWebView `tests/desktop_views.py` (`browse`, `book`, `preferences`, `panel`, fullscreen, 1280×820 & 1080×700, 350/512 sidebars), `agy plugin validate --strict`, and `audit_repo.py` |
| **Windows `x64` (`x86_64-pc-windows-gnullvm`)** | **Cross-built & resource-verified; `v2.2.0-preview.4` awaits physical Windows test** | Release cross-build, GUI PE subsystem check, Chinese version resources, 10-size ICO check, `WebView2Loader.dll` SHA-256, 452 embedded license files, and ZIP CRC verified on macOS. Earlier pre-release builds ran on a partner's Windows machine, while this exact `v2.2.0-preview.4` package and native PowerShell build still await physical Windows verification |
| **Live Dual-Client Handoff (Codex ↔ Antigravity)** | **Verified via synthetic protocol events; live two-client sessions await testing** | `tests/antigravity_desktop.py` verifies Codex → Antigravity → Codex turn chaining, provenance, deduplication, and pause/resume; interactive alternating edits in both production desktop apps remain to be verified |
| **Code Signing & Notarization** | **Not signed for commercial distribution** | macOS archive uses local `ad-hoc` signing; Windows archive is unsigned |
| **Linux / Intel macOS (`x86_64`)** | **Not supported / untested** | Target packaging and desktop integration currently cover Apple Silicon macOS and Windows x64 |

---

## License, Brand Marks & Third-Party Notices

- **Original Source, Plugins, Tests & Docs ([LICENSE](LICENSE) · [NOTICE](NOTICE)):** Licensed under the **Apache License 2.0** (`Copyright 2026 Tao-of-Sailing (航道 Tao.S)`). Covers original Rust sources, Tauri reviewer, plugin templates, scripts, tests, documentation, and the watercolor whale illustration (`reviewer/web/whale.png`). This license covers original repository files only and grants no rights in third-party dependencies.
- **Brand Marks & Signatures Reserved ([NOTICE.md](NOTICE.md)):** Under Apache-2.0 Section 6, `航道 Tao.S` / `Tao.S`, the `L1` twin-sail mark, the `Z1` Shuowen Xiaozhuan seal, embedded signature SVGs, branded application icons carrying the `Tao.S + Z1` signature, and repository header banners remain All Rights Reserved. Unmodified source builds, official binary mirrors, and review/tutorial screenshots are permitted; externally distributed modified forks must replace product names and remove brand signatures and branded icons.
- **Third-Party Components & Fonts:** See [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) (262 target-verified Rust crates including 5 `MPL-2.0` crates, Unicode Case Folding data under Unicode License v3, Microsoft Edge WebView2 Loader x64 distribution terms, and `SIL OFL 1.1` attributions for banner/seal typefaces) and [`ASSET_PROVENANCE.md`](ASSET_PROVENANCE.md).

<details>
<summary><b>Repository Structure</b></summary>

```text
file-time-machine/
├── reader/                    # Shared Rust core, CLI (ftm), MCP server, hook handler & isolation tests
├── reviewer/                  # Tauri desktop book reviewer, connections/cleanup flows, icons & web UI
├── integrations/              # Codex & Antigravity Desktop plugin templates + macOS/Windows packagers
├── scripts/                   # verify.py (offline source audit), package.py & build.example.json
├── tests/                     # Panel (30 cases), dual-host protocol, context, WKWebView & uninstall tests
├── third_party/               # Pinned Rust license hash manifest + Unicode & WebView2 original notices
├── docs/                      # VALIDATION.md & verified synthetic WKWebView showcase media
├── README.md / README.zh-CN.md
├── LICENSE / NOTICE / NOTICE.md
├── THIRD_PARTY_NOTICES.md
└── ASSET_PROVENANCE.md
```

</details>

---

## Conversations & Issues

- **Bug reports, Windows/macOS verification feedback, and engineering issues:** Open an issue in [**`file-time-machine/issues`**](https://github.com/Tao-of-Sailing/file-time-machine/issues).
- **General ideas and open discussion:** Join [**`Tao-of-Sailing` Discussions**](https://github.com/Tao-of-Sailing/Tao-of-Sailing/discussions).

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
