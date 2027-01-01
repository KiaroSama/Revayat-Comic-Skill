#!/usr/bin/env bash
# Build a local Muse catalog from the checked-out commit. Keep it outside the
# payload so writing the digest cannot change the package being verified.
set -euo pipefail
umask 077

root=$(cd -- "$(dirname -- "$0")/.." && pwd -P)
parent=$(cd -- "${1:?Pass an existing parent directory for the marketplace}" && pwd -P)
if [[ $(git -C "$root" rev-parse --show-toplevel) != "$root" ]]; then
    echo "Run this script from a Git checkout of Revayat Comic." >&2
    exit 1
fi
stage=$(mktemp -d "$parent/revayat-marketplace.XXXXXXXX")
profile=
complete=false
cleanup() {
    if [[ -n "$profile" ]]; then rm -rf -- "$profile"; fi
    if [[ "$complete" != true ]]; then rm -rf -- "$stage"; fi
}
trap cleanup EXIT
profile=$(mktemp -d "$stage/.profile.XXXXXXXX")
package="$stage/revayat-comic"
mkdir "$package"
git -C "$root" archive --format=tar HEAD -- .muse-plugin/plugin.json LICENSE skills/revayat-comic skills/persian skills/persian-writing skills/avoid-ai-writing skills/ux-writing |
    tar -xf - -C "$package"

# Let Muse compute its own canonical package digest in a disposable profile.
digest=$(
    cd "$profile"
    HOME="$profile" XDG_CONFIG_HOME="$profile/.config" XDG_CACHE_HOME="$profile/.cache" \
        XDG_DATA_HOME="$profile/.local/share" muse plugins install "$package" --json |
        jq -er '.installed.package_sha256 | select(test("^sha256:[0-9a-f]{64}$"))'
)
jq --arg digest "$digest" '{
    schemaVersion: 1,
    source: "local",
    plugins: [{
        name, description, version,
        install: {transport: "local-path", source: "./revayat-comic"},
        integrity: {digest: $digest},
        availability: {status: "available"}
    }]
}' "$package/.muse-plugin/plugin.json" > "$stage/marketplace.json"
complete=true
printf '%s\n' "$stage/marketplace.json"
