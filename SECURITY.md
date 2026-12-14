# Security Policy / 安全策略

## Reporting a Vulnerability / 漏洞私密上报

Please **do not** disclose security vulnerabilities in public GitHub Issues or Discussions.

Use GitHub **Private Vulnerability Reporting** on this repository:

- Open the **Security** tab at `https://github.com/Tao-of-Sailing/file-time-machine/security` and select **Report a vulnerability**.

*(Consistent with maintainer privacy boundaries, no personal email address is published for security intake.)*

## What Never to Attach to Public Issues / 公开议题脱敏红线

When opening a public bug report or support question, **never** attach:

- Real local history folders (`FileTimeMachineRecords` / `FileTimeMachinePlugin`);
- Unredacted absolute local paths containing usernames or private directory names;
- Real private project files, secrets, `.env` contents, or private chat transcripts.

Use a disposable synthetic test folder (for example, a single `demo.txt` with `09:25 -> 09:40`) to reproduce issues.

## Scope & Security Boundaries / 安全边界说明

PageWake (`文件时光机`) is designed as a local-first desktop app with read-only access to source projects during review and external history storage. Key boundaries:

- **In scope for security reports:** symlink/junction traversal or escape out of project or storage roots, unexpected writes to source project files during read/review/cleanup, unintended cross-project binding when identity is ambiguous, arbitrary command execution via untrusted snapshot metadata or host payloads, and path/encoding leaks in packaged archives.
- **Known non-security design limits (documented in README):**
  - `reader/src/filters.rs` excludes common sensitive directories and files (`.env*`, `.git`, `.ssh`, private keys, certificates, common build/cache folders) on a best-effort basis; it does **not** parse arbitrary `.gitignore` rules and cannot guarantee blocking every custom secret file name.
  - Calling the MCP `review` tool returns requested text diff snippets to the active AI host client by design.
  - Preview releases (`*-preview.*`) are currently ad-hoc signed on macOS (not notarized) and unsigned on Windows x64.

## Operating-System Security Prompts / 系统安全提示原则

We never instruct users to disable Gatekeeper, SmartScreen, or system antivirus protections, nor to run automated commands that bypass OS trust checks. Always verify `.zip.sha256` digests from the official GitHub Release page, review every Hook command personally before trusting it in your host client, and stop immediately if your OS flags an unexpected or untrusted binary.
