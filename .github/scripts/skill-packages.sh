#!/usr/bin/env bash
# Package only the named host files and the same inventory the CLI installs.
set -euo pipefail
python -I -X utf8 - <<'PY'
from hashlib import sha256
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

tracked = set(subprocess.check_output(["git", "ls-files", "-z"]).decode("utf-8").split("\0"))
plugin = json.loads(Path("plugin.json").read_bytes())
version = plugin["version"]
assert plugin["name"] == "revayat-comic" and re.fullmatch(r"\d+\.\d+\.\d+", version)
inventory = Path("install/skill-files.txt").read_text(encoding="utf-8").splitlines()
skill = ["skills/revayat-comic/" + name for name in inventory]
assert sorted(skill) == sorted(p for p in tracked if p.startswith("skills/revayat-comic/"))
assert not any(p.startswith(".muse-plugin/marketplace") for p in tracked)
skill_path = "skills/revayat-comic/SKILL.md"
skill_ids = ("revayat-comic", "persian", "persian-writing", "avoid-ai-writing", "ux-writing")
entrypoints = [f"skills/{name}/SKILL.md" for name in skill_ids]
assert sorted(p for p in tracked if p.startswith("skills/") and p.count("/") == 2 and p.endswith("/SKILL.md")) == sorted(entrypoints)
for name in skill_ids[1:]:
    prefix = f"skills/{name}/"
    files = sorted(p for p in tracked if p.startswith(prefix))
    assert prefix + "SKILL.md" in files and prefix + "LICENSE" in files and prefix + "UPSTREAM.md" in files
    fallback = f"skills/revayat-comic/references/voice/writing-skills/{name}/"
    expected_fallback = set()
    for path in files:
        rel = path.removeprefix(prefix)
        local = fallback + ("GUIDE.md" if rel == "SKILL.md" else rel)
        expected_fallback.add(local)
        assert local in tracked and Path(path).read_bytes() == Path(local).read_bytes(), path
    assert expected_fallback == {p for p in tracked if p.startswith(fallback)}
    skill.extend(files)

# Check the actual UTF-8 payload. A host may accept a package and silently drop later steps.
for entrypoint in entrypoints:
    raw = Path(entrypoint).read_bytes().replace(b"\r\n", b"\n")
    header, body = raw.split(b"\n---\n", 1)
    assert ("name: " + PurePosixPath(entrypoint).parent.name).encode() in header.splitlines()
    assert any(line.startswith(b"description: ") for line in header.splitlines())
    if len(body) > 24_000:
        raise SystemExit(f"Antigravity loads 24000 bytes, but {entrypoint} contains {len(body)}")
body = Path(skill_path).read_bytes().replace(b"\r\n", b"\n").split(b"\n---\n", 1)[1]
budget = f"Complete skill body: {len(body)} of 24000 bytes ({24_000 - len(body)} bytes left)"
print(budget)
if summary := os.getenv("GITHUB_STEP_SUMMARY"):
    with open(summary, "a", encoding="utf-8") as stream:
        print(budget, file=stream)
common = ["LICENSE", "docs/brand/Logo.png", *skill]
native = ".antigravity-plugin/plugin.json"
portable_guide = "install/portable.md"
portable = [
    portable_guide,
    "plugin.json", "package.json", "gemini-extension.json", "dev.kiro/INSTRUCTIONS.md",
    ".agents/plugins/marketplace.json", ".github/plugin/marketplace.json",
    ".claude-plugin/marketplace.json", ".cursor-plugin/marketplace.json",
    ".hermes-plugin/INSTALL.md", ".pi/extensions/INSTALL.md",
    ".opencode/INSTALL.md", ".opencode/opencode.json",
    "integrations/opencode/index.ts", "integrations/opencode/v1.ts",
    "install/skill-files.txt", "install/install.sh", "install/install.ps1",
    *[f".{host}-plugin/plugin.json" for host in
      ("claude", "cursor", "codex", "copilot", "antigravity", "devin", "kimi", "muse")],
    *[f"{directory}/{command}.md" for directory in ("commands", "com.github.copilot/commands")
      for command in ("translate-comic", "revayat-comic-resume", "revayat-comic-qa")],
]
strict = json.loads(Path(native).read_bytes())
assert strict["$schema"] == "https://antigravity.google/schemas/v1/plugin.json"
assert all(strict[key] == plugin[key] for key in ("name", "version", "description", "license"))
assert "category" not in strict

