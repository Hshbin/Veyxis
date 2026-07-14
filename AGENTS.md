# Project Rules

## Product invariants

1. This is a local-first macOS Tauri application.
2. The default network mode is always direct.
3. Never start Mihomo, enable a system proxy, or write `proxy-url` without an explicit user action.
4. Do not modify CLIProxyAPI or Mihomo source code.
5. Do not copy source or UI from `semyin/cvt`; credential conversion must be independently implemented.
6. Do not copy the complete CC Switch project; implement only required configuration compatibility.
7. Do not add ads, sponsorships, purchases, rebates, plans, or commercial provider presets.
8. Do not add analytics, telemetry, or cloud synchronization.
9. Never persist API keys, tokens, cookies, subscription URLs, or credential-converter input in logs or SQLite.
10. Back up CLI configuration before an atomic write, then parse the result to verify it.
11. Verify executable update source, asset name, architecture, and SHA-256 before installation.
12. Roll back failed updates. Runtime code must never modify the bundled fallback core.
13. The frontend must not receive arbitrary shell execution permissions.
14. Local services must listen on `127.0.0.1` by default.
15. Every completed feature requires corresponding unit or integration tests.

## Session protocol

Truth precedence is: the user's current explicit instruction, the technical plan and accepted decision records, verified code and test results, `docs/PROJECT_STATUS.md`, then historical handoff entries. If documentation conflicts with the worktree, inspect the code and tests before correcting the documentation.

At the start of every development session:

1. Read `docs/PROJECT_STATUS.md`.
2. Read the latest entry in `docs/HANDOFF.md`.
3. Read relevant records under `docs/decisions/`.
4. Run `git status --short` and do not overwrite unrelated changes.
5. Continue the first unblocked item in `Current work` unless the user redirects the task.

Only the coordinating agent edits shared status, handoff, and decision files during parallel work. Sub-agents return findings, changed paths, verification, risks, and suggested next actions to the coordinator.

Before ending a development session:

1. Update completed and current items in `docs/PROJECT_STATUS.md`.
2. Add a dated entry to `docs/HANDOFF.md` with changes, verification, blockers, and the exact next action.
3. Record durable architectural choices in `docs/decisions/`.
4. Keep tests and status claims aligned. Never mark an item complete without verification evidence.

## Engineering conventions

- Package manager: `pnpm`.
- Frontend: React, TypeScript, Vite, React Router, TanStack Query, Zustand.
- Desktop: Tauri 2 and Rust.
- Prefer small, independently testable changes matching the PR sequence in the technical plan.
- Keep secrets behind Rust commands and return masked values unless the user explicitly requests a copy action.
- Treat `AI_CLI_Desktop_完整技术方案.md` as the product contract. Record intentional deviations as decision records.
