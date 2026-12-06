#!/bin/sh
# Build the swcirc desktop application: the static web front end plus the Tauri
# native shell, bundled in the formats of the current platform (dmg/app on
# macOS, msi/nsis on Windows, deb/rpm/AppImage on Linux).
#
# Usage: ./scripts/build-desktop.sh [tauri build options...]
#
# Examples:
#   ./scripts/build-desktop.sh                  # all bundles for this platform
#   ./scripts/build-desktop.sh --bundles app    # macOS .app only (fast)
#   ./scripts/build-desktop.sh --debug          # debug build
#
# Prerequisites: see docs/platforms.md (Rust, Node.js + pnpm, and on Linux the
# WebKitGTK/GTK development packages).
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

[ -f "$TAURI_DIR/tauri.conf.json" ] ||
    fail "missing $TAURI_DIR/tauri.conf.json; the Tauri application sources are required."

# Locate a Tauri CLI without hard-coding an install location: a globally
# installed CLI wins, then a project-local install, then npx on demand.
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

# The web front end must exist in web/dist before the Rust shell is compiled:
# Tauri embeds those files into the executable.
info "==> Building the web front end"
sh "$SCRIPT_DIR/build-web.sh"

info ""
info "==> Bundling the desktop application"
(
    cd "$APP_DIR"
    tauri_cli build "$@"
)

BUNDLE_DIR="$TAURI_DIR/target/release/bundle"
info ""
info "Bundle directory: $BUNDLE_DIR"
if [ -d "$BUNDLE_DIR" ]; then
    find "$BUNDLE_DIR" -maxdepth 4 \
        \( -name '*.app' -o -name '*.dmg' -o -name '*.msi' -o -name '*.exe' \
        -o -name '*.deb' -o -name '*.rpm' -o -name '*.AppImage' \) -print |
        sort
fi
info ""
info "Unsigned bundles run locally after an explicit approval of the operating"
info "system; signing and notarisation are described in docs/platforms.md."
