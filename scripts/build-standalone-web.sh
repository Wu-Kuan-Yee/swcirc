#!/bin/sh
# Produce a self-contained variant of the web application in which the
# WebAssembly engine is embedded as base64 instead of being fetched at runtime.
#
# Usage: ./scripts/build-standalone-web.sh
#
# Output: web/dist-standalone
#
# Why: some embedded WebViews (HarmonyOS ArkWeb rawfile pages, file:// pages,
# webviews with local file access disabled) cannot fetch a separate .wasm file.
# The web front end loader honours a `globalThis.__SWCIRC_WASM_BASE64__` global:
# it decodes the string with atob and instantiates the module from bytes.
#
# Requires: web/dist (run scripts/build-web.sh) and web/public/swcirc.wasm
#           (run scripts/build-wasm.sh); Node.js or Python 3 for the encoding.
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
DIST_DIR="$REPO_ROOT/web/dist"
OUT_DIR="$REPO_ROOT/web/dist-standalone"
WASM_FILE="$REPO_ROOT/web/public/swcirc.wasm"
INLINE_FILE="$OUT_DIR/swcirc-wasm-inline.js"

info() { printf '%s\n' "$*"; }
fail() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

[ -f "$DIST_DIR/index.html" ] ||
    fail "missing $DIST_DIR/index.html; run scripts/build-web.sh first."
[ -f "$WASM_FILE" ] ||
    fail "missing $WASM_FILE; run scripts/build-wasm.sh first."

# Guard the recursive delete below against an unexpected REPO_ROOT.
case "$OUT_DIR" in
    "$REPO_ROOT"/web/dist-standalone) : ;;
    *) fail "refusing to remove unexpected path: $OUT_DIR" ;;
esac

info "==> Copying $DIST_DIR to $OUT_DIR"
rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR"
cp -R "$DIST_DIR/." "$OUT_DIR/"

info "==> Embedding swcirc.wasm as base64"
if command -v node >/dev/null 2>&1; then
    node - "$WASM_FILE" "$INLINE_FILE" "$OUT_DIR/index.html" <<'NODE'
const fs = require("fs");
const [wasmPath, inlinePath, htmlPath] = process.argv.slice(2);
const marker = '<script src="swcirc-wasm-inline.js"></script>';
const b64 = fs.readFileSync(wasmPath).toString("base64");
fs.writeFileSync(inlinePath, 'globalThis.__SWCIRC_WASM_BASE64__ = "' + b64 + '";\n');
let html = fs.readFileSync(htmlPath, "utf8");
if (!html.includes(marker)) {
  const script = html.match(/<script\b[^>]*\bsrc=[^>]*>\s*<\/script>/i);
  const moduleScript = html.match(/<script\b[^>]*type=["']module["'][^>]*>/i);
  const at = script ? script.index : moduleScript ? moduleScript.index : -1;
  if (at >= 0) {
    html = html.slice(0, at) + "  " + marker + "\n  " + html.slice(at);
  } else {
    html = html.replace(/<\/head>/i, "  " + marker + "\n</head>");
  }
  fs.writeFileSync(htmlPath, html);
}
NODE
elif command -v python3 >/dev/null 2>&1; then
    python3 - "$WASM_FILE" "$INLINE_FILE" "$OUT_DIR/index.html" <<'PY'
import base64
import re
import sys

wasm_path, inline_path, html_path = sys.argv[1:4]
marker = '<script src="swcirc-wasm-inline.js"></script>'
with open(wasm_path, "rb") as handle:
    b64 = base64.b64encode(handle.read()).decode("ascii")
with open(inline_path, "w", encoding="utf-8") as handle:
    handle.write('globalThis.__SWCIRC_WASM_BASE64__ = "%s";\n' % b64)
with open(html_path, encoding="utf-8") as handle:
    html = handle.read()
if marker not in html:
    match = re.search(r'<script\b[^>]*\bsrc=[^>]*>\s*</script>', html, re.I)
    if not match:
        match = re.search(r'<script\b[^>]*type=["\']module["\'][^>]*>', html, re.I)
    if match:
        html = html[: match.start()] + "  " + marker + "\n  " + html[match.start():]
    else:
        html = re.sub(r"</head>", "  " + marker + "\n</head>", html, count=1, flags=re.I)
    with open(html_path, "w", encoding="utf-8") as handle:
        handle.write(html)
PY
else
    fail "Node.js or Python 3 is required to base64-encode the engine."
fi

# The standalone build must not ship the external module twice.
rm -f "$OUT_DIR/swcirc.wasm"

[ -f "$INLINE_FILE" ] || fail "failed to write $INLINE_FILE."
grep -q 'swcirc-wasm-inline.js' "$OUT_DIR/index.html" ||
    fail "failed to reference swcirc-wasm-inline.js from $OUT_DIR/index.html."
[ ! -f "$OUT_DIR/swcirc.wasm" ] ||
    fail "swcirc.wasm is still present in the standalone build."

info ""
info "standalone web application: $OUT_DIR"
info "inline engine script:       $INLINE_FILE ($(wc -c <"$INLINE_FILE" | tr -d ' ') bytes)"
info "Open $OUT_DIR/index.html through an embedded WebView or a static server."
