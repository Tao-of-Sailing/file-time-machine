<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/banners/banner-file-time-machine-dark.png" />
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/banners/banner-file-time-machine-light.png" />
    <img alt="PageWake (file-time-machine) · 航道 Tao.S" src="https://raw.githubusercontent.com/Tao-of-Sailing/Tao-of-Sailing/main/assets/banners/banner-file-time-machine-light.png" width="100%" />
  </picture>
</p>

# file-time-machine

**Which AI task changed this file? Open the round and compare both versions.**

**PageWake** (`文件时光机`) is a local-first desktop history viewer for **Codex** and **Antigravity Desktop** (use either one on its own, or share one history across both). It stores SHA-256 checkpoints outside your project without touching source files.

**[Download for macOS (Apple Silicon)](#download--first-launch)** · **[Download for Windows (x64)](#download--first-launch)** · **[60-Second Quick Start](#60-second-quick-start)** · **[Privacy & Permissions](#privacy-data-flow--permissions)**

*Preview `v2.3.0-preview.1` · English & Simplified Chinese UI (follows OS language) · Apple Silicon macOS (ad-hoc, not notarized) · Windows x64 (unsigned, physical Windows test pending)*

[![航道 Tao.S](https://img.shields.io/badge/%E8%88%AA%E9%81%93-Tao.S-C88A3B?style=flat-square&labelColor=1D2F38)](https://github.com/Tao-of-Sailing)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-586B72?style=flat-square&labelColor=1D2F38)](LICENSE)
[![Rust + Tauri](https://img.shields.io/badge/Core-Rust_%2B_Tauri-5C95A8?style=flat-square&labelColor=1D2F38)](#architecture--build-from-source)
[![Codex + Antigravity](https://img.shields.io/badge/Hosts-Codex_%2B_Antigravity-5C95A8?style=flat-square&labelColor=1D2F38)](#60-second-quick-start)
[![Preview v2.3.0-preview.1](https://img.shields.io/badge/Preview-v2.3.0--preview.1-5C95A8?style=flat-square&labelColor=1D2F38)](https://github.com/Tao-of-Sailing/file-time-machine/releases)

**English** | [简体中文](README.zh-CN.md)

---

![PageWake 2.3.0-preview.1 editorial product hero showing the real English Tauri book-spread diff window highlighting 09:25 to 09:40 paired with the linked dark chat sidebar timeline using synthetic coastal-notes test data](docs/media/hero-file-time-machine.jpg)

*Real `2.3.0-preview.1` English WKWebView captures of the standalone book diff window and linked dark chat sidebar (synthetic `coastal-notes` test fixture).*

### 3-Step Walkthrough (Real English WKWebView Capture)

![6-second real English WKWebView walkthrough of PageWake 2.3 showing the project history matrix, Round 08 vs 09 side-by-side book diff from 09:25 to 09:40, and split-slider image comparison on charts/tide.png](docs/media/demo-file-time-machine-en.gif)

*Real English `PageWake` desktop capture (`1080 × 708`): `1/3` Project History Matrix (Round 09 on `observations/december.md`) → `2/3` side-by-side book diff (`09:25 → 09:40`) → `3/3` split-slider image diff (`charts/tide.png`). All displayed files, times, and charts are programmatically generated synthetic test data, never real research observations or personal history. Full-resolution views: [History Matrix](docs/media/trace-matrix-en.png) · [Book Diff](docs/media/book-diff-en.png) · [Image Diff](docs/media/picture-diff-en.png) · [Chat Side Panel Trio](docs/media/panel-trio-en.png).*

---

## Download & First Launch

Each release archive unpacks to a **single native app entry** so everyday users never need a command line to connect Codex or Antigravity Desktop. Check the latest release artifacts on the **[GitHub Releases page](https://github.com/Tao-of-Sailing/file-time-machine/releases)**.

| Platform | Single-Entry Archive (`2.3.0-preview.1`) | Signature & Verification Status |
| --- | --- | --- |
| **macOS Apple Silicon (`arm64`)** | `file-time-machine-2.3.0-preview.1-macos-arm64-adhoc.zip` (+ `.sha256`, unpacks `文件时光机.app`) | Local `ad-hoc` signature (no Apple Developer ID or notarization); built and verified on Apple Silicon macOS |
| **Windows (`x64`)** | `file-time-machine-2.3.0-preview.1-windows-x64-unsigned.zip` (+ `.sha256`, unpacks `文件时光机.exe`, requires WebView2 Runtime) | Unsigned (no Authenticode certificate); cross-built with PE/resource/license checks and GitHub Actions `windows-2025` CLI/MCP runtime test; clean physical Windows GUI check still pending |

### 1. Verify the Download Checksum First

Keep the `.zip` and its `.zip.sha256` file from the official GitHub Release in the same folder:

**macOS (Terminal):**
```zsh
shasum -a 256 -c file-time-machine-2.3.0-preview.1-macos-arm64-adhoc.zip.sha256
```

**Windows (PowerShell):**
```powershell
$expected = (Get-Content file-time-machine-2.3.0-preview.1-windows-x64-unsigned.zip.sha256).Split()[0]
$actual = (Get-FileHash file-time-machine-2.3.0-preview.1-windows-x64-unsigned.zip -Algorithm SHA256).Hash.ToLower()
if ($actual -eq $expected) { "OK" } else { throw "SHA-256 mismatch" }
```

### 2. First-Launch Security Prompts (Read Before Opening)

- **macOS (`ad-hoc` signed):** Move `文件时光机.app` to `/Applications` (keeping the bundle name intact). Because this preview lacks a Developer ID signature and Apple notarization, macOS Gatekeeper will warn on first launch. Click **Cancel** (never disable system-wide Gatekeeper), then open **System Settings → Privacy & Security** and choose **Open Anyway** ([Apple Support](https://support.apple.com/en-us/102445)). If your system ever flags unexpected malware, stop immediately and do not run the file.
- **Windows (unsigned):** Verify the SHA-256 hash above before running `文件时光机.exe`. Review any Windows SmartScreen prompt carefully; do not disable system security protections.
- **Language on first launch:** PageWake automatically follows your OS language on first run (Chinese OS → `简体中文`, non-Chinese OS → `English`). You can switch anytime above the whale on the home screen or via the globe icon in either chat sidebar; all three surfaces share one local setting.

---

## 60-Second Quick Start

Try PageWake in a disposable test folder before using it on a real project. You only need **one** installed client (Codex **or** Antigravity Desktop):

1. **Create a disposable folder** (for example `demo-project`) containing one file `demo.txt`:
   ```text
   Meeting at 09:25
   ```
2. **Connect one host client & review Hooks:** Open PageWake, click **Connect** next to Codex or Antigravity Desktop, complete the guided registration, and **personally review each Hook command** before trusting or enabling it (`Codex Settings → Hooks` or `Antigravity Customizations → Installed`).
3. **Start recording (`Round 01`):** Open `demo-project` in your AI client and open the PageWake side panel. If a fresh chat has not identified the folder yet, send one read-only message:
   > *Confirm the current working directory without modifying any files.*
   Once the project name appears in the panel, click **Start recording** to save **Round 01 (Baseline)**.
4. **Make one small edit (`Round 02`):** Send:
   > *Change `09:25` to `09:40` in `demo.txt` and touch no other file.*
   When the task finishes, **Round 02** appears with 1 modified file. Click `demo.txt` to open the book window and compare `09:25` (Page A) against `09:40` (Page B).
5. **Confirm zero-change turns are skipped:** Send:
   > *Explain the previous edit without modifying any files.*
   No extra round is added. *(Optional: connect the second client to the same folder, change `09:40` → `09:50`, then return to the first client to inspect the shared timeline.)*

### Quick Troubleshooting (5-Step Check)

If a round does not appear after an AI task finishes, check in order:

1. **Project not bound yet:** Does the side panel still show *Waiting for project*? Send a read-only prompt in the chat or click **Refresh**; in Antigravity Desktop, make sure the workspace mounts **only one** local folder.
2. **Client not connected:** Open PageWake → **Connections & history** and confirm the host shows **Registered / Connected**.
3. **Hooks not reviewed/trusted:** Confirm the host's Hooks were reviewed and enabled (3 Hooks in Codex; 4 Hooks in Antigravity Desktop).
4. **Recording off or chat paused:** Check the panel header status — recording must be **On** for the project and not **Paused** for the current chat.
5. **No net change or excluded by filter/size limit:** Undoing all edits in the same turn produces zero net change (intentionally skipped). Hidden files (`.`-prefixed), secrets, caches, or files above configured size limits are skipped or recorded as metadata-only (check **Storage → Limits**).

---

## Chat Side Panel & Bilingual Fidelity

<p align="center">
  <img src="docs/media/panel-trio-en.png" alt="Real 2.3.0 English WKWebView side-panel captures across 350px light timeline, 350px dark timeline, and 512px dark file map views using synthetic coastal-notes test data" width="100%" />
</p>

*Real `2.3.0-preview.1` English WKWebView captures of the chat side panel (`350px` light timeline, `350px` dark timeline, `512px` dark file map). Click any round or file to open that exact comparison in the desktop book window.*

### Switching Interface Language Never Alters Your Data

Switching between **English** and **简体中文** updates interface labels only — zero external translation APIs, zero extra AI tokens, and zero changes to recorded bytes, round counts, filenames, task prompts, or manual titles:

<p align="center">
  <img src="docs/media/en-preserves-zh.png" alt="Real 2.3.0 English PageWake interface reading a Chinese synthetic project without translating the project name, file paths, round titles, or file contents" width="92%" />
</p>

*Proof capture: English `PageWake` interface displaying untouched Chinese project name (`测试时光机`), file paths (`观测/十二月.md`), round titles, and original diff lines (`09:25 → 09:40`).*

---

## Privacy, Data Flow & Permissions

- **Source project stays read-only:** Browsing, diffing, storage inspection, and cleanup never write into your tracked project directory.
- **Where local data lives:**
  - macOS: `~/Library/Application Support/FileTimeMachineRecords` (project snapshots & objects) and `~/Library/Application Support/FileTimeMachinePlugin/ui-language.json` (shared UI language preference).
  - Windows: `%LOCALAPPDATA%\FileTimeMachineRecords` and `%LOCALAPPDATA%\FileTimeMachinePlugin\ui-language.json`.
  - Because snapshots store original project text and images, protect this directory with the same care as your source code.
- **Built-in sensitive & cache filters (`reader/src/filters.rs`):** Automatically skips hidden dot-prefixed entries (`.env*`, `.git`, `.ssh`, etc.), common key/certificate/credential filenames (`.pem`, `.key`, `.p12`, `auth.json`, `kubeconfig`, `id_rsa`, etc.), common build/dependency folders (`node_modules`, `target`, `dist`, `build`, `venv`, `__pycache__`, etc.), and basic PEM header / credential-assignment content heuristics. **Honest limit:** PageWake does **not** parse arbitrary `.gitignore` rules and cannot guarantee catching every custom secret filename or format.
- **MCP data flow transparency:** The desktop app itself makes no network requests (only opening GitHub links when you click them). However, when an AI host calls the MCP `review` tool during a chat, PageWake returns the requested text diff snippet to that active AI client by design.
- **Strict identity & non-cloud scope:** PageWake refuses to guess when workspace identity is missing or multi-root. It is a local project history viewer, not cloud backup; deleted files whose bytes were never captured before deletion cannot be reconstructed.

---

## Verification Status Matrix

Full baseline logs, candidate digests, and remaining device checks are documented in [`docs/VALIDATION.md`](docs/VALIDATION.md).

| Category / Scope | Status | Concrete Evidence & Honest Boundaries |
| --- | --- | --- |
| **Offline Source, License & Unbranded Fork Checks** | **Verified locally (`2.3.0-preview.1`)** | `scripts/verify.py` (exact verbatim Apache-2.0 `LICENSE` SHA-256 + 262 Rust notice hashes + hygiene), `tests/unbranded_fork.py` (neutral Apache-2.0 fork pass), `tests/i18n.cjs` (4/4), `tests/panel.cjs` (34/34), `reader` & `reviewer` Rust unit/isolation tests |
| **Native macOS WKWebView & Bilingual UI (`arm64`)** | **Verified locally (`2.3.0-preview.1`)** | Isolated-profile WKWebView captures in both OS English (`en_US.UTF-8`) and OS Chinese (`zh_CN.UTF-8`), offline About → Licenses & Notices modal, cross-language preservation proof, `tests/antigravity_desktop.py`, `tests/panel_context.py`, and bright-screen macOS check |
| **Dual-Platform Packaging & Bundled Legal Notices** | **Verified locally + CI workflow** | Single-entry macOS `arm64` & Windows `x64` ZIPs embedding verbatim `LICENSE`, `NOTICE`, `BRAND_POLICY.md`, `THIRD_PARTY_NOTICES.md`, `ASSET_PROVENANCE.md`, `MPL-2.0-SOURCES.txt`, and verified dependency licenses; GitHub Actions tests `macos-15` + `windows-2025` |
| **Clean Physical Windows GUI & Live Dual-Client Handoff** | **Pending real-device verification** | Synthetic protocol handoff (`Codex → Antigravity → Codex`) and CI Windows CLI/MCP runtime checks pass; clean physical Windows 10/11 GUI + WebView2 first launch and alternating live sessions in production Codex + Antigravity Desktop remain to be confirmed |
| **Commercial Code Signing & Other Platforms** | **Not yet configured / unsupported** | macOS uses ad-hoc signing (not notarized); Windows is unsigned. Linux and Intel macOS (`x86_64`) are not supported targets |

---

## Architecture & Build from Source

```mermaid
flowchart LR
  CX["Codex Desktop<br/>(MCP + Hooks + Panel)"] --> CORE["ftm-reader / ftm-review<br/>(Shared Rust Core)"]
  AG["Antigravity Desktop<br/>(MCP + Hooks + Skill)"] --> CORE
  CLI["Manual CLI (ftm)"] --> CORE
  CORE --> STORE["External History Store<br/>(Checkpoints + SHA-256 Objects)"]
  STORE --> BOOK["Tauri Book Reviewer<br/>(Read-Only Trace &amp; Diff)"]
```

Offline source checks require Python 3.11+ standard library only (zero network). Packaged apps run purely as native Rust/Tauri binaries and invoke neither Python nor Node.js at runtime. See **[`docs/BUILDING.md`](docs/BUILDING.md)** for GitHub Actions workflows, Windows cross-packaging, and maintainer draft-review rules.

<details>
<summary><b>Build, Test & CLI Commands (Bash / PowerShell / Packaging)</b></summary>

### Apple Silicon macOS (Bash)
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

### Windows x64 (PowerShell — awaits physical machine re-verification)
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

### Building Single-Entry Release Packages from Source (macOS `arm64`)
```bash
work="$(mktemp -d)"
export CARGO_TARGET_DIR="$work/target"
cargo fetch --locked --manifest-path reviewer/Cargo.toml --target aarch64-apple-darwin
python3 -B scripts/package.py mac --fetch-notices --output "$work/mac"
cargo fetch --locked --manifest-path reviewer/Cargo.toml --target x86_64-pc-windows-gnullvm
python3 -B scripts/package.py windows --fetch-notices --output "$work/windows"
```

### Repository Structure
```text
file-time-machine/
├── reader/                    # Shared Rust core, CLI (ftm), MCP server, hook handler & isolation tests
├── reviewer/                  # Tauri desktop book reviewer, connections/cleanup flows, icons & bilingual web UI
├── integrations/              # Codex & Antigravity Desktop plugin templates + macOS/Windows packagers
├── scripts/                   # verify.py (--unbranded fork support), check_preview.py, package.py
├── tests/                     # i18n (4), panel (34), unbranded fork, dual-host protocol, WKWebView & uninstall tests
├── third_party/               # Pinned Rust license manifest, MPL-2.0-SOURCES.txt, Unicode/WebView2 notices & unbranded/ icons
├── docs/                      # BUILDING.md, VALIDATION.md & verified synthetic WKWebView showcase media
├── LICENSE / NOTICE / BRAND_POLICY.md / SECURITY.md / CONTRIBUTING.md
├── THIRD_PARTY_NOTICES.md / ASSET_PROVENANCE.md
└── README.md / README.zh-CN.md
```

</details>

---

## License, Brand Policy & Third-Party Notices

- **Original Code, Plugins, Tests, Whale Art & Unbranded Icons ([`LICENSE`](LICENSE) · [`NOTICE`](NOTICE)):** Licensed under the verbatim **Apache License, Version 2.0** (`Copyright 2026 Tao-of-Sailing (航道 Tao.S)`). Covers all original Rust/Tauri code, templates, scripts, tests, docs, `reviewer/web/whale.png`, and `third_party/unbranded/`.
- **Brand Policy & Non-Affiliation ([`BRAND_POLICY.md`](BRAND_POLICY.md)):** Separate from the Apache-2.0 code license. Defines trademark boundaries for **PageWake (`文件时光机`)** and **航道 Tao.S (`Tao.S`)**, copyright reservation for brand seals/branded icons, non-affiliation with Apple/OpenAI/Google/Microsoft, and step-by-step instructions to build an unbranded modified fork (`python3 -B scripts/verify.py --unbranded`).
- **Third-Party Components, MPL-2.0 Sources & Fonts ([`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) · [`third_party/MPL-2.0-SOURCES.txt`](third_party/MPL-2.0-SOURCES.txt) · [`ASSET_PROVENANCE.md`](ASSET_PROVENANCE.md)):** Indexes all 262 target-verified Rust crates (including 5 unmodified `MPL-2.0` crates with direct `crates.io` tarball URLs and SHA-256 digests), Unicode License v3 data, Microsoft Edge WebView2 Loader x64 distribution terms, and `SIL OFL 1.1` font attributions. All project and third-party notices are bundled offline inside each release archive and readable offline inside the app (**··· → Licenses & notices**).

---

## Feedback, Security & Contributing

- **Bug reports & device verification reports (sanitized synthetic fixtures only):** Open an issue in [**`file-time-machine/issues`**](https://github.com/Tao-of-Sailing/file-time-machine/issues).
- **Security vulnerabilities (private intake):** Use GitHub Private Vulnerability Reporting per [**`SECURITY.md`**](SECURITY.md).
- **Contributions & unbranded forks:** Read [**`CONTRIBUTING.md`**](CONTRIBUTING.md).
- **General discussion:** Join [**`Tao-of-Sailing` Discussions**](https://github.com/Tao-of-Sailing/Tao-of-Sailing/discussions).
- **Collaboration credits:** Maintained by [**Tao-of-Sailing**](https://github.com/Tao-of-Sailing) together with **OpenAI Codex** ([`@codex`](https://github.com/codex)) and **Google Antigravity** (credited in GitHub Contributors via [`@gemini-code-assist`](https://github.com/gemini-code-assist)).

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
