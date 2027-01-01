#!/usr/bin/env bash
# GitHub-hosted Linux x64. Use only an extracted, reviewed portable package.
set -euo pipefail
[[ ${GITHUB_ACTIONS:-} == true && ${RUNNER_OS:-} == Linux && ${RUNNER_ARCH:-} == X64 ]]
umask 077
source_root=$(realpath -e -- "${1:?pass the extracted portable plugin directory}")
[[ -s "$source_root/plugin.json" && -s "$source_root/.opencode/opencode.json" ]]
scratch=$(mktemp -d "${RUNNER_TEMP:?}/revayat-hosts.XXXXXXXX")
cleanup() {
  if [[ $scratch == "$RUNNER_TEMP"/revayat-hosts.???????? && ! -L "$scratch" ]]; then
    rm -rf -- "$scratch"
  fi
}
trap cleanup EXIT
trap 'exit 130' INT TERM

root="$scratch/Revayat روایت"
mkdir -p "$root" "$scratch/project" "$scratch/home" "$scratch/tmp"
cp -R -- "$source_root/." "$root/"
cd "$scratch/project"
printf 'unrelated work\n' > chapter.txt
main=skills/revayat-comic
reference=references/voice/index.md
font=assets/fonts/Vazir-Regular.ttf
jq -e '.["$schema"] == "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json"
  and .name == "revayat-comic" and (.author.name | length > 0)
  and (.description | length > 0) and (.keywords | index("comics") != null)
  and (.version | test("^[0-9]+[.][0-9]+[.][0-9]+$"))' "$root/plugin.json" >/dev/null
[[ -s "$root/dev.kiro/INSTRUCTIONS.md" && -s "$root/$main/$reference" && -s "$root/$main/$font" ]]
native_skills=(revayat-comic persian persian-writing avoid-ai-writing ux-writing)
[[ $(find "$root/skills" -mindepth 2 -maxdepth 2 -name SKILL.md -type f | wc -l) == 5 ]]
for name in "${native_skills[@]}"; do
    [[ -s "$root/skills/$name/SKILL.md" ]]
done
jq -e '.plugins == ["../"] and (has("skills") | not)' "$root/.opencode/opencode.json" >/dev/null

