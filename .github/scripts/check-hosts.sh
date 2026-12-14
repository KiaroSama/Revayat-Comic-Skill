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
hermes)
# Load the official Hermes compatibility module without starting a model session.
echo "Hermes Agent 1.0.3 / Agent Plugins loader"
git clone --quiet --depth=1 --branch v1.0.3 https://github.com/NousResearch/hermes-agent.git "$scratch/hermes"
[[ $(git -C "$scratch/hermes" rev-parse HEAD) == 0d1146454c1f98757ec420f14ab480c29dc8367e ]]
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
assert [s.name for s in plugin.skills] == ["revayat-comic"]
skill, = plugin.skills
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
assert.deepEqual(skills.map(skill => skill.name), root ? ["revayat-comic"] : []);
if (root) assert.equal(skills[0].filePath, join(root, "skills/revayat-comic/SKILL.md"));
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
echo "Muse Code 1.4.28-R10562.1 / local marketplace"
curl --fail --silent --show-error --location --retry 2 --max-time 120 --proto '=https' \
    'https://lookaside.facebook.com/lookaside/muse/download/?channel=muse&version=1.4.28-R10562.1&file=muse-x86-linux' \
    --output "$scratch/muse"
printf '%s  %s\n' 987080744b3928c3dd9b6ad1165632991b089c044609af7daec1efcd303d4202 "$scratch/muse" | sha256sum -c -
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
    and [.effective_capabilities[].stable_id] == ["plugin:revayat-comic:revayat-comic"]
' inspected.json
check_resources "$(jq -er .record.cache_path inspected.json)/skills/revayat-comic"
;;
*) echo "Unknown loader" >&2; exit 1 ;;
esac
[[ $(cat chapter.txt) == "Keep this chapter." ]]
