#!/usr/bin/env bash
set -euo pipefail
[[ ${GITHUB_ACTIONS:-} == true && $RUNNER_OS == Linux && $RUNNER_ARCH == X64 ]]
scratch=$(mktemp -d "$RUNNER_TEMP/antigravity.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
export HOME="$scratch/home" XDG_CONFIG_HOME="$scratch/config" XDG_CACHE_HOME="$scratch/cache"
mkdir "$HOME"
curl --proto '=https' --retry 3 --max-time 180 -fsSL \
    https://github.com/google-antigravity/antigravity-cli/releases/download/1.6.1/agy_cli_linux_x64.tar.gz \
    -o "$scratch/cli.tar.gz"
printf '%s  %s\n' 773d7e6bdcd48d5d522e09ffa100b56d3247a95d570f41ad72fe4ce4dd2f963b "$scratch/cli.tar.gz" | sha256sum -c -
tar -xzf "$scratch/cli.tar.gz" -C "$scratch" antigravity
unzip -q dist/*-antigravity.zip -d "$scratch/نسخه آزمایشی"
cd "$scratch/نسخه آزمایشی/revayat-comic"
report="$scratch/validation.log"
timeout 60 "$scratch/antigravity" plugin validate . 2>&1 | tee "$report"
if grep -Eiq 'only the first [0-9,]+ (bytes )?are loaded' "$report"; then
    echo "Antigravity truncated the skill. Shorten the entry and keep the procedures in references/." >&2
    exit 1
fi
