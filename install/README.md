# Install, upgrade and recover

The skill installer copies files from a repository checkout. It needs the `revayat-comic` v2 CLI, `install/skill-files.txt`, and `skills/revayat-comic/`. Release ZIPs supply the standalone binary. The installer needs no network access.

## Native entry points

Run the script by absolute path if you are outside the checkout. Both scripts pass the checkout root as `--repo`. They use a built executable from the checkout or one on `PATH`; set `REVAYAT_BIN` to an executable path to override discovery.

```powershell
& 'C:\src\Revayat-Comic-Skill\install\install.ps1' -Agent codex -Scope project -Path 'C:\work\my comic'
```

```bash
bash /path/to/Revayat-Comic-Skill/install/install.sh --agent codex --base '/path/to/my comic'
```

You can also call the CLI directly:

```bash
revayat-comic install --repo /path/to/Revayat-Comic-Skill --agent codex --scope project --path '/path/to/my comic'
revayat-comic install --repo /path/to/Revayat-Comic-Skill --agent codex --scope user
```

The CLI accepts `--path` as an alias for `--base` and `--user-scope` in place of `--scope user`. With no scope flag, the CLI uses project layout. Project installs require an existing destination directory. User installs default to the home directory and accept an explicit base for a different target. PowerShell defaults to user scope; with `-Scope project` and no `-Path`, it uses the current directory.

## Install a plugin

Choose one route per host. The plugin supplies the instructions, fonts and
reference files. Put the matching signed `revayat-comic` executable on
`PATH` separately. Check `revayat-comic doctor --json` before opening a
chapter. Only enable plugins and project skills you have reviewed.

### GitHub Copilot and VS Code

```sh
copilot plugin marketplace add KiaroSama/Revayat-Comic-Skill
copilot plugin install revayat-comic@revayat-comic-skill
copilot plugin list
```

Copilot uses the root Agent Plugins manifest. The three command files under
`com.github.copilot/commands/` cover translation, resume and QA. Clients that
expect an explicit skills directory can use `.copilot-plugin/plugin.json`.
In VS Code, add the absolute checkout directory to `chat.pluginLocations` or
use the project installer with `--agent vscode`.

### Hermes Agent

```sh
hermes plugins install KiaroSama/Revayat-Comic-Skill --no-enable
hermes plugins list
hermes plugins enable revayat-comic
```

Hermes v1.0.2 loads the [Agent Plugins manifest](../plugin.json) directly.
Its loader reads the top-level skill and requires string values in
`metadata`. In a new session, check `skills_list` and open
`skill_view("revayat-comic:revayat-comic")`. The plugin registers no hooks
or servers. With a standalone project copy, review the checkout before
using `hermes skills trust`. Keep only one installation active.

### Other loaders

| Host | How to load this repository |
| --- | --- |
| Claude Code | Add `KiaroSama/Revayat-Comic-Skill` with `/plugin marketplace add`, then run `/plugin install revayat-comic@revayat-comic-skill`. |
| Codex, Cursor, Antigravity | Add the repository through the host's plugin manager. The Codex marketplace lives in `.agents/plugins/`. |
| Gemini CLI | `gemini extensions install https://github.com/KiaroSama/Revayat-Comic-Skill` |
| Pi | `pi install git:github.com/KiaroSama/Revayat-Comic-Skill` reads the skills entry in `package.json`. |
| Kimi Code | Run `/plugins install https://github.com/KiaroSama/Revayat-Comic-Skill`, then `/new` and `/skill:revayat-comic:revayat-comic`. |
| Devin | `devin plugins install KiaroSama/Revayat-Comic-Skill` also loads contributor instructions. Use the standalone route for the skill alone. |
| Muse Code | From a checkout, run `muse plugins validate ./` before `muse plugins install ./`. For the skill alone use `muse skills install ./skills/revayat-comic --scope user`. |
| Factory Droid | Use `droid plugin marketplace add KiaroSama/Revayat-Comic-Skill` and select `revayat-comic` from the registered marketplace. Droid reads the Claude format. |
| Qwen Code | `qwen extensions install KiaroSama/Revayat-Comic-Skill` |
| Grok Build | Review `grok plugin install KiaroSama/Revayat-Comic-Skill` before granting trust. |
| OpenClaw | From a checkout, use `openclaw skills install ./skills/revayat-comic --global` or select the workspace with the installer. |