def source(name):
    path = Path(name)
    assert name in tracked and path.is_file() and not path.is_symlink(), name
    assert str(PurePosixPath(name)) == name and path.resolve().is_relative_to(Path.cwd())
    assert ".." not in path.parts and "\\" not in name
    return path.read_bytes()

dist = Path("dist")
dist.mkdir(exist_ok=True)
for flavor, entries in (("portable", portable), ("antigravity", [native])):
    archive = dist / f"revayat-comic-v{version}-{flavor}.zip"
    members = {}
    for name in sorted(common + entries):
        target = name
        if flavor == "antigravity" and name == native:
            target = "plugin.json"
        elif flavor == "portable" and name == portable_guide:
            target = "README.md"
        members["revayat-comic/" + target] = source(name)
    assert len(set(key.casefold() for key in members)) == len(common) + len(entries)
    with ZipFile(archive, "x") as output:
        for name, data in members.items():
            entry = ZipInfo(name)
            entry.create_system = 3
            entry.external_attr = (0o100755 if name.endswith("/install.sh") else 0o100644) << 16
            output.writestr(entry, data, compress_type=ZIP_DEFLATED)
    with ZipFile(archive) as output:
        assert output.testzip() is None and output.namelist() == list(members)
        for name, data in members.items():
            assert output.read(name) == data, name
        assert json.loads(output.read("revayat-comic/plugin.json")) == (strict if flavor == "antigravity" else plugin)
        if flavor == "portable":
            # Check the four catalogs in the archive that users actually install.
            assert len(members) <= 1000 and sum(map(len, members.values())) <= 20_000_000
            assert sum(name.endswith("/SKILL.md") for name in members) <= 32
            for directory in (".agents/plugins", ".github/plugin", ".claude-plugin", ".cursor-plugin"):
                catalog = json.loads(output.read(f"revayat-comic/{directory}/marketplace.json"))
                assert catalog["name"] == "revayat-comic-skill", directory
                entry, = catalog["plugins"]
                assert entry["name"] == plugin["name"], directory
                if directory == ".agents/plugins":
                    assert entry["source"] == {"source": "url", "url": plugin["repository"] + ".git"}
                else:
                    assert entry["source"] == "./" and entry["description"] == plugin["description"]
                if directory in (".claude-plugin", ".github/plugin"):
                    assert entry["version"] == version, directory
            # Vibe reads the root manifest. OpenClaw prefers the Codex descriptor.
            codex = json.loads(output.read("revayat-comic/.codex-plugin/plugin.json"))
            assert all(codex[k] == plugin[k] for k in ("name", "version", "description"))
            assert codex["skills"] == "./skills/"
            claude = json.loads(output.read("revayat-comic/.claude-plugin/plugin.json"))
            assert claude["icon"] == codex["interface"]["logo"] == "./docs/brand/Logo.png"
            assert codex["interface"]["composerIcon"] == claude["icon"]
            readme = output.read("revayat-comic/README.md").decode("utf-8")
            if len(readme.split()) < 40 or "revayat-comic doctor --json" not in readme:
                raise SystemExit("The portable README must explain setup and usage in at least 40 words")
            if skill_path not in readme or f"revayat-comic/{skill_path}" not in output.namelist():
                raise SystemExit("The portable README must point to the packaged skill")
    digest = sha256(archive.read_bytes()).hexdigest()
    archive.with_suffix(".zip.sha256").write_bytes(f"{digest}  {archive.name}\n".encode("ascii"))
    print(archive, len(members), digest)
PY
