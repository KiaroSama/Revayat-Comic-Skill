#!/usr/bin/env bash
# Run only in the unprivileged Linux x64 artifact job.
set -euo pipefail
[[ ${GITHUB_ACTIONS:-} == true && $RUNNER_OS == Linux && $RUNNER_ARCH == X64 ]]
umask 077
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd -P)
binary="$repo/bin/revayat-comic"
test -x "$binary"
work=$(mktemp -d "${RUNNER_TEMP:?}/revayat-mcp.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
export HOME="$work/profile" XDG_CONFIG_HOME="$work/config" XDG_CACHE_HOME="$work/cache"
export NO_COLOR=1
mkdir -p "$HOME/.gemini/config" "$work/tools" "$work/پروژه آزمایشی"

# The two clients use their own configuration locations in a disposable profile.
jq --arg binary "$binary" '.mcpServers["revayat-comic"].command = $binary' \
  "$repo/integrations/gemini/settings.example.json" > "$HOME/.gemini/settings.json"
jq --arg binary "$binary" '.mcpServers["revayat-comic"].command = $binary' \
  "$repo/integrations/antigravity/mcp_config.example.json" > "$HOME/.gemini/config/mcp_config.json"
cd "$work/پروژه آزمایشی"
timeout -k 10s 150s npm install --prefix "$work/tools" --ignore-scripts --no-save --no-audit --no-fund \
  @anthropic-ai/mcpb@2.1.2 @google/gemini-cli@0.74.1
tools="$work/tools/node_modules/.bin"
# The validator resolves the icon relative to the manifest, as in the Windows bundle.
mkdir "$work/desktop"
cp "$repo/integrations/claude-desktop/manifest.json" "$work/desktop/manifest.json"
cp "$repo/docs/brand/Logo.png" "$work/desktop/icon.png"
timeout -k 5s 30s "$tools/mcpb" validate "$work/desktop/manifest.json"
# Restrict workspace trust to this invocation in the empty test directory.
GEMINI_CLI_TRUST_WORKSPACE=true timeout -k 5s 60s "$tools/gemini" mcp list </dev/null 2>&1 | tee "$work/gemini-list"
grep -E 'revayat-comic: .*serve --stdio .*Connected' "$work/gemini-list"

url=https://github.com/google-antigravity/antigravity-cli/releases/download/1.6.1/agy_cli_linux_x64.tar.gz
digest=773d7e6bdcd48d5d522e09ffa100b56d3247a95d570f41ad72fe4ce4dd2f963b
curl --proto '=https' --retry 2 --retry-max-time 120 --max-time 90 -fsSL "$url" -o "$work/agy.tar.gz"
printf '%s  %s\n' "$digest" "$work/agy.tar.gz" | sha256sum --check --strict
tar -xOzf "$work/agy.tar.gz" antigravity > "$work/agy"
chmod 700 "$work/agy"
timeout -k 5s 30s "$work/agy" mcp list </dev/null 2>&1 | tee "$work/agy-list"
grep -F 'revayat-comic' "$work/agy-list"

# Exercise skill discovery in a separate profile with no configured MCP server.
(
  export HOME="$work/پروفایل مهارت" XDG_CONFIG_HOME="$work/skill-config" XDG_CACHE_HOME="$work/skill-cache"
  mkdir -p "$HOME" "$work/بسته مهارت"
  printf 'Keep this chapter.\n' > chapter.txt
  unzip -q "$repo"/dist/*-portable.zip -d "$work/بسته مهارت"
  portable="$work/بسته مهارت/revayat-comic"
  active="$HOME/Revayat Comic"
  skill=skills/revayat-comic
  gemini_cli() {
    GEMINI_CLI_TRUST_WORKSPACE=true timeout -k 5s 60s "$tools/gemini" "$@" </dev/null
  }
  check_listing() {
    local listing="$work/skills.log" entry
    gemini_cli skills list | tee "$listing"
    [[ $(grep -Fxc 'revayat-comic [Enabled]' "$listing") == 1 ]]
    entry=$(sed -n 's/^[[:space:]]*Location:[[:space:]]*//p' "$listing")
    [[ $entry == "$active/$skill/SKILL.md" ]]
    grep -Fx "  Description: $1" "$listing" >/dev/null
    for file in references/worksheet-translation.md references/lettering-workflow.md \
        references/delivery.md assets/fonts/Vazir-Regular.ttf assets/fonts/Estedad-Regular.ttf; do
      cmp "$repo/$skill/$file" "$(dirname "$entry")/$file"
    done
  }

  # Give the older copy a distinct description so each fresh listing proves
  # which directory Gemini read through the same registered path.
  cp -R "$portable" "$active"
  previous='Local rollback fixture.'
  sed -i "s/^description: .*/description: $previous/" "$active/$skill/SKILL.md"
  gemini_cli extensions link "$active" --consent
  check_listing "$previous"
  mv "$active" "$work/backup"
  mv "$portable" "$active"
  check_listing "$(sed -n 's/^description: //p' "$repo/$skill/SKILL.md")"
  cmp "$repo/$skill/SKILL.md" "$active/$skill/SKILL.md"
  mv "$active" "$portable"
  mv "$work/backup" "$active"
  check_listing "$previous"
  gemini_cli extensions uninstall revayat-comic
  gemini_cli skills list | grep -Fx 'No skills discovered.'
  [[ -f "$active/$skill/SKILL.md" ]]
  cmp chapter.txt <(printf 'Keep this chapter.\n')
)
