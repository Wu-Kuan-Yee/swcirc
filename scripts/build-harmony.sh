#!/bin/sh
# Build the swcirc HarmonyOS NEXT application (HAP).
#
# The script builds the web front end twice: the regular static build and the
# standalone build with the WebAssembly engine embedded as base64 (ArkWeb pages
# opened from a rawfile cannot reliably fetch a separate .wasm resource, so the
# inline variant is what ships in the HAP). Both are copied into
# app/harmony/entry/src/main/resources/rawfile/web/, which is generated and
# excluded from version control.
#
# Usage: ./scripts/build-harmony.sh [extra hvigor arguments...]
#
# Prerequisites:
#   - DevEco Studio 6.x with the HarmonyOS SDK installed
#   - $DEVECO_HOME pointing at the DevEco Studio "Contents" directory, for
#     example /Applications/DevEco-Studio.app/Contents (auto-detected on macOS),
#     or hvigorw on PATH
#   - a signing profile configured locally for the HarmonyOS application;
#     signing material is never committed (see docs/platforms.md)
#
# Output: a HAP under app/harmony/entry/build/... plus a copy in dist/ when a
# signed HAP is produced. The CLI build itself does not create a signing
# profile: without one, DevEco/hvigor cannot produce an installable HAP.
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
HARMONY_DIR="$REPO_ROOT/app/harmony"
RAW_DIR="$HARMONY_DIR/entry/src/main/resources/rawfile"
DIST_DIR="$REPO_ROOT/dist"

info() { printf '%s\n' "$*"; }
fail() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

[ -f "$HARMONY_DIR/build-profile.json5" ] ||
    fail "missing $HARMONY_DIR/build-profile.json5; the HarmonyOS project is required."

# --- Locate DevEco Studio / hvigor --------------------------------------------
DEVECO_HOME="${DEVECO_HOME:-}"
if [ -z "$DEVECO_HOME" ]; then
    for candidate in \
        "/Applications/DevEco-Studio.app/Contents" \
        "$HOME/Applications/DevEco-Studio.app/Contents" \
        "/opt/DevEco-Studio.app/Contents"; do
        if [ -d "$candidate/tools" ] && [ -d "$candidate/sdk" ]; then
            DEVECO_HOME="$candidate"
            break
        fi
    done
fi

HVIGORW=""
if [ -n "$DEVECO_HOME" ] && [ -x "$DEVECO_HOME/tools/hvigor/bin/hvigorw" ]; then
    HVIGORW="$DEVECO_HOME/tools/hvigor/bin/hvigorw"
    NODE_HOME="${NODE_HOME:-$DEVECO_HOME/tools/node}"
    export NODE_HOME
    DEVECO_SDK_HOME="${DEVECO_SDK_HOME:-$DEVECO_HOME/sdk}"
    export DEVECO_SDK_HOME
    PATH="$DEVECO_HOME/tools/node/bin:$DEVECO_HOME/tools/ohpm/bin:$DEVECO_HOME/tools/hvigor/bin:$PATH"
    export PATH
elif command -v hvigorw >/dev/null 2>&1; then
    HVIGORW=$(command -v hvigorw)
    if [ -z "${DEVECO_SDK_HOME:-}" ]; then
        info "note: DEVECO_SDK_HOME is not set; hvigor will look for the HarmonyOS SDK in its default locations."
    fi
else
    fail "DevEco Studio / hvigor was not found.
  Install DevEco Studio 6.x and the HarmonyOS SDK, then:
    - set DEVECO_HOME to the DevEco Studio 'Contents' directory,
      for example: export DEVECO_HOME=/Applications/DevEco-Studio.app/Contents
    - or add the hvigor CLI to PATH:
      export PATH=\"\$DEVECO_HOME/tools/node/bin:\$DEVECO_HOME/tools/ohpm/bin:\$DEVECO_HOME/tools/hvigor/bin:\$PATH\"
  Building a HAP also requires a signing profile configured in DevEco Studio."
fi

