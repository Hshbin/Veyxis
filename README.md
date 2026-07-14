# Veyxis

Veyxis is a local-first macOS desktop manager for AI CLI tools. The current phase-one implementation focuses on running and controlling an official CLIProxyAPI sidecar and its local Management Center.

The project targets Apple Silicon and uses Tauri 2, Rust, React, and TypeScript. Direct networking is the immutable default; future proxy features will only activate after explicit user action.

## Release status

Phase zero and the phase-one implementation are complete in the repository, but this is not yet a validated macOS release. Frontend checks, Rust tests, static component verification, and a Windows Tauri smoke build pass. Native Apple Silicon execution, Keychain prompts, account login, localhost Codex traffic, close-to-tray behavior, quit cleanup, and DMG installation still require the interactive macOS acceptance run.

## Implemented

- Tauri desktop shell, single-instance behavior, menu bar, close-to-tray, SQLite, and a macOS Keychain boundary.
- Official CLIProxyAPI `v7.2.74` Apple Silicon sidecar with fixed-path supervision, safe defaults, health checks, redacted logs, and explicit start/stop/restart.
- Official Management Center `v1.18.3` served locally by CLIProxyAPI.
- Live React dashboard and CLIProxyAPI control page.
- Locked component manifests, verified acquisition script, macOS DMG build gate, CI, security, privacy, and license records.

The remaining macOS interactive acceptance steps are tracked in [`docs/PHASE1_MACOS_CHECKLIST.md`](docs/PHASE1_MACOS_CHECKLIST.md).

## Planned

- Verified CLIProxyAPI and Management Center updates with rollback.
- Optional Mihomo networking, disabled unless explicitly selected by the user.
- Independent offline credential conversion.
- Safe Codex, Claude Code, Gemini CLI, MCP, and Skills configuration management.

## Development

Prerequisites:

- Node.js 22 or newer
- pnpm 10 or newer
- Rust stable with the Apple Silicon macOS target
- Tauri 2 system prerequisites

```bash
pnpm install
pnpm dev
pnpm test
pnpm typecheck
pnpm tauri dev
```

Start with [`docs/PROJECT_STATUS.md`](docs/PROJECT_STATUS.md) and [`docs/HANDOFF.md`](docs/HANDOFF.md) before making changes.

## Security defaults

- Mihomo is disabled by default.
- System proxy settings are never changed in phase one.
- Services bind to localhost only.
- Secrets are not stored in SQLite or logs.
- Credential conversion is not implemented yet; its planned implementation is offline-only and must not persist input.
