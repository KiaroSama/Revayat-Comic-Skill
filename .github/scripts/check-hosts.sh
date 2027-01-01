#!/usr/bin/env bash
# Verify actual host discovery with empty profiles, outside the checkout.
set -euo pipefail
umask 077
[[ ${GITHUB_ACTIONS:-} == true && ${RUNNER_OS:-} == Linux && ${RUNNER_ARCH:-} == X64 ]]
repo=$(cd -- "$(dirname -- "$0")/../.." && pwd -P)
portable=$(cd -- "${1:?Pass the extracted portable plugin directory}" && pwd -P)
version=$(jq -er .version "$portable/plugin.json")
scratch=$(mktemp -d "${RUNNER_TEMP:?}/revayat-hosts.XXXXXXXX")
cleanup() {
    if [[ $scratch == "$RUNNER_TEMP"/revayat-hosts.* && ! -L $scratch ]]; then
        rm -rf -- "$scratch"
    fi
}
trap cleanup EXIT
export HOME="$scratch/پروفایل آزمایشی" XDG_CONFIG_HOME="$scratch/config" XDG_CACHE_HOME="$scratch/cache"
export XDG_DATA_HOME="$scratch/data" XDG_STATE_HOME="$scratch/state" HERMES_HOME="$scratch/hermes-home"
export PI_CODING_AGENT_DIR="$HOME/.pi/agent" PI_SKIP_VERSION_CHECK=1
mkdir -p "$HOME" "$scratch/فصل اول"
cd "$scratch/فصل اول"
printf '%s\n' 'Keep this chapter.' > chapter.txt

check_resources() {
    for file in SKILL.md references/native-documents.md references/worksheet-translation.md \
        references/lettering-workflow.md references/delivery.md assets/fonts/Vazir-Regular.ttf; do
        cmp "$repo/skills/revayat-comic/$file" "$1/$file"
    done
}