info "DevEco home:   ${DEVECO_HOME:-<from PATH>}"
info "HarmonyOS SDK: ${DEVECO_SDK_HOME:-<default>}"
if [ -n "${DEVECO_SDK_HOME:-}" ] && [ ! -d "$DEVECO_SDK_HOME" ]; then
    info "warning: DEVECO_SDK_HOME does not exist; install the HarmonyOS SDK from"
    info "         DevEco Studio (Settings > SDK) or point DEVECO_SDK_HOME at it."
fi
info ""

# --- Web assets ----------------------------------------------------------------
info "==> Building the regular web front end"
sh "$SCRIPT_DIR/build-web.sh"

info ""
info "==> Building the standalone (inline engine) web front end"
sh "$SCRIPT_DIR/build-standalone-web.sh"

info ""
info "==> Copying web assets into the HarmonyOS rawfile directory"
mkdir -p "$RAW_DIR/web"
# Refresh the generated assets while keeping the committed .gitkeep placeholder.
find "$RAW_DIR/web" -mindepth 1 -maxdepth 1 ! -name '.gitkeep' -exec rm -rf {} +
cp -R "$REPO_ROOT/web/dist/." "$RAW_DIR/web/"
# Overlay the standalone build: the HAP ships the variant that does not fetch
# its wasm module at runtime, so the separate module is removed afterwards.
cp -R "$REPO_ROOT/web/dist-standalone/." "$RAW_DIR/web/"
rm -f "$RAW_DIR/web/swcirc.wasm"
[ -f "$RAW_DIR/web/index.html" ] || fail "failed to populate $RAW_DIR/web."
[ -f "$RAW_DIR/web/swcirc-wasm-inline.js" ] || fail "the standalone engine script is missing from $RAW_DIR/web."
info "rawfile web assets: $RAW_DIR/web ($(du -sh "$RAW_DIR/web" | awk '{print $1}'))"

# --- Build ---------------------------------------------------------------------
if command -v ohpm >/dev/null 2>&1; then
    info ""
    info "==> Installing HarmonyOS package dependencies (ohpm)"
    if ! (cd "$HARMONY_DIR" && ohpm install); then
        info "note: ohpm install failed; rerun it manually if hvigor reports missing dependencies."
    fi
fi

info ""
info "==> Building the HarmonyOS application (hvigor assembleHap)"
set +e
(
    cd "$HARMONY_DIR"
    "$HVIGORW" assembleHap --mode module -p product=default -p buildMode=debug "$@"
)
HVIGOR_STATUS=$?
set -e
if [ "$HVIGOR_STATUS" -ne 0 ]; then
    info ""
    info "hvigor exited with status $HVIGOR_STATUS."
    info "Most common cause: no signing profile is configured, so the signing task"
    info "cannot produce an installable HAP. Configure signing in DevEco Studio"
    info "(File > Project Structure > Signing Configs, requires a Huawei developer"
    info "account) and rerun this script. Signing material must not be committed."
    exit "$HVIGOR_STATUS"
fi

# --- Collect the HAP -----------------------------------------------------------
VERSION=$(sed -n 's/.*"versionName"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' \
    "$HARMONY_DIR/AppScope/app.json5" | head -n 1)
[ -n "$VERSION" ] || VERSION="0.1.0"
HAP=$(find "$HARMONY_DIR/entry/build" -type f -name '*.hap' -exec ls -t {} + 2>/dev/null | head -n 1)
info ""
if [ -n "$HAP" ]; then
    mkdir -p "$DIST_DIR"
    [ -f "$DIST_DIR/.gitignore" ] || printf '*\n' >"$DIST_DIR/.gitignore"
    HAP_OUT="$DIST_DIR/swcirc-$VERSION-$(basename "$HAP")"
    cp "$HAP" "$HAP_OUT"
    info "HAP: $HAP_OUT"
else
    info "No .hap was produced under app/harmony/entry/build."
    info "The build output above lists the failing task; signing is the usual cause."
fi
