#!/bin/sh
# Build the swcirc iOS application with the Tauri mobile toolchain.
#
# Usage: ./scripts/build-ios.sh [tauri ios build options...]
#
# Examples:
#   ./scripts/build-ios.sh                          # release build for devices
#   ./scripts/build-ios.sh --debug                  # debug build
#   ./scripts/build-ios.sh --target aarch64-sim     # simulator build (no signing)
#   ./scripts/build-ios.sh --export-method debugging
#
# Requirements:
#   - macOS with a full Xcode installation (not only the command line tools)
#   - CocoaPods (`brew install cocoapods` or `gem install cocoapods`)
#   - An Apple Developer account and a provisioning profile for device builds,
#     configured in Xcode for the `swcirc_iOS` target (`dev.swcirc.app`).
#     Simulator builds need no signing material.
#
# Signing material is never part of this repository: Xcode stores the team and
# profile in your local Xcode preferences and keychain.
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
APP_DIR="$REPO_ROOT/app"
TAURI_DIR="$APP_DIR/src-tauri"

info() { printf '%s\n' "$*"; }
fail() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

[ "$(uname -s)" = "Darwin" ] ||
    fail "iOS applications can only be built on macOS with Xcode."

command -v xcodebuild >/dev/null 2>&1 ||
    fail "Xcode is not installed or xcode-select points at the command line tools only; install Xcode from the App Store and run 'sudo xcode-select -s /Applications/Xcode.app/Contents/Developer'."
xcodebuild -version >/dev/null 2>&1 ||
    fail "xcodebuild is not usable; open Xcode once to accept the licence and install its components."
command -v xcodegen >/dev/null 2>&1 ||
    info "note: xcodegen not found; Tauri will use the committed Xcode project."
if ! command -v pod >/dev/null 2>&1; then
    info "warning: CocoaPods (pod) is not installed; iOS dependency installation will fail."
    info "         install it with 'brew install cocoapods' or 'gem install cocoapods'."
fi

# --- Tauri CLI -----------------------------------------------------------------
TAURI_MODE=""
TAURI_BIN=""
if command -v tauri >/dev/null 2>&1; then
    TAURI_MODE="bin"
    TAURI_BIN=$(command -v tauri)
elif command -v cargo-tauri >/dev/null 2>&1; then
    TAURI_MODE="cargo"
elif [ -x "$REPO_ROOT/web/node_modules/.bin/tauri" ]; then
    TAURI_MODE="bin"
    TAURI_BIN="$REPO_ROOT/web/node_modules/.bin/tauri"
elif command -v npx >/dev/null 2>&1; then
    TAURI_MODE="npx"
else
    fail "the Tauri CLI is not available; install it with 'cargo install tauri-cli --version ^2' or Node.js/npx."
fi

tauri_cli() {
    case "$TAURI_MODE" in
        bin) "$TAURI_BIN" "$@" ;;
        cargo) cargo tauri "$@" ;;
        npx) npx --yes @tauri-apps/cli@2 "$@" ;;
    esac
}

info "==> Building the web front end"
sh "$SCRIPT_DIR/build-web.sh"

info ""
info "==> Building the iOS application"
(
    cd "$APP_DIR"
    tauri_cli ios build "$@"
)

BUILD_ROOT="$TAURI_DIR/gen/apple/build"
info ""
if [ -d "$BUILD_ROOT" ]; then
    info "Build products:"
    find "$BUILD_ROOT" -maxdepth 5 \( -name '*.ipa' -o -name '*.app' -o -name '*.xcarchive' \) -print |
        sort
else
    info "No build output directory at $BUILD_ROOT; inspect the xcodebuild output above."
fi
info ""
info "Device builds require an Apple Developer team and provisioning profile;"
info "unsigned simulator builds can be produced with --target aarch64-sim."
info "See docs/platforms.md for the signing walkthrough."
