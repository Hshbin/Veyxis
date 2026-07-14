# ADR 0001: Architecture and durable development continuity

- Status: Accepted
- Date: 2026-07-14

## Context

The product spans a privileged desktop shell, third-party sidecars, local secrets, multiple CLI configuration formats, and platform-specific release work. Development must continue safely across sessions, models, and agents without relying on chat history.

## Decision

Use a Tauri 2 application with a React/TypeScript frontend and a narrow Rust command boundary. The frontend owns presentation and transient UI state. Rust owns processes, validated filesystem access, SQLite, Keychain, updates, and secret redaction.

Store durable development state in versioned repository files:

- `AGENTS.md` contains invariants and session procedure.
- `docs/PROJECT_STATUS.md` contains the authoritative roadmap, current work, blockers, and verification ledger.
- `docs/HANDOFF.md` contains chronological session handoffs and the exact next action.
- `docs/decisions/` contains choices that future work must not silently reverse.

## Consequences

- A new contributor can resume by reading a small, deterministic set of files.
- Completion claims are tied to commands and target-platform evidence.
- Documentation updates are part of the definition of done.
- The Rust boundary may require more commands than a permissive frontend, but substantially reduces shell and secret exposure.
