# Phase 1 macOS DMG Checklist

This checklist covers the Apple Silicon development DMG gate. It does not
configure Developer ID signing, notarization, or release credentials.

## Prerequisites

- Use an Apple Silicon Mac running macOS; Rosetta terminals are not accepted.
- Install Xcode Command Line Tools and accept the Xcode license.
- Install the stable Rust toolchain with the `rustfmt` and `clippy` components.
- Install Node.js and pnpm `11.4.0`.
- Fetch the two assets pinned by `manifests/components.lock.json` using
  `scripts/fetch-locked-components.ps1`, or provision byte-identical files by a
  trusted offline process.
- Confirm `src-tauri/tauri.conf.json` declares the locked CLIProxyAPI sidecar and
  Management Center resource before treating a DMG as shippable.
- Do not place Apple credentials, certificates, API keys, tokens, cookies, or
  subscription URLs in the repository or shell history.

Expected locked files:

```text
src-tauri/binaries/cli-proxy-api-aarch64-apple-darwin
src-tauri/resources/management.html
```

## Build Gate

Run from the repository root:

```bash
bash scripts/build-macos.sh
```

The script must stop before building when the host is not native ARM64 macOS,
the toolchain is incomplete, a lock field differs, an asset is missing, a hash
does not match, the sidecar is not executable, or the sidecar is not ARM64.

The successful gate includes:

```text
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
pnpm build
cargo fmt --check
cargo clippy --target aarch64-apple-darwin -- -D warnings
cargo test --target aarch64-apple-darwin
pnpm tauri build --bundles dmg
```

Expected output directory:

```text
src-tauri/target/release/bundle/dmg/
```

## Smoke Test

- Mount the DMG and copy Veyxis into a temporary Applications folder.
- Launch the app and confirm the primary window opens without network access.
- Launch it a second time and confirm the existing window is focused rather
  than starting a second application instance.
- Confirm the initial network mode is direct.
- Confirm Mihomo is not started, the system proxy is unchanged, and no
  `proxy-url` value is written without an explicit action.
- Confirm the menu bar shows Open Veyxis, CLIProxyAPI status, start, stop,
  restart, Open Management Center, and Quit.
- Start CLIProxyAPI explicitly and confirm only `127.0.0.1:8317` is listening.
- Confirm the health check and bundled Management Center load locally.
- Exercise stop and restart, then confirm Quit terminates the managed sidecar.
- Inspect application logs using synthetic credentials and confirm API keys,
  Bearer tokens, cookies, URL userinfo, and subscription parameters are
  redacted. Never use real credentials for this test.
- Confirm no secret values are stored in SQLite. Keychain checks must use
  disposable test entries and remove them after the test.

## Signing Boundary

The Phase 1 development artifact may be unsigned and can trigger Gatekeeper.
Public distribution requires a separate reviewed release workflow using a
Developer ID Application certificate, hardened runtime, timestamping, Apple
notarization, stapling, and post-staple verification.

Signing and notarization secrets must be supplied only by the secure release
environment. They must never be added to this script, an entitlements file,
the component lock, project documentation, logs, or source control.

No custom entitlements are required for the current Phase 1 local DMG. Add an
`Entitlements.plist` only when a reviewed runtime capability has a demonstrated
need, and keep it minimal.