case "${2:?Select one host}" in
claude)
# Register the extracted marketplace in a disposable profile.
export CLAUDE_CONFIG_DIR="$HOME/.claude"
id=revayat-comic@revayat-comic-skill
claude plugin marketplace add "$portable"
claude plugin install "$id" --scope user
claude plugin list --json > installed.json
installed=$(jq -er --arg id "$id" '
    map(select(.id == $id)) | select(length == 1) | .[0]
    | select(.enabled and .scope == "user" and ((.errors // []) | length == 0))
    | .readFromFolder // .installPath' installed.json)
[[ $(jq -er .version "$installed/.claude-plugin/plugin.json") == "$version" ]]
check_resources "$installed/skills/revayat-comic"
cmp "$repo/docs/brand/Logo.png" "$installed/docs/brand/Logo.png"
claude plugin uninstall "$id" --scope user
claude plugin list --json | jq -e --arg id "$id" 'all(.[]; .id != $id)'
claude plugin marketplace remove revayat-comic-skill
;;
cline)
# Use Cline's Agent Plugins search path, separate from its executable plugins.
echo "Cline Core 0.2.3 / Agent Plugins discovery and rollback"
npm install --prefix "$scratch" --ignore-scripts --no-save --no-fund --no-audit @cline/core@0.2.3
cat > "$scratch/discover.mts" <<'CLINE'
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { loadAgentPluginPackages, parseAgentSkillMarkdown } from "@cline/core";

const [root, version, original, state] = process.argv.slice(2);
const name = "revayat-comic";
const { plugins, skills, mcpServers, diagnostics } = await loadAgentPluginPackages(
    state === "disabled" ? { disabledPluginNames: [name] } : {},
);
assert.deepEqual(diagnostics, []);
assert.deepEqual(mcpServers, []);
if (state === "removed" || state === "disabled") {
    assert.deepEqual(plugins, []);
    assert.deepEqual(skills, []);
} else {
    assert.deepEqual(plugins.map(p => p.manifest.name), [name]);
    assert.equal(plugins[0].manifest.version, version);
    const names = ["avoid-ai-writing", "persian", "persian-writing", name, "ux-writing"];
    assert.deepEqual(skills.map(s => s.metadata.name).sort(), names);
    for (const entry of skills) {
        assert.equal(entry.filePath, join(root, "skills", entry.metadata.name, "SKILL.md"));
    }
    const skill = skills.find(s => s.metadata.name === name);
    assert(skill);
    assert.equal(skill.filePath, join(root, "skills", name, "SKILL.md"));
    assert.equal(skill.metadata.metadata?.version, version);
    const parsed = parseAgentSkillMarkdown(readFileSync(skill.filePath, "utf8"), name);
    const body = readFileSync(original, "utf8").replace(/^---\n[\s\S]*?\n---\n/, "").trim();
    assert(body.includes("## Step 11: Export and report"));
    assert.equal(parsed.instructions, state === "custom" ? body + "\nLocal customization." : body);
}
console.log("Cline", state, skills.map(skill => skill.filePath));
CLINE
tools="$repo/integrations/opencode/node_modules"
"$tools/.bin/tsc" --noEmit --strict --target ES2023 --module preserve --skipLibCheck \
    --typeRoots "$tools/@types" --types node "$scratch/discover.mts"
active="$HOME/.agents/plugins/revayat-comic"
entry=skills/revayat-comic/SKILL.md
cline_listing() {
    timeout -k 5s 60s node "$scratch/discover.mts" "$active" "$version" "$repo/$entry" "$1"
}
mkdir -p "$(dirname "$active")"
cp -R "$portable" "$active"
sed -i '$ a Local customization.' "$active/$entry"
cline_listing custom
mv "$active" "$scratch/backup"
cp -R "$portable" "$active"
cline_listing current
check_resources "$active/skills/revayat-comic"
cline_listing disabled
mv "$active" "$scratch/upgrade"
mv "$scratch/backup" "$active"
cline_listing custom
mv "$active" "$scratch/removed"
cline_listing removed
;;
vtcode)
echo "VT Code 0.192.4 / portable plugin"
curl --fail --silent --show-error --location --retry 2 --max-time 120 --proto '=https' \
    'https://github.com/vinhnx/VTCode/releases/download/0.192.4/vtcode-0.192.4-x86_64-unknown-linux-gnu.tar.gz' \
    --output "$scratch/vtcode.tar.gz"
printf '%s  %s\n' 39b8b53a451c742a0c052e2b601e74bd809a47fc503c3034eb66cadb72441e6a \
    "$scratch/vtcode.tar.gz" | sha256sum -c -
mkdir "$scratch/vt"
tar -xzf "$scratch/vtcode.tar.gz" -C "$scratch/vt"
vt_plugins() {
    # Plugin commands still check provider credentials at startup. No model runs here.
    timeout -k 5s 45s "$scratch/vt/vtcode" --provider ollama --model qwen4:35b-a3b plugins "$@" </dev/null
}
active="$HOME/.agents/plugins/revayat-comic"
skill="$active/skills/revayat-comic"
vt_discovery() {
    vt_plugins list | tee "$scratch/list"
    [[ $(grep -Fc 'revayat-comic (v' "$scratch/list") == 1 ]]
    grep -F "revayat-comic (v$version)" "$scratch/list" | grep -F ' 5 skill(s), 0 MCP server(s)'
    vt_plugins info revayat-comic | tee "$scratch/info"
    grep -Fx "Root: $active" "$scratch/info"
    grep -Fx "  - revayat-comic ($skill/SKILL.md)" "$scratch/info"
    for name in persian persian-writing avoid-ai-writing ux-writing; do
        grep -Fx "  - $name ($active/skills/$name/SKILL.md)" "$scratch/info"
        diff -qr --no-dereference "$repo/skills/$name" "$active/skills/$name"
    done
    diff -qr --no-dereference "$1" "$skill"
}
# The validator skips invalid skills, so require an explicit discovery count.
vt_plugins validate "$portable" | tee "$scratch/validation"
grep -Fx 'Valid plugin: revayat-comic' "$scratch/validation"
grep -Fx 'Skills: 5' "$scratch/validation"
vt_plugins add "$portable" --name revayat-comic
vt_discovery "$repo/skills/revayat-comic"
cp -R "$repo/skills/revayat-comic" "$scratch/custom"
printf '\nLocal customization.\n' >> "$scratch/custom/SKILL.md"
cp "$scratch/custom/SKILL.md" "$skill/SKILL.md"
mv "$active" "$scratch/backup"
vt_plugins add "$portable" --name revayat-comic
vt_discovery "$repo/skills/revayat-comic"
vt_plugins remove revayat-comic
mv "$scratch/backup" "$active"
vt_discovery "$scratch/custom"
vt_plugins remove revayat-comic
remaining=$(vt_plugins list)
[[ ! -e "$active" && "$remaining" != *revayat-comic* ]]
;;
hermes)
# Load the official Hermes compatibility module without starting a model session.
echo "Hermes Agent 1.0.8 / Agent Plugins loader"
git clone --quiet --depth=1 --branch v1.0.8 https://github.com/NousResearch/hermes-agent.git "$scratch/hermes"
[[ $(git -C "$scratch/hermes" rev-parse HEAD) == a6a705983d77be85fa50121eb5f7768f4f6c321d ]]
# Only the YAML reader is needed for portable skills. Use its pure Python wheel.
python3 -m pip install --disable-pip-version-check --no-deps --only-binary=:all: \
    --target "$scratch/yaml" --require-hashes -r /dev/stdin <<'REQUIREMENTS'
ruamel.yaml==0.18.16 --hash=sha256:048f26d64245bae57a4f9ef6feb5b552a386830ef7a826f235ffb804c59efbba
REQUIREMENTS
PYTHONPATH="$scratch/hermes:$scratch/yaml" python3 - "$portable" "$version" <<'HERMES'
from pathlib import Path
import sys
from hermes_cli.agent_plugins import load_agent_plugin

root = Path(sys.argv[1])
plugin = load_agent_plugin(root, Path.cwd() / "hermes-data")
assert plugin.name == "revayat-comic" and plugin.version == sys.argv[2]
assert not plugin.diagnostics, plugin.diagnostics
assert not plugin.mcp_servers
assert sorted(s.name for s in plugin.skills) == ["avoid-ai-writing", "persian", "persian-writing", "revayat-comic", "ux-writing"]
for entry in plugin.skills:
    assert entry.skill_md == root / "skills" / entry.name / "SKILL.md"
skill = next(s for s in plugin.skills if s.name == "revayat-comic")
assert skill.skill_md == root / "skills/revayat-comic/SKILL.md"
assert skill.frontmatter["metadata"]["version"] == plugin.version
print("Hermes discovered", skill.skill_md)
HERMES
check_resources "$portable/skills/revayat-comic"
;;
pi)
# Use the CLI for the registration and a fresh SDK process for each listing.
echo "Pi 1.10.0 / local package"
npm install --prefix "$scratch" --ignore-scripts --no-save --no-fund --no-audit \
    @earendil-works/pi-coding-agent@1.10.0
