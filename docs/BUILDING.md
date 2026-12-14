# Build and review PageWake (`文件时光机`)

[English overview](../README.md) · [中文说明](../README.zh-CN.md) · [Workflow](../.github/workflows/preview.yml)

## Choose a build

| Event | Result |
| --- | --- |
| Push to a branch or open a pull request | Source, localization, panel and Rust tests on Apple Silicon and Windows x64. The Mac job also tests the installer logic. |
| Select **Actions → Test and build PageWake (file-time-machine) → Run workflow** | Tests, both distribution ZIPs, SHA-256 files and a Windows runtime check. This action never creates a release. The workflow must be present on the default branch for this menu to appear. |
| Push a new version tag that matches the plugin manifest | Tests and packages. Only the product repository may create a draft. A preview tag also marks the draft as a pre-release. |
| Maintainer reviews the draft | The maintainer decides whether to publish it. No job publishes a draft or replaces an existing release. |

Use the **file-time-machine-packages** artifact from a successful run. It contains two intact application ZIPs and two matching `.zip.sha256` files. GitHub may wrap them in a transport archive. The **windows-test-input** artifact is a one-day internal handoff between jobs. It is not an installer.

The release version must match the Codex and Antigravity plugin manifests, panel, Windows configuration and the numeric version in the Mac bundle. For example, `2.3.0-preview.1` uses the tag `v2.3.0-preview.1`. Review the exact commit before tagging. Keep tag creation and publication restricted to trusted maintainers. No signing credentials are required for these preview builds.

## Verify before opening

Keep the checksum beside each ZIP. On macOS use `shasum -a 256 -c *.zip.sha256`. In PowerShell use `Get-FileHash -Algorithm SHA256 *.zip` and compare each digest with the published checksum. Obtain both from a trusted source. Builds made in another run can differ, for example because of timestamps.

- Apple Silicon macOS has one `文件时光机.app`. The preview uses an ad hoc signature without Developer ID or Apple notarization.
- Windows x64 has one `文件时光机.exe`. The preview is unsigned and requires Microsoft Edge WebView2 Runtime.

Respect operating-system security prompts. Review each host connection and its hooks personally. Never automate trust or remove download protections. Use a disposable local project to confirm the installation, recording, review window, exit and upgrade on each OS before publishing.

## Reproduce the checks

Use a disposable checkout. Python 3.13, Node 24 and Rust 1.100.1 are the workflow versions. Python is only a build and test dependency. Build output belongs outside the checkout.

```bash
python3 -B scripts/verify.py
python3 -B tests/unbranded_fork.py
python3 -B scripts/check_preview.py version
node tests/i18n.cjs
node tests/panel.cjs
cargo test --locked --manifest-path reader/Cargo.toml
```

On an Apple Silicon Mac, run the [package commands](../README.md#building-single-entry-release-packages-from-source) with LLVM-MinGW on `PATH`. Keep the same `work` and `CARGO_TARGET_DIR` between those commands and the checks below. The workflow pins the cross-compiler archive by SHA-256. Cargo uses lock files and the build runs offline after fetching packages. Separate, hash-checked license texts are fetched for the third-party notices.

```bash
python3 -B scripts/check_preview.py mac --from-dir "$work/mac" --output "$work/dist"
python3 -B scripts/check_preview.py windows --from-dir "$work/windows" --output "$work/dist"
python3 -B tests/antigravity_desktop.py "$CARGO_TARGET_DIR/release/ftm-review"
python3 -B tests/panel_context.py "$CARGO_TARGET_DIR/release/ftm-review"
```

The checks require a fresh output folder. They verify the ZIP structure, versions, CPU types and hashes. They launch the Mac executable in a temporary profile. The native Windows job runs the exact Rust executable and loader embedded in the Windows launcher. It checks the CLI and both MCP adapters. These jobs exercise protocol fixtures. Real desktop activation, system prompts, hook approval and the complete GUI remain device checks.

## Check both interface languages

1. Use an empty test profile. On first launch without a saved preference, PageWake follows the OS language (Chinese OS → `简体中文`, non-Chinese OS → `English`). Choose **English** or **简体中文** above the whale, or use the globe in the footer of either chat panel; your choice is saved locally and overrides the OS default.
2. Return to the other open window. It follows the local preference on focus or refresh. Settings belong to the local user. They are independent of the workspace and chat.
3. Use a Chinese task while the interface is in English. Verify that the title and file contents stay Chinese. Repeat with an English task in the Chinese interface. Check a manually renamed title, a diff and the image slider. Switching language must leave all recorded bytes and round counts unchanged.
4. Check the minimum window, a narrow panel, light and dark modes, full-screen reading and the uninstall confirmation. Always cancel destructive actions outside an isolated profile.

## 维护者验收

普通推送与拉取请求跑测试。手动运行工作流可获得两个平台的安装包及校验值。新建与版本完全一致的标签后，正式仓库最多只创建草稿。预览版本会标为预发布。请亲自检查安装包、变更说明、签名状态和两台设备的实测结果，再决定是否发布。不要将内部测试文件作为安装包分发。
