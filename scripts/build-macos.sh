#!/usr/bin/env bash

set -euo pipefail
IFS=$'\n\t'

readonly SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
readonly REPOSITORY_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
readonly LOCK_FILE="${REPOSITORY_ROOT}/manifests/components.lock.json"
readonly RUST_TARGET="aarch64-apple-darwin"

readonly CLIPROXY_REPOSITORY="router-for-me/CLIProxyAPI"
readonly CLIPROXY_TAG="v7.2.74"
readonly CLIPROXY_ASSET="CLIProxyAPI_7.2.74_darwin_aarch64.tar.gz"
readonly CLIPROXY_SHA256="a3322962f0885a32b503eda6fec59e963a50543aa4e51d2167484b9f38d47886"
readonly CLIPROXY_INSTALLED_SHA256="5f726bc571a5a777c2a8a72577f98caf56c9d30f166aa1d051ec6afe933983e6"
readonly CLIPROXY_DESTINATION="src-tauri/binaries/cli-proxy-api-aarch64-apple-darwin"

readonly MANAGEMENT_REPOSITORY="router-for-me/Cli-Proxy-API-Management-Center"
readonly MANAGEMENT_TAG="v1.18.3"
readonly MANAGEMENT_ASSET="management.html"
readonly MANAGEMENT_SHA256="941a49a619a719a59e4c7917c6888a53eb3f41a4fa2fbb5c1cc94f2d1fc9cd4b"
readonly MANAGEMENT_DESTINATION="src-tauri/resources/management.html"

fail() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

require_command() {
  command -v "$1" >/dev/null 2>&1 || fail "required command not found: $1"
}

lock_value() {
  /usr/bin/plutil -extract "$1" raw -o - "${LOCK_FILE}"
}

assert_equal() {
  local name="$1"
  local actual="$2"
  local expected="$3"
  [[ "${actual}" == "${expected}" ]] || fail "${name} differs from the trusted lock value"
}

sha256_file() {
  /usr/bin/shasum -a 256 "$1" | /usr/bin/awk '{ print $1 }'
}

verify_locked_asset() {
  local component="$1"
  local expected_repository="$2"
  local expected_tag="$3"
  local expected_asset="$4"
  local expected_hash="$5"
  local expected_destination="$6"
  local expected_file_hash="${7:-${expected_hash}}"

  assert_equal "${component}.repository" \
    "$(lock_value "components.${component}.repository")" "${expected_repository}"
  assert_equal "${component}.tag" \
    "$(lock_value "components.${component}.tag")" "${expected_tag}"
  assert_equal "${component}.asset" \
    "$(lock_value "components.${component}.asset")" "${expected_asset}"
  assert_equal "${component}.sha256" \
    "$(lock_value "components.${component}.sha256")" "${expected_hash}"
  assert_equal "${component}.destination" \
    "$(lock_value "components.${component}.destination")" "${expected_destination}"

  local path="${REPOSITORY_ROOT}/${expected_destination}"
  [[ -f "${path}" ]] || fail "locked ${component} asset is missing: ${expected_destination}"
  assert_equal "${component} file SHA-256" "$(sha256_file "${path}")" "${expected_file_hash}"
}

[[ "$(/usr/bin/uname -s)" == "Darwin" ]] || fail "DMG builds must run on macOS"
[[ "$(/usr/bin/uname -m)" == "arm64" ]] || fail "DMG builds must run natively on Apple Silicon"

for command_name in rustc cargo pnpm node xcode-select plutil shasum awk lipo; do
  require_command "${command_name}"
done

/usr/bin/xcode-select -p >/dev/null 2>&1 || fail "Xcode Command Line Tools are not configured"
cargo fmt --version >/dev/null 2>&1 || fail "rustfmt is not installed"
cargo clippy --version >/dev/null 2>&1 || fail "clippy is not installed"
assert_equal "pnpm version" "$(pnpm --version)" "11.4.0"

[[ -f "${LOCK_FILE}" ]] || fail "component lock file is missing"
assert_equal "lock schema_version" "$(lock_value schema_version)" "1"
assert_equal "cliproxyapi.platform" \
  "$(lock_value components.cliproxyapi.platform)" "macos"
assert_equal "cliproxyapi.architecture" \
  "$(lock_value components.cliproxyapi.architecture)" "arm64"
assert_equal "cliproxyapi.archive_format" \
  "$(lock_value components.cliproxyapi.archive_format)" "tar.gz"
assert_equal "cliproxyapi.archive_entry" \
  "$(lock_value components.cliproxyapi.archive_entry)" "cli-proxy-api"
assert_equal "cliproxyapi.installed_sha256" \
  "$(lock_value components.cliproxyapi.installed_sha256)" "${CLIPROXY_INSTALLED_SHA256}"
assert_equal "management_center.platform" \
  "$(lock_value components.management_center.platform)" "any"
assert_equal "management_center.architecture" \
  "$(lock_value components.management_center.architecture)" "any"
assert_equal "management_center.archive_format" \
  "$(lock_value components.management_center.archive_format)" "none"

verify_locked_asset \
  "cliproxyapi" \
  "${CLIPROXY_REPOSITORY}" \
  "${CLIPROXY_TAG}" \
  "${CLIPROXY_ASSET}" \
  "${CLIPROXY_SHA256}" \
  "${CLIPROXY_DESTINATION}" \
  "${CLIPROXY_INSTALLED_SHA256}"
verify_locked_asset \
  "management_center" \
  "${MANAGEMENT_REPOSITORY}" \
  "${MANAGEMENT_TAG}" \
  "${MANAGEMENT_ASSET}" \
  "${MANAGEMENT_SHA256}" \
  "${MANAGEMENT_DESTINATION}"

readonly CLIPROXY_PATH="${REPOSITORY_ROOT}/${CLIPROXY_DESTINATION}"
[[ -x "${CLIPROXY_PATH}" ]] || fail "CLIProxyAPI sidecar is not executable"
assert_equal "CLIProxyAPI architecture" "$(/usr/bin/lipo -archs "${CLIPROXY_PATH}")" "arm64"

cd "${REPOSITORY_ROOT}"

printf '%s\n' "Installing locked JavaScript dependencies..."
pnpm install --frozen-lockfile

printf '%s\n' "Running frontend gates..."
pnpm typecheck
pnpm test
pnpm build

printf '%s\n' "Running Rust gates for ${RUST_TARGET}..."
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --target "${RUST_TARGET}" -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --target "${RUST_TARGET}"

printf '%s\n' "Building unsigned local DMG..."
pnpm tauri build --bundles dmg

readonly DMG_DIRECTORY="${REPOSITORY_ROOT}/src-tauri/target/release/bundle/dmg"
compgen -G "${DMG_DIRECTORY}/*.dmg" >/dev/null || fail "Tauri completed without producing a DMG"
printf 'DMG build completed: %s\n' "${DMG_DIRECTORY}"
