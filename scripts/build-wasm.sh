#!/bin/sh
# Build the swcirc synthesis engine for wasm32-unknown-unknown and install the
# resulting module as web/public/swcirc.wasm (the asset the browser application
# and the packaged desktop/mobile shells load).
#
# Usage: ./scripts/build-wasm.sh
#
# Environment:
#   CARGO_TARGET_DIR        alternative cargo target directory
#   SWCIRC_WASM_OPT=1       run wasm-opt -Oz afterwards when wasm-opt is installed
#   RUSTFLAGS               preserved; the size/flags below are appended
#
# The exported ABI is documented in docs/wasm-abi.md.
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)

WASM_TARGET="wasm32-unknown-unknown"
WASM_CRATE="swcirc-wasm"
WASM_LIB="swcirc_wasm"
OUT_DIR="$REPO_ROOT/web/public"
OUT_FILE="$OUT_DIR/swcirc.wasm"

info() { printf '%s\n' "$*"; }
fail() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

command -v cargo >/dev/null 2>&1 ||
    fail "cargo is not on PATH; install Rust from https://rustup.rs and try again."

# The Rust standard library for the wasm target is not part of a default
# toolchain. Install it on request when rustup is available; otherwise let the
# compiler report the missing target and point at the command.
if command -v rustup >/dev/null 2>&1; then
    if ! rustup target list --installed 2>/dev/null | grep -qx "$WASM_TARGET"; then
        info "Installing the $WASM_TARGET Rust target..."
        rustup target add "$WASM_TARGET" ||
            fail "could not install $WASM_TARGET; run 'rustup target add $WASM_TARGET' manually."
    fi
else
    info "note: rustup not found; make sure the cargo toolchain has the $WASM_TARGET std library."
fi

# Resolve the target directory the same way cargo does.
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
    case "$CARGO_TARGET_DIR" in
        /*) TARGET_DIR="$CARGO_TARGET_DIR" ;;
        *) TARGET_DIR="$REPO_ROOT/$CARGO_TARGET_DIR" ;;
    esac
else
    TARGET_DIR="$REPO_ROOT/target"
fi
WASM_FILE="$TARGET_DIR/$WASM_TARGET/release/$WASM_LIB.wasm"

# The wasm build is size sensitive: abort on panic instead of carrying an
# unwinder, and keep the optimiser on even when the caller uses a debug profile.
WASM_FLAGS="-C panic=abort -C opt-level=3"
if [ -n "${RUSTFLAGS:-}" ]; then
    export RUSTFLAGS="$RUSTFLAGS $WASM_FLAGS"
else
    export RUSTFLAGS="$WASM_FLAGS"
fi

info "Building $WASM_CRATE for $WASM_TARGET (release)..."
(
    cd "$REPO_ROOT"
    cargo build -p "$WASM_CRATE" --target "$WASM_TARGET" --release
)

[ -f "$WASM_FILE" ] ||
    fail "expected wasm module at $WASM_FILE was not produced; inspect the cargo output above."

if [ "${SWCIRC_WASM_OPT:-0}" = "1" ]; then
    if command -v wasm-opt >/dev/null 2>&1; then
        info "Optimising with wasm-opt -Oz..."
        wasm-opt -Oz "$WASM_FILE" -o "$WASM_FILE.opt" && mv "$WASM_FILE.opt" "$WASM_FILE"
    else
        info "note: SWCIRC_WASM_OPT=1 but wasm-opt is not installed; skipping."
    fi
fi

mkdir -p "$OUT_DIR"
cp "$WASM_FILE" "$OUT_FILE"

info ""
info "wasm module: $OUT_FILE ($(wc -c <"$OUT_FILE" | tr -d ' ') bytes)"
info "ABI: docs/wasm-abi.md"
