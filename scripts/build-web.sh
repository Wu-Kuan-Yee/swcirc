#!/bin/sh
# Build the complete static web application: the WebAssembly engine plus the
# TypeScript front end. The result is a self-contained directory that can be
# served by any static web server (or embedded in a native shell).
#
# Usage: ./scripts/build-web.sh
#
# Prerequisites:
#   - Rust toolchain with the wasm32-unknown-unknown target (see build-wasm.sh)
#   - Node.js 18 or newer and pnpm 9 or newer on PATH
#   - web/package.json and web/ sources from the front end project
#
# Output: web/dist (entry point web/dist/index.html, engine web/dist/swcirc.wasm)
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
WEB_DIR="$REPO_ROOT/web"
DIST_DIR="$WEB_DIR/dist"

info() { printf '%s\n' "$*"; }
fail() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

[ -f "$WEB_DIR/package.json" ] ||
    fail "missing $WEB_DIR/package.json: the web front end sources are required to build the browser application."

command -v pnpm >/dev/null 2>&1 ||
    fail "pnpm is not on PATH; install it with 'corepack enable pnpm' (Node.js 16.13+) or 'npm install -g pnpm'."

command -v node >/dev/null 2>&1 ||
    fail "node is not on PATH; install Node.js 18 or newer from https://nodejs.org."

info "==> Building the WebAssembly engine"
sh "$SCRIPT_DIR/build-wasm.sh"

info ""
info "==> Installing web dependencies"
(
    cd "$REPO_ROOT"
    if [ -f "$WEB_DIR/pnpm-lock.yaml" ]; then
        pnpm --dir "$WEB_DIR" install --frozen-lockfile
    else
        info "note: no pnpm-lock.yaml yet; running a plain pnpm install."
        pnpm --dir "$WEB_DIR" install
    fi
)

info ""
info "==> Building the web application"
(
    cd "$REPO_ROOT"
    pnpm --dir "$WEB_DIR" build
)

[ -f "$DIST_DIR/index.html" ] ||
    fail "the web build finished but $DIST_DIR/index.html is missing; check web/package.json scripts."

info ""
info "web application: $DIST_DIR"
info "serve it locally with: python3 -m http.server -d web/dist 8000"
