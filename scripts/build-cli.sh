#!/bin/sh
# Build the native swcirc command line tool for the host platform.
#
# Usage: ./scripts/build-cli.sh
#
# Output: target/release/swcirc (target/release/swcirc.exe on Windows)
#
# The same command works on every desktop platform Rust supports. To produce a
# binary for a *different* platform from this machine, use a cross toolchain
# (see docs/platforms.md):
#
#   cargo install cargo-zigbuild
#   cargo zigbuild --release -p swcirc-cli --target aarch64-unknown-linux-musl
#
#   cargo install cross
#   cross build --release -p swcirc-cli --target riscv64gc-unknown-linux-gnu
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)

info() { printf '%s\n' "$*"; }
fail() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

command -v cargo >/dev/null 2>&1 ||
    fail "cargo is not on PATH; install Rust from https://rustup.rs and try again."

# Resolve the target directory the same way cargo does.
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
    case "$CARGO_TARGET_DIR" in
        /*) TARGET_DIR="$CARGO_TARGET_DIR" ;;
        *) TARGET_DIR="$REPO_ROOT/$CARGO_TARGET_DIR" ;;
    esac
else
    TARGET_DIR="$REPO_ROOT/target"
fi

info "Building swcirc-cli (release)..."
(
    cd "$REPO_ROOT"
    cargo build --release -p swcirc-cli
)

BIN="$TARGET_DIR/release/swcirc"
[ -f "$BIN" ] || BIN="$TARGET_DIR/release/swcirc.exe"
[ -f "$BIN" ] || fail "the CLI binary was not produced under $TARGET_DIR/release."

info ""
info "CLI binary: $BIN"
info "Try it with: $BIN examples/full_adder.swcirc"
info ""
info "Cross-compilation hints (details in docs/platforms.md):"
info "  cargo zigbuild --release -p swcirc-cli --target aarch64-unknown-linux-musl"
info "  cargo zigbuild --release -p swcirc-cli --target x86_64-unknown-linux-musl"
info "  cross build --release -p swcirc-cli --target riscv64gc-unknown-linux-gnu"
