#!/usr/bin/env bash
# Native entry point invoking the pure-Rust revayat-comic CLI binary (no Python required).
set -euo pipefail
root="$(CDPATH="" cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
binary="${REVAYAT_BIN:-}"
if [ -z "$binary" ]; then
    for candidate in "$root/bin/revayat-comic" "$(command -v revayat-comic 2>/dev/null || true)"; do
        if [ -f "$candidate" ] && [ -x "$candidate" ]; then
            binary="$candidate"
            break
        fi
    done
fi
if [ ! -f "$binary" ] || [ ! -x "$binary" ]; then
    printf '%s [ERROR] [installer] revayat-comic binary not found; place the signed release in bin/, add it to PATH, or set REVAYAT_BIN.\n' "$(date -u '+%Y-%m-%dT%H:%M:%SZ')" >&2
    exit 1
fi
if [[ $binary != */* ]]; then
    binary="./$binary"
fi
exec "$binary" install --repo "$root" "$@"
