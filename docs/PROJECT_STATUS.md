# Project Status

> Last updated: 2026-07-15
> Current milestone: Phase 1 - CLIProxyAPI MVP target-platform validation
> Current increment: PR-001 through PR-006 implemented

## Product contract

The source of truth is `AI_CLI_Desktop_完整技术方案.md`. The non-negotiable defaults are local-first operation, direct networking, no telemetry, no commercial content, no secret persistence in SQLite/logs, and no proxy activation without an explicit user action.

## Completed

- [x] Technical plan captured in the repository.
- [x] Repository continuity protocol defined in `AGENTS.md`.
- [x] Initial architecture decision recorded.
- [x] Git repository initialized.
- [x] React/Vite routing shell and all phase-one navigation entries authored.
- [x] Frontend safe-default dashboard, responsive layout, and offline CSP authored.
- [x] Tauri application entry, single-instance behavior, application paths, versioned SQLite migration, and Keychain wrapper authored.
- [x] Baseline CI, security, privacy, license, and third-party tracking files authored.
- [x] Central secret redaction with regression tests.
- [x] SQLite WAL migrations and Keychain naming/masking tests.
- [x] Official CLIProxyAPI v7.2.74 Apple Silicon binary pinned and verified.
- [x] Official Management Center v1.18.3 pinned and verified.
- [x] Safe default config generation and unsafe existing-config rejection.
- [x] Process supervisor, port checks, health checks, logs, start/stop/restart commands.
- [x] Menu bar controls, close-to-tray behavior, explicit quit cleanup.
- [x] CLIProxyAPI control page and live dashboard state.
- [x] macOS DMG build gate and target acceptance checklist.
- [x] Public GitHub repository created at `https://github.com/Hshbin/Veyxis`.
- [x] GitHub Actions macOS ARM64 compile/test gate passed on run `29351163128`.

## Current work

- [ ] Run the interactive Apple Silicon checklist: Keychain prompt, account login, localhost Codex call, close-to-tray, quit cleanup, and DMG install.
- [ ] Record the macOS evidence before beginning PR-007 updates/rollback.

## Roadmap

- [x] PR-001: Tauri project, frontend structure, routing, and baseline UI.
- [x] PR-002: Logging, SQLite, Keychain, and application bootstrap.
- [x] PR-003: CLIProxyAPI sidecar packaging and process supervisor.
- [x] PR-004: Secure CLIProxyAPI config generation and health checks.
- [x] PR-005: Local Management Center integration.
- [x] PR-006: Menu bar and process lifecycle.
- [ ] PR-007: CLIProxyAPI update, verification, and rollback.
- [ ] PR-008: Optional Mihomo sidecar.
- [ ] PR-009: Mihomo subscriptions, nodes, groups, and latency.
- [ ] PR-010: Explicit network egress switching.
- [ ] PR-011: Independent offline credential converter.
- [ ] PR-012: Codex configuration management.
- [ ] PR-013: Claude Code configuration management.
- [ ] PR-014: Gemini CLI configuration management.
- [ ] PR-015: MCP management.
- [ ] PR-016: Skills management.
- [ ] PR-017: Signing, notarization, and updater.
- [ ] PR-018: Security audit and release qualification.

## Known blockers

- macOS-only Keychain behavior, Apple account login, native CLIProxyAPI execution, and DMG installation require an Apple Silicon machine.
- The Windows debug application can validate Tauri startup but cannot execute the bundled Mach-O sidecar.
- Runtime component updates remain out of scope until PR-007; an unknown runtime binary is rejected rather than silently overwritten.

## Verification ledger

| Date | Scope | Command | Result |
|---|---|---|---|
| 2026-07-14 | Environment | `node --version`, `pnpm --version` | Node 24.14.0 and pnpm 11.4.0 available |
| 2026-07-14 | Environment | `rustc --version`, `cargo --version` | Blocked: toolchain unavailable |
| 2026-07-14 | Dependencies | `pnpm install --frozen-lockfile` | Passed with only `esbuild` build script allowed |
| 2026-07-14 | Frontend | `pnpm typecheck` | Passed |
| 2026-07-14 | Frontend | `pnpm test` | Passed: 1 test file, 1 test |
| 2026-07-14 | Frontend | `pnpm build` | Passed: Vite production bundle generated |
| 2026-07-14 | Security baseline | Static search for remote URLs and broad shell permissions | Passed: no runtime remote assets or shell capability; schema/dev URLs only |
| 2026-07-14 | Rust | `cargo test --manifest-path src-tauri/Cargo.toml` | Passed: 51 tests |
| 2026-07-14 | Rust | `cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings` | Passed |
| 2026-07-14 | Rust | `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` | Passed |
| 2026-07-14 | Frontend | `pnpm test` | Passed: 3 files, 7 tests |
| 2026-07-14 | Desktop | `pnpm tauri build --debug --no-bundle` | Passed on Windows |
| 2026-07-14 | Desktop | Launch `src-tauri/target/debug/veyxis.exe` | Process remained running after 5-second smoke check |
| 2026-07-14 | Components | Lock/script/hash/Mach-O validation | Passed for CLIProxyAPI v7.2.74 and Management Center v1.18.3 |
| 2026-07-15 | GitHub Actions | Run `29351163128` on `Hshbin/Veyxis` | Passed: frontend checks plus macOS Clippy, 51 Rust tests, ARM64 target check, and Tauri debug no-bundle build |

## Definition of done

An item is complete only when code, tests, documentation, and a verification result exist. Platform-specific work that has only been statically authored remains in progress until run on its target platform.
