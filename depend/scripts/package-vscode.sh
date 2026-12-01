#!/usr/bin/env bash
#
# Stages the assembled distribution into the VS Code extension:
#
#   target/dist/<platform>/  ->  depend-vscode/bin/<platform>/
#
# The extension runs bin/<process.platform>-<process.arch>/depend
# (depend-vscode/src/config/resolveSettings.ts), and config-server finds
# frontend/ next to that executable.
#
# This script builds nothing. Run `just dist` first (`just build-vscode` does).
# Only linux-x64 is supported, and builds are native only.

set -euo pipefail

usage() {
    echo "usage: $0 <platform>    (supported: linux-x64)" >&2
}

fail() {
    echo "package-vscode: $*" >&2
    exit 1
}

# --- Validate the platform before any path is built from it. -------------------

if [[ $# -ne 1 ]]; then
    usage
    exit 2
fi

PLATFORM="$1"

case "$PLATFORM" in
    linux-x64) ;;
    *)
        echo "package-vscode: unsupported platform '$PLATFORM'" >&2
        usage
        exit 2
        ;;
esac

# --- Verify the distribution before touching the extension. --------------------

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
DIST="$ROOT_DIR/target/dist/$PLATFORM"
BIN_ROOT="$ROOT_DIR/depend-vscode/bin"
DEST="$BIN_ROOT/$PLATFORM"

[[ -f "$DIST/depend" && -x "$DIST/depend" ]] \
    || fail "distribution executable not found at $DIST/depend (run 'just dist')"

[[ -f "$DIST/frontend/index.html" ]] \
    || fail "distribution frontend not found at $DIST/frontend/index.html (run 'just dist')"

# --- Copy into a temporary sibling, then swap it in. ---------------------------
# A failure part-way leaves the previous bin/<platform>/ untouched, and nothing
# outside $DEST is replaced.

mkdir -p "$BIN_ROOT"
STAGE="$(mktemp -d "$BIN_ROOT/.$PLATFORM.XXXXXX")"
trap 'rm -rf -- "$STAGE"' EXIT
chmod 755 "$STAGE"

cp -R -- "$DIST/." "$STAGE/"

rm -rf -- "$DEST"
mv -- "$STAGE" "$DEST"

echo "Staged $DIST into $DEST"