For OpenCode v2.5, add the **checkout directory** to the `plugins` array in
`opencode.json`. Use an absolute path. The host loads the TypeScript entry
in `package.json` and registers the main skill with its original resource path.
On v1, use the singular `plugin` array with the local entry
`file:///absolute/path/to/Revayat-Comic-Skill/integrations/opencode/v1.ts`.
The v1 adapter adds the skills directory once. Neither version edits messages.
The standalone installer also works without the adapter.

### Local Muse marketplace

For a local marketplace, use this route instead of installing the checkout
directly. From a Git checkout with Bash, Git, tar, jq and Muse on your path,
choose an existing parent directory where the catalog can stay.

```bash
catalog=$(bash install/muse-marketplace.sh "$HOME")
muse plugins marketplace add revayat "$catalog"
muse plugins install revayat-comic@revayat
muse plugins inspect revayat-comic
```

The script packages the committed skill, license and native manifest from
`HEAD`. It asks Muse for the package digest in a temporary profile and writes
the catalog next to the package. Keep both together. A catalog inside the
package would change its own digest. Generate a new catalog after an update.

## Standalone destinations

Each path below is relative to the chosen base. The installer appends
`skills/revayat-comic/` and copies the full inventory. Set the base to the
host's active workspace when using a custom layout.

| Agent | Project | User |
| --- | --- | --- |
| `claude`, `kiro`, `codex`, `cursor`, `cline`, `hermes` | Dot plus the agent name | Same |
| `gemini`, `vibe`, `trae`, `grok`, `qwen` | Dot plus the agent name | Same |
| `antigravity`, `devin`, `muse` | `.agents` | `.agents` |
| `copilot`, `vscode` | `.github` | `.copilot` |
| `opencode` | `.opencode` | `.config/opencode` |
| `pi` | `.pi` | `.pi/agent` |
| `openclaw` | Workspace root | `.openclaw` |
| `nanobot` | `.agents` | `.nanobot/workspace` |
| `kimi` | `.kimi-code` | `.kimi-code` |
| `droid` | `.factory` | `.factory` |

`--agent all` discovers existing agent directories and writes each shared
destination once. It requires an existing `.github/skills` directory for
project Copilot installs. Select `openclaw` explicitly for a workspace
install. A single named host can create a missing directory. A file in
place of a selected directory blocks that install. Unrelated roots are
left alone.

The installer never prompts before replacing files. Pass `--force` or `-Force` to replace an existing copy. `all` can still install into eligible destinations while leaving existing copies alone. If there is nothing to install, the command fails. Force does not bypass path validation or an unfinished transaction.

## What is preserved

The installer copies only the tracked payload listed in `skill-files.txt`. It stages and checks the new copy before replacing an active installation. Backups retain the previous files and any local customizations; reapply any changes you want to keep after comparing the copies.

The transaction state and backups live under `.revayat-comic-installer/` at the selected base, outside the agent's skill directory. OpenCode and Antigravity also use a marked block in `AGENTS.md`. The installer preserves surrounding owner text and refuses malformed or repeated blocks.

## Recovery

After the previous installer process has exited, use the same base and scope with `--recover` or `-Recover`:

```bash
bash /path/to/Revayat-Comic-Skill/install/install.sh --base '/path/to/my comic' --recover
```

This rolls back a prepared transaction or verifies and records a committed one. It does not start a new installation. Leave transaction records and backups in place if recovery reports changed files. Rerun the original install only after recovery succeeds.

## Verification

Run `revayat-comic doctor --json` and check for `"ok": true`. Confirm the installed `SKILL.md` is present at the reported destination. CLI logs go in `logs/` next to `bin/` or alongside a standalone executable in another directory. Review a log before sharing it.