# Each loader gets a throwaway profile with no model credentials.
host() {
  timeout --kill-after=5s 120s env -i PATH="$PATH" HOME="$profile" LANG=C.UTF-8 CI=true \
    TMPDIR="$scratch/tmp" KIRO_HOME="$profile/.kiro" KIRO_RUNTIME_DIR="$scratch/tmp/runtime" \
    OPENCODE_DISABLE_AUTOUPDATE=1 OPENCODE_DISABLE_MODELS_FETCH=1 OPENCODE_DISABLE_FFF=1 OPENCODE_EXPERIMENTAL_DISABLE_FILEWATCHER=1 \
    "$@" </dev/null
}
download() {
  curl --proto '=https' --proto-redir '=https' --max-redirs 3 --location --fail --silent --show-error \
    --connect-timeout 10 --max-time 100 --speed-limit 1024 --speed-time 20 --output "$2" "$1"
}
opencode() {
  local url=$1 dest=$2 digest=$3 archive="$scratch/$2.tgz"
  download "$url" "$archive"
  [[ $(openssl dgst -sha512 -binary "$archive" | openssl base64 -A) == "$digest" ]] ||
    { echo "Unexpected OpenCode archive digest for $dest" >&2; exit 1; }
  mkdir "$scratch/$dest"
  tar -xzf "$archive" -C "$scratch/$dest" package/bin/opencode
}
check_skill() {
  local path
  path=$(jq -er '(if type == "array" then . else .data end)
    | map(select(.name == "revayat-comic"))
    | select(length == 1) | .[0] | select(.content | contains("# Revayat Comic")
      and contains("## Step 11: Export and report") and contains("references/recovery.md"))
    | .path // .location' "$1") ||
    { echo "Expected one Revayat skill with its full content in $1" >&2; exit 1; }
  [[ $(realpath -e -- "$path") == "$root/$main/SKILL.md" ]] ||
    { echo "Unexpected skill location in $1" >&2; exit 1; }
  cmp "$(dirname "$path")/$reference" "$source_root/$main/$reference"
  cmp "$(dirname "$path")/references/delivery.md" "$source_root/$main/references/delivery.md"
  cmp "$(dirname "$path")/$font" "$source_root/$main/$font"
  for name in "${native_skills[@]:1}"; do
    path=$(jq -er --arg name "$name" '(if type == "array" then . else .data end)
      | map(select(.name == $name)) | select(length == 1) | .[0] | .path // .location' "$1")
    [[ $(realpath -e -- "$path") == "$root/skills/$name/SKILL.md" ]]
    cmp "$path" "$source_root/skills/$name/SKILL.md"
    cmp "$(dirname "$path")/UPSTREAM.md" "$source_root/skills/$name/UPSTREAM.md"
  done
}

case "${2:?Select one host}" in
current)
echo "OpenCode 2.6.6 on Linux x64, project plugin"
profile="$scratch/home/current"
mkdir "$profile"
opencode 'https://registry.npmjs.org/@opencode/cli-linux-x64/-/cli-linux-x64-2.6.6.tgz' v2 \
  'Hf7kfkEGVWB4DVRNYoVuGv6kGZXOeRmyeQQEoRJC1Y8ucGrxjlrdIg5TH8ovSnjq1v/y3PBG3lQolvMNbyVjwA=='
# A new standalone server can answer before the first plugin generation is
# active. Keep a single authenticated loopback connection target per profile.
timeout -k 5s 120s python -I -X utf8 - "$scratch/v2/package/bin/opencode" "$root" "$profile" <<'PY'
import base64
import json
import os
from pathlib import Path
import secrets
import selectors
import subprocess
import sys
import time
from urllib.parse import urlencode, urlparse
from urllib.request import Request, urlopen

binary, root, profile = sys.argv[1:]
query = urlencode({"location[directory]": root})

def session(installed):
    password = secrets.token_urlsafe(32)
    auth = base64.b64encode(("opencode:" + password).encode()).decode()
    env = dict(HOME=profile, PATH=os.environ["PATH"], LANG="C.UTF-8", CI="true",
               OPENCODE_PASSWORD=password, OPENCODE_DISABLE_AUTOUPDATE="1",
               OPENCODE_DISABLE_MODELS_FETCH="1")
    proc = subprocess.Popen([binary, "serve", "--stdio", "--hostname", "127.0.0.1", "--port", "0"],
                            env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    try:
        with selectors.DefaultSelector() as waiter:
            waiter.register(proc.stdout, selectors.EVENT_READ)
            assert waiter.select(timeout=20), "No server address from OpenCode"
        base = json.loads(proc.stdout.readline())["url"].rstrip("/")
        endpoint = urlparse(base)
        assert endpoint.scheme == "http" and endpoint.hostname == "127.0.0.1" and endpoint.port
        def fetch(resource):
            request = Request(f"{base}/api/{resource}?{query}", headers={"Authorization": "Basic " + auth})
            with urlopen(request, timeout=8) as response:
                payload = json.load(response)
            assert payload["location"]["directory"] == root
            return payload["data"]

        end = time.monotonic() + 22
        while True:
            plugins = fetch("plugin")
            local = [p for p in plugins if p["source"]["type"] == "local"]
            # In 2.6.6 the only visible states are active and failed. A pending
            # registration is absent from the list, so never retry a visible failure.
            assert all(p["state"]["status"] == "active" for p in local), local
            active = {p.get("id") for p in plugins if p["state"]["status"] == "active"}
            ready = ("revayat-comic" in active if installed else "opencode.config.skill" in active)
            if ready:
                rows = fetch("skill")
                matches = [s for s in rows if s["name"] == "revayat-comic"]
                if not installed:
                    assert not matches and not local
                    return
                if matches and all(sum(s["name"] == name for s in rows) == 1 for name in ("persian", "persian-writing", "avoid-ai-writing", "ux-writing")):
                    assert [p.get("id") for p in local] == ["revayat-comic"], local
                    Path("v2.json").write_text(json.dumps(rows), encoding="utf-8")
                    return
            if time.monotonic() >= end:
                raise RuntimeError(f"Plugin registration did not settle: {active}, {local}")
            time.sleep(0.25)
    finally:
        proc.stdin.close()
        try:
            proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
            raise
        assert proc.returncode == 0, proc.returncode

session(True)
config = Path(root, ".opencode/opencode.json")
saved = Path("saved-config.json")
config.rename(saved)
try:
    session(False)
finally:
    saved.rename(config)
PY
check_skill v2.json
;;
legacy)
echo "OpenCode 1.19.6 on Linux x64, v1 module"
profile="$scratch/home/legacy"
mkdir "$profile"
opencode 'https://registry.npmjs.org/opencode-linux-x64/-/opencode-linux-x64-1.19.6.tgz' v1 \
  'SUQS023u46+2+wMUej1Cm8VSFpHUd2c6cO4m2r7suRaCgrdIjR1iXr7ebl31xb/gHzaYS65xnj1fxRqHpzhU1A=='
# v1 awaits this package during plugin bootstrap. Resolve it explicitly
# so the discovery check never depends on a background registry request.
config="$profile/.config/opencode"
mkdir -p "$config"
printf '%s\n' '{"private":true}' > "$config/package.json"
npm install --prefix "$config" --ignore-scripts --save-exact --no-audit --no-fund @opencode-ai/plugin@1.19.6
jq -n --arg file "$root/integrations/opencode/v1.ts" \
  '{plugin: ["file://" + ($file | split("/") | map(@uri) | join("/"))]}' > opencode.json
host "$scratch/v1/package/bin/opencode" debug skill --print-logs > v1.json
check_skill v1.json
mv opencode.json saved-config.json
host "$scratch/v1/package/bin/opencode" debug skill --print-logs > removed.json
jq -e 'all(.[]; .name != "revayat-comic")' removed.json >/dev/null
;;
kiro)
echo "Kiro CLI 3.13.0 on Linux x64, local Power"
profile="$scratch/home/kiro"
mkdir "$profile"
download 'https://prod.download.cli.kiro.dev/stable/3.13.0/kirocli-x86_64-linux.zip' "$scratch/kiro.zip"
printf '%s  %s\n' '19440f0d36c9812a8707687c57f35bce4568d2d4cec5ef7d2e078c89f8b77cd4' \
  "$scratch/kiro.zip" | sha256sum -c -
unzip -q "$scratch/kiro.zip" kirocli/bin/kiro-cli -d "$scratch"
kiro="$scratch/kirocli/bin/kiro-cli"
host "$kiro" powers install "$root"
entry=$(find "$profile" -type f -path "*/$main/SKILL.md")
[[ -n $entry && -f $entry ]]
package=${entry%/"$main"/SKILL.md}
for asset in plugin.json dev.kiro/INSTRUCTIONS.md "$main/SKILL.md" "$main/$reference" "$main/$font"; do
  cmp "$package/$asset" "$source_root/$asset"
done
host "$kiro" powers uninstall revayat-comic
[[ ! -e $entry ]]
;;
*) echo "Unknown loader" >&2; exit 1 ;;
esac
cmp chapter.txt <(printf 'unrelated work\n')
