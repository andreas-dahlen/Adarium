#!/usr/bin/env bash
#
# Assembles the editor-neutral distribution of depend:
#
#   target/dist/<platform>/depend      release executable
#   target/dist/<platform>/frontend/   built depend-frontend (staging/)
#
# The frontend/ name and its placement next to the executable mirror the
# release lookup in src/config_server/resolve_frontend_dir.rs
# (<executable dir>/frontend/). Change them together.
#
# Builds are native only. This script copies the host's `cargo build --release`
# output; the platform argument names the output directory and is checked
# against the host. It does not cross-compile. Only linux-x64 is supported.
#
# This script does not build anything: run `just build-release` and
# `just build-frontend` first (or `just dist`, which does both).

set -euo pipefail

usage() {
    echo "usage: $0 <platform>    (supported: linux-x64)" >&2
}

fail() {
    echo "assemble-dist: $*" >&2
    exit 1
}

# --- Validate the platform before any path is built from it. -------------------

if [[ $# -ne 1 ]]; then
    usage
    exit 2
fi

PLATFORM="$1"

case "$PLATFORM" in
    linux-x64)
        expected_os="Linux"
        expected_arch="x86_64"
        ;;
    *)
        echo "assemble-dist: unsupported platform '$PLATFORM'" >&2
        usage
        exit 2
        ;;
esac

host_os="$(uname -s)"
host_arch="$(uname -m)"

if [[ "$host_os" != "$expected_os" || "$host_arch" != "$expected_arch" ]]; then
    fail "platform '$PLATFORM' needs a $expected_os $expected_arch host, but this is $host_os $host_arch (builds are native only)"
fi

# --- Verify inputs before touching the destination. ----------------------------

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
BINARY="$ROOT_DIR/target/release/depend"
FRONTEND="$ROOT_DIR/staging"
DIST_ROOT="$ROOT_DIR/target/dist"
DEST="$DIST_ROOT/$PLATFORM"

[[ -f "$BINARY" && -x "$BINARY" ]] \
    || fail "release executable not found at $BINARY (run 'just build-release')"

[[ -f "$FRONTEND/index.html" ]] \
    || fail "frontend build not found at $FRONTEND/index.html (run 'just build-frontend')"

# --- Assemble into a temporary sibling, then swap it in. -----------------------
# A failure part-way leaves the previous distribution untouched, and nothing
# outside $DEST is replaced.

mkdir -p "$DIST_ROOT"
STAGE="$(mktemp -d "$DIST_ROOT/.$PLATFORM.XXXXXX")"
trap 'rm -rf -- "$STAGE"' EXIT
chmod 755 "$STAGE"

install -m 755 "$BINARY" "$STAGE/depend"
mkdir "$STAGE/frontend"
cp -R -- "$FRONTEND/." "$STAGE/frontend/"

rm -rf -- "$DEST"
mv -- "$STAGE" "$DEST"

echo "Assembled $DEST"