pi="$scratch/node_modules/.bin/pi"
cat > "$scratch/discover.mts" <<'PI'
import assert from "node:assert/strict";
import { join } from "node:path";
import { DefaultResourceLoader } from "@earendil-works/pi-coding-agent";

const agentDir = process.env.PI_CODING_AGENT_DIR;
assert(agentDir);
const loader = new DefaultResourceLoader({ cwd: process.cwd(), agentDir, noExtensions: true });
await loader.reload();
const { skills, diagnostics } = loader.getSkills();
const root = process.argv[2];
assert.deepEqual(diagnostics, []);
assert.deepEqual(skills.map(skill => skill.name).sort(), root ? ["avoid-ai-writing", "persian", "persian-writing", "revayat-comic", "ux-writing"] : []);
if (root) for (const skill of skills) {
    assert.equal(skill.filePath, join(root, "skills", skill.name, "SKILL.md"));
}
console.log("Pi discovered", skills.map(skill => skill.filePath));
PI
"$pi" install "$portable"
node "$scratch/discover.mts" "$portable"
"$pi" remove "$portable"
node "$scratch/discover.mts"
check_resources "$portable/skills/revayat-comic"
;;
muse)
# The catalog is a sibling of the payload. Verify the digest again in a fresh profile.
echo "Muse Code 1.5.1-R11278.1 / local marketplace"
curl --fail --silent --show-error --location --retry 2 --max-time 120 --proto '=https' \
    'https://lookaside.facebook.com/lookaside/muse/download/?channel=muse&version=1.5.1-R11278.1&file=muse-x86-linux' \
    --output "$scratch/muse"
printf '%s  %s\n' 2b1058e2aff3ed9e5d80c07a9e293ba90f27409efae0b1d9dff728c32197fbec "$scratch/muse" | sha256sum -c -
chmod 700 "$scratch/muse"
export PATH="$scratch:$PATH"
catalog=$(bash "$repo/install/muse-marketplace.sh" "$PWD")
payload=$(dirname -- "$catalog")/revayat-comic
[[ ! -e "$payload/marketplace.json" && ! -e "$payload/.muse-plugin/marketplace.json" ]]
digest=$(jq -er '.plugins | select(length == 1) | .[0].integrity.digest' "$catalog")
muse plugins validate "$payload" --json | jq -e '.valid'
muse plugins marketplace add revayat "$catalog" --json |
    jq -e '.marketplace | .plugin_count == 1 and .skipped == []'
muse plugins install revayat-comic@revayat --json |
    jq -e --arg digest "$digest" '.installed | .enabled and .package_sha256 == $digest'
muse plugins inspect revayat-comic --json > inspected.json
jq -e --arg version "$version" '
    .active and .valid and .plugin.version == $version and .plugin.manifest_family == "native"
    and ([.effective_capabilities[].stable_id] | sort) == ["plugin:revayat-comic:avoid-ai-writing","plugin:revayat-comic:persian","plugin:revayat-comic:persian-writing","plugin:revayat-comic:revayat-comic","plugin:revayat-comic:ux-writing"]
' inspected.json
check_resources "$(jq -er .record.cache_path inspected.json)/skills/revayat-comic"
;;
*) echo "Unknown loader" >&2; exit 1 ;;
esac
printf '%s\n' 'Keep this chapter.' | cmp - chapter.txt
