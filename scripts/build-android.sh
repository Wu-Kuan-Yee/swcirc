#!/bin/sh
# Build the swcirc Android application (APK) with the Tauri mobile toolchain.
#
# Usage: ./scripts/build-android.sh [tauri android build options...]
#
# Examples:
#   ./scripts/build-android.sh                  # release APK, all ABIs
#   ./scripts/build-android.sh --debug          # debug-signed APK for testing
#   ./scripts/build-android.sh --split-per-abi  # one APK per architecture
#
# Environment (all detected automatically, override only if needed):
#   ANDROID_HOME    Android SDK root
#   NDK_HOME        Android NDK root
#   JAVA_HOME       JDK 17 or newer
#   CARGO_TARGET_DIR, RUSTFLAGS as for cargo
#
# A release APK must be signed to be installable on a normal device: configure
# a keystore for the generated Gradle project (see docs/platforms.md). The
# generated `gen/android` project never contains signing material.
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
APP_DIR="$REPO_ROOT/app"
TAURI_DIR="$APP_DIR/src-tauri"
DIST_DIR="$REPO_ROOT/dist"

info() { printf '%s\n' "$*"; }
fail() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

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

# --- Android SDK ---------------------------------------------------------------
if [ -z "${ANDROID_HOME:-}" ]; then
    ANDROID_HOME="${ANDROID_SDK_ROOT:-}"
fi
if [ -z "$ANDROID_HOME" ]; then
    for candidate in \
        "$HOME/Library/Android/sdk" \
        "$HOME/Android/Sdk" \
        "$HOME/Android/sdk" \
        "/usr/lib/android-sdk"; do
        if [ -d "$candidate" ]; then
            ANDROID_HOME="$candidate"
            break
        fi
    done
fi
[ -n "$ANDROID_HOME" ] && [ -d "$ANDROID_HOME" ] ||
    fail "Android SDK not found. Install it with Android Studio or the command line tools, then set ANDROID_HOME (for example $HOME/Library/Android/sdk)."
export ANDROID_HOME
export ANDROID_SDK_ROOT="$ANDROID_HOME"

# --- Android NDK ---------------------------------------------------------------
if [ -z "${NDK_HOME:-}" ]; then
    if [ -d "$ANDROID_HOME/ndk" ]; then
        NDK_HOME="$ANDROID_HOME/ndk/$(ls -1 "$ANDROID_HOME/ndk" | sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1)"
    fi
fi
[ -n "${NDK_HOME:-}" ] && [ -d "$NDK_HOME" ] ||
    fail "Android NDK not found. Install it from the Android SDK Manager (for example NDK 27 or newer), then set NDK_HOME."
export NDK_HOME
export ANDROID_NDK_HOME="$NDK_HOME"

# --- JDK -----------------------------------------------------------------------
if [ -z "${JAVA_HOME:-}" ]; then
    if [ -x /usr/libexec/java_home ]; then
        JAVA_HOME=$(/usr/libexec/java_home 2>/dev/null || true)
    fi
fi
if [ -z "${JAVA_HOME:-}" ]; then
    for candidate in \
        "$HOME/Applications/Android Studio.app/Contents/jbr/Contents/Home" \
        "/Applications/Android Studio.app/Contents/jbr/Contents/Home" \
        /usr/lib/jvm/*; do
        if [ -x "$candidate/bin/java" ]; then
            JAVA_HOME="$candidate"
            break
        fi
    done
fi
[ -n "${JAVA_HOME:-}" ] && [ -x "$JAVA_HOME/bin/java" ] ||
    fail "a JDK was not found. Install JDK 17 or newer and set JAVA_HOME (Android Gradle Plugin requires it)."
export JAVA_HOME
export PATH="$JAVA_HOME/bin:$PATH"

# --- Rust toolchains for the Android ABIs -------------------------------------
if command -v rustup >/dev/null 2>&1; then
    for target in aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android; do
        rustup target list --installed 2>/dev/null | grep -qx "$target" ||
            rustup target add "$target" ||
            fail "could not install the $target Rust target."
    done
else
    info "note: rustup not found; make sure the cargo toolchain has the Android target std libraries."
fi

# --- Build ---------------------------------------------------------------------
info "Android SDK: $ANDROID_HOME"
info "Android NDK: $NDK_HOME"
info "Java:        $JAVA_HOME"
info ""

info "==> Building the web front end"
sh "$SCRIPT_DIR/build-web.sh"

info ""
info "==> Building the Android application"
(
    cd "$APP_DIR"
    tauri_cli android build --apk "$@"
)

# --- Collect the APK -----------------------------------------------------------
VERSION=$(sed -n 's/.*"version"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' \
    "$TAURI_DIR/tauri.conf.json" | head -n 1)
[ -n "$VERSION" ] || VERSION="0.1.0"

APK_ROOT="$TAURI_DIR/gen/android/app/build/outputs/apk"
APK=""
if [ -d "$APK_ROOT" ]; then
    APK=$(find "$APK_ROOT" -type f -name '*.apk' -exec ls -t {} + 2>/dev/null | head -n 1)
fi
[ -n "$APK" ] ||
    fail "the build finished but no APK was found under $APK_ROOT. A release build needs a signing configuration (see docs/platforms.md); rerun with --debug for a debug-signed APK."

mkdir -p "$DIST_DIR"
# Keep the output directory out of version control without touching the root
# .gitignore (generated on demand, never committed).
[ -f "$DIST_DIR/.gitignore" ] || printf '*\n' >"$DIST_DIR/.gitignore"
APK_OUT="$DIST_DIR/swcirc-$VERSION-$(basename "$APK")"
cp "$APK" "$APK_OUT"

info ""
info "APK: $APK_OUT"
info "Install on a connected device with: adb install -r \"$APK_OUT\""
if [ ! -f "$TAURI_DIR/gen/android/keystore.properties" ]; then
    info ""
    info "note: no gen/android/keystore.properties signing configuration was found."
    info "      Release APKs built without one are unsigned (or only debug signed);"
    info "      see the Android section of docs/platforms.md for the signing setup."
fi
