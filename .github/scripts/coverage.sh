#!/usr/bin/env bash
# Measure the full workspace on the hosted Linux x64 test runner.
set -euo pipefail
[[ $RUNNER_OS == Linux && $RUNNER_ARCH == X64 ]]
tools=$(mktemp -d "$RUNNER_TEMP/coverage.XXXXXXXX")
trap 'rm -rf -- "$tools"' EXIT
rustup component add llvm-tools-preview
curl --fail --silent --show-error --location --retry 3 --proto '=https' \
    https://github.com/taiki-e/cargo-llvm-cov/releases/download/v0.9.4/cargo-llvm-cov-x86_64-unknown-linux-gnu.tar.gz \
    -o "$tools/coverage.tar.gz"
printf '%s  %s\n' d01fe75620737e7319bedcee93cd3a44d312ed0c0702cff6d4ea3e1a1f98b482 \
    "$tools/coverage.tar.gz" | sha256sum -c -
tar -xzf "$tools/coverage.tar.gz" -C "$tools"
export PATH="$tools:$PATH"
cargo llvm-cov --workspace --locked --no-fail-fast --json --summary-only --output-path "$tools/report.json"
jq -er '.data[0].totals | {functions, lines, regions}' "$tools/report.json"
jq -r '.data[0].files[] | [.filename, .summary.functions.covered, .summary.functions.count] | @tsv' "$tools/report.json"
read -r covered total < <(jq -er '.data[0].totals.functions | [.covered, .count] | @tsv' "$tools/report.json")
(( total > 0 && covered <= total ))
percent=$(awk -v n="$covered" -v d="$total" 'BEGIN {printf "%.2f%%", n*100/d}')
echo "Workspace function coverage: $covered of $total ($percent)" | tee -a "$GITHUB_STEP_SUMMARY"
echo "percent=$percent" >> "$GITHUB_OUTPUT"
if (( 100 * covered <= 85 * total )); then
    echo "::error::Workspace function coverage must exceed 85%"
    exit 1
fi
