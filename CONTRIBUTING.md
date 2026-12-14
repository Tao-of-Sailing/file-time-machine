# Contributing to PageWake (`文件时光机`)

Thank you for your interest in contributing to **PageWake (`文件时光机`)**.

## Development & Verification Commands

Run offline verification before opening any pull request:

```bash
python3 -B scripts/verify.py
python3 -B scripts/check_preview.py version
node tests/i18n.cjs
node tests/panel.cjs
cargo test --locked --manifest-path reader/Cargo.toml
```

On macOS, you can also run the reviewer crate tests:

```bash
cargo test --locked --manifest-path reviewer/Cargo.toml
```

See [docs/BUILDING.md](docs/BUILDING.md) for full dual-platform build, packaging, and GitHub Actions workflow details.

## Core Design Principles to Preserve

- Keep the Rust core (`reader/`) and Tauri reviewer (`reviewer/`) as the sole product runtime (do not reintroduce legacy Python/Tk runtimes).
- Keep source projects read-only during capture, review, and uninstall/cleanup.
- Never translate user project content, filenames, paths, or manual round titles; only interface chrome belongs in `reviewer/web/i18n.js` and `integrations/file-time-machine/launcher.html`.
- Keep all test fixtures strictly synthetic—never commit real user histories, personal emails, local absolute paths, or third-party credentials.

## Creating a Modified Public Fork (Unbranded Mode)

Code is licensed under **Apache-2.0**, while Tao-of-Sailing brand marks, seals, and seal-bearing icons remain reserved (see [BRAND_POLICY.md](BRAND_POLICY.md)).

To build and verify a modified public fork with neutral branding:

1. Replace branded icons and seals with your own assets or the Apache-2.0 neutral placeholders in `third_party/unbranded/`.
2. Run `python3 -B scripts/verify.py --unbranded` to verify all code hygiene, Apache-2.0 `LICENSE`, plugin protocol, and third-party notice checks without requiring official brand seals.

## Feedback & Discussions

- **Bug reports & platform test reports:** Open an Issue using the provided templates (keep all paths and fixtures sanitized).
- **General ideas & cross-project discussions:** Join [Tao-of-Sailing Discussions](https://github.com/Tao-of-Sailing/Tao-of-Sailing/discussions).
- **Security vulnerabilities:** Follow [SECURITY.md](SECURITY.md) and use GitHub Private Vulnerability Reporting.

## Collaboration Credits

- **Maintainer:** [Tao-of-Sailing](https://github.com/Tao-of-Sailing)
- **Engineering & packaging collaboration:** OpenAI Codex ([`@codex`](https://github.com/codex))
- **Open-source compliance, visual verification & release collaboration:** Google Antigravity (credited in GitHub's Contributors list via [`@gemini-code-assist`](https://github.com/gemini-code-assist))
