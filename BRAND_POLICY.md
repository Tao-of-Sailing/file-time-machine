# Brand Policy & Asset Boundaries / 品牌政策与素材边界

This document is separate from the [Apache License, Version 2.0](LICENSE) governing the source code of **PageWake (`文件时光机`)**. It does not add restrictions to the Apache-2.0 code license; instead, it explains the scope of trademarks, brand names, seals, and copyrighted brand artwork owned by **Tao-of-Sailing (`航道 Tao.S`)**.

本文档独立于源代码适用的 [Apache License 2.0](LICENSE)，不对源码许可附加额外条款，仅清晰界定 **航道 Tao.S (`Tao-of-Sailing`)** 的名称标识、商标政策与品牌图形版权边界。

---

## 1. Scope of Open-Source Code & Neutral Assets (Apache-2.0)

The following original materials in this repository are licensed under **Apache-2.0** (see [LICENSE](LICENSE) and [NOTICE](NOTICE)):

- Rust core, CLI, and MCP/Hook engine (`reader/`);
- Tauri desktop reviewer and web interface (`reviewer/`, excluding the brand seal and branded icon files listed in Section 3);
- Codex and Google Antigravity Desktop plugin templates (`integrations/`, excluding the branded icon and embedded brand seal SVGs);
- Build, packaging, verification scripts, and test suites (`scripts/`, `tests/`);
- Project documentation (`README.md`, `README.zh-CN.md`, `docs/`);
- The decorative watercolor whale-tail illustration (`reviewer/web/whale.png`);
- The neutral Apache-2.0 placeholder icon and mark set (`third_party/unbranded/`), provided so modified forks can build and pass `python3 -B scripts/verify.py --unbranded`.

---

## 2. Trademark & Naming Policy / 名称与商标政策

1. **Project Names:** The English public display name is **PageWake** and the Simplified Chinese name is **文件时光机**, published by **Tao-of-Sailing (`航道 Tao.S`)**.
2. **Legacy Technical Identifiers:** The GitHub repository slug (`file-time-machine`), host plugin ID (`file-time-machine`), macOS bundle identifier (`local.file-time-machine.review`), and local user data folder names (`FileTimeMachineRecords` / `FileTimeMachinePlugin`) are retained solely for upgrade and storage compatibility with earlier preview installs.
3. **Third-Party Trademarks & Non-Affiliation:**
   - **PageWake (`文件时光机`)** is an independent open-source project by Tao-of-Sailing. It is **not affiliated with, endorsed by, or sponsored by** Apple Inc., OpenAI, Google, or Microsoft.
   - References to **macOS**, **Apple Silicon**, **Windows**, **Microsoft Edge WebView2**, **Codex**, and **Google Antigravity Desktop** are strictly nominative descriptions of platform and host compatibility.
   - To avoid any trademark overlap with Apple's registered **Time Machine** mark in English-speaking regions, the English public display name has been decoupled to **PageWake**.

---

## 3. Brand Artwork & Seal Copyright (All Rights Reserved)

The following brand-identifying graphic assets remain **All Rights Reserved** by `Tao-of-Sailing (航道 Tao.S)` and are not granted under Apache-2.0:

- The `航道 Tao.S` / `Tao.S` brand marks, `L1` twin-sail emblem, and `Z1` Shuowen Xiaozhuan seal;
- The desktop signature SVG (`reviewer/web/signature-primary.svg`) and the light/dark inline signature SVGs in `integrations/file-time-machine/launcher.html`;
- The branded application icons bearing the `Tao.S + Z1` seal (`reviewer/icons/icon.png`, `reviewer/icons/icon.icns`, `reviewer/icons/icon.ico`, and `integrations/antigravity/assets/icon.png`);
- Repository header banners and social preview cards hosted in `Tao-of-Sailing/Tao-of-Sailing` or `docs/media/hero-*`.

*(Open-source font outline attributions for rendered seal and banner graphics are documented in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).)*

---

## 4. What You May Do vs. When to Rebrand / 允许使用与分叉改名边界

| Scenario | Permitted with Official Name & Brand Assets? | Notes |
| --- | --- | --- |
| **Unmodified source compilation & personal use** | Yes | Compile official source code as-is for personal or internal evaluation. |
| **Unmodified redistribution or mirroring of official builds** | Yes | Preserve `LICENSE`, `NOTICE`, `BRAND_POLICY.md`, and bundled third-party notices unchanged. |
| **Private / internal forks (not publicly distributed)** | Yes | Internal experiments or company-internal builds do not require rebranding as long as they are not presented externally as official Tao-of-Sailing releases. |
| **Reviews, tutorials, screenshots, and video demos** | Yes | Nominative references and real UI screenshots/recordings are welcome without implying official endorsement. |
| **Downstream packaging with minimal build/bugfix patches** | Nominative reference only | State clearly who built and modified the package (for example, "unofficial build packaged by X"). Do not imply official Tao-of-Sailing signing or endorsement. |
| **Publicly distributed modified forks or derivative products** | **No — please rebrand** | Choose a distinct product name and replace the `Tao.S + Z1` icons and signature SVGs so users are not confused with official releases. |

---

## 5. Building an Unbranded Fork / 无品牌分叉构建指南

Modified public forks can switch to neutral Apache-2.0 assets without fighting the repository verification script:

1. Replace the branded icons (`reviewer/icons/icon.{png,icns,ico}`, `integrations/antigravity/assets/icon.png`) with your own icons or the Apache-2.0 neutral placeholders in `third_party/unbranded/`.
2. Replace `reviewer/web/signature-primary.svg` and the two inline signature `data:image/svg+xml;base64,...` strings in `integrations/file-time-machine/launcher.html` with your own SVG (or `third_party/unbranded/signature-neutral.svg`).
3. Update your product display name in `reviewer/web/i18n.js`, `reviewer/src/main.rs`, `reviewer/src/win_shell.rs`, and `integrations/file-time-machine/launcher.html`.
4. Validate your fork offline with:

```bash
python3 -B scripts/verify.py --unbranded
```

`--unbranded` keeps all code-hygiene, Apache-2.0 `LICENSE`, plugin protocol, and 262-dependency notice integrity checks active while checking that official `Tao.S + Z1` seals have been removed.
