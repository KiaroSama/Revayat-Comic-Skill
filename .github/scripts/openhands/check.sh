#!/usr/bin/env bash
# Run with a disposable profile and the extracted portable release.
set -euo pipefail
export OPENHANDS_SUPPRESS_BANNER=1 LITELLM_LOCAL_MODEL_COST_MAP=True
python -I -X utf8 - "${1:?expected a portable package}" <<'PY'
from pathlib import Path
import json
import shutil
import sys
import tempfile

from openhands.sdk.plugin.discovery import load_available_plugins

source = Path(sys.argv[1]).resolve(strict=True)
name = "revayat-comic"
version = json.loads((source / "plugin.json").read_bytes())["version"]
skill = Path("skills", name)
inventory = (source / "install/skill-files.txt").read_text(encoding="utf-8").splitlines()
assert __debug__ and "references/delivery.md" in inventory and "assets/fonts/Vazir-Regular.ttf" in inventory

with tempfile.TemporaryDirectory() as temp:
    project = Path(temp)
    for scope, root in [("user", Path.home()), ("project", project)]:
        active = root / ".agents" / "plugins" / name
        assert not active.exists()

        def discover():
            return load_available_plugins(project, include_user=True, include_project=True, strict=True)

        def check(expected):
            found = discover()
            assert list(found) == [name], list(found)
            plugin = found[name]
            assert plugin.manifest.version == version
            assert sorted(item.name for item in plugin.skills) == ["avoid-ai-writing", "persian", "persian-writing", "revayat-comic", "ux-writing"]
            for item in plugin.skills:
                path = active / "skills" / item.name / "SKILL.md"
                assert Path(item.source).resolve() == path.resolve()
                assert item.content.strip() == path.read_text(encoding="utf-8").split("---", 2)[2].strip()
            for file in inventory:
                assert (active / skill / file).read_bytes() == (expected / skill / file).read_bytes(), file

        assert not discover()
        custom = project / "custom"
        shutil.copytree(source, custom)
        with (custom / skill / "SKILL.md").open("a", encoding="utf-8") as out:
            out.write("\nLocal preference.\n")
        shutil.copytree(custom, active)
        check(custom)
        backup = project / "backup"
        shutil.move(active, backup)
        shutil.copytree(source, active)
        check(source)
        shutil.rmtree(active)
        shutil.move(backup, active)
        check(custom)
        shutil.rmtree(active)
        shutil.rmtree(custom)
        assert not discover()
        print(f"OpenHands {scope}: complete skill, upgrade, rollback and removal passed")
PY
