# Security Policy

Veyxis is local-first software that manages process execution, configuration files, and secrets. Security-sensitive reports should not include real API keys, OAuth tokens, cookies, credential files, or subscription URLs.

## Invariants

- Network services bind to localhost by default.
- Proxy behavior requires an explicit user action.
- The frontend has no arbitrary shell execution permission.
- Secrets remain in macOS Keychain or their native upstream files, never SQLite or logs.
- Executable updates require source, asset, architecture, and SHA-256 verification plus rollback.

Until a private reporting address is published, open a GitHub issue containing only a minimal redacted description and request a private contact channel.
