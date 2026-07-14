# ADR 0002: Phase 1 component and configuration trust boundaries

- Status: Accepted
- Date: 2026-07-14

## Context

Phase 1 bundles an upstream executable and a credential-management page. Runtime replacement, unsafe existing configuration, or incomplete log redaction could expose local credentials or network services.

## Decision

- Pin CLIProxyAPI `v7.2.74` and Management Center `v1.18.3` by repository, tag, asset, architecture, and SHA-256.
- Record both the CLIProxyAPI archive hash and the extracted Mach-O binary hash.
- Verify bundled and staged files before deployment. If an unknown runtime binary already exists, refuse startup instead of overwriting or silently downgrading it.
- Require existing CLIProxyAPI configuration to keep `127.0.0.1:8317`, `allow-remote: false`, panel auto-update disabled, no active `proxy-url`, and Keychain-matching secrets.
- Route child output through the central secret redactor before memory or file sinks.
- Keep process operations behind fixed Rust commands and never expose shell permissions to the frontend.

## Consequences

- A manually modified or future updated runtime core is rejected until PR-007 supplies a verified version registry and rollback path.
- Users with an existing CLIProxyAPI config must explicitly make it comply with the local security invariants before Veyxis starts it.
- Component updates require an intentional lock-file change and new verification evidence.
