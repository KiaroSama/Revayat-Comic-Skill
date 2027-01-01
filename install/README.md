# Install, upgrade and recover

The skill installer copies files from a repository checkout. It needs the `revayat-comic` v2 CLI, `install/skill-files.txt`, and `skills/revayat-comic/`. Release ZIPs supply the standalone binary. The installer needs no network access.

## Choose a release file

[Releases](https://github.com/KiaroSama/Revayat-Comic-Skill/releases) include
a detached `.sig` and a `.sha256` for each archive. [Verify the signature and digest](../README.md#verify-a-release)
before extraction. Use the complete filename in the verification command.

| File ending | Contents and entry point |
| --- | --- |
| `linux-x64.zip`, `linux-arm64.zip`, `windows-x64.zip`, `windows-arm64.zip` | The CLI under `bin/`. Choose the operating system and CPU you use. |
| `portable.zip` | Extract `revayat-comic/` and open its [bundled README](portable.md). Load the directory as a plugin or use its standalone installer. The skill, fonts, voice guides and licenses stay together. |
| `antigravity.zip` | Extract `revayat-comic/`. In that directory run `agy plugin validate .`, then `agy plugin install .`. This archive puts Antigravity's own manifest at the root. |
| `windows-x64.mcpb`, `windows-arm64.mcpb` | [Claude Desktop extension](../integrations/mcp.md) with one matching signed Windows executable. |

Keep chapters outside the plugin and binary directories. Save the previous
verified version before upgrades. If you need to roll back, restore both the
plugin directory and the matching CLI. The standalone installer also preserves
the existing copy in the transaction directory described below.

For a local server in Claude Desktop, Zed, Gemini CLI or Antigravity, see
[the opt-in configurations](../integrations/mcp.md). None of the skill archives
registers a server or enables a hook.

### What CI verifies

The [workflow](../.github/workflows/ci.yml) runs the following checks in
temporary projects. See the run for the commit you use for the actual results.
Version pins below apply to the host checks, not to the CLI's runtime.

| Client or package | Hosted environment and check | What still needs a client session |
| --- | --- | --- |
| Claude Code 2.1.353, Antigravity 1.6.1 | Ubuntu x64, Claude directory validation, marketplace install and removal, native Antigravity validation | Trust prompts and activation |
| OpenHands SDK 1.73.1 | Ubuntu x64, native user and project discovery, complete skill text, every resource, upgrade, rollback and removal | Interactive conversations |
| Cline Core 0.2.3 | Ubuntu x64, SDK discovery, full instructions, resources, upgrade, disable, restore and removal | IDE activation |
| VT Code 0.192.4 | Ubuntu x64, native validation and installation, one discovered skill, comparison of all skill files, upgrade, rollback and removal | Interactive skill use |
| Hermes 1.0.8, Pi 1.10.0 | Ubuntu x64, upstream portable loader and fresh Pi resource listing with install and removal | Interactive commands |
| OpenCode 2.6.6 and 1.19.6 | Ubuntu x64, project API and legacy debug listing from another directory | Model invocation |
| Kiro CLI 3.13.0, Muse Code 1.5.1-R11278.1 | Ubuntu x64, local Power and generated catalog in isolated profiles | Editor activation |
| Gemini CLI 0.74.1 | Ubuntu x64, link a local extension, replace a customized copy with the extracted release, check the skill listing, references and fonts, roll back and unlink | Interactive trust prompts and model invocation |
| Desktop, Gemini, Zed and Antigravity | [Protocol and client checks](../integrations/mcp.md#what-the-hosted-checks-cover) | Desktop and Zed user interfaces |
| Standalone installer | Windows and Linux on x64 and arm64, 22 host names in both scopes, including upgrade, rollback and removal. Linux x64 also exercises the portable archive. | Other clients' own plugin loaders |

For a manual check, restart the client, confirm that it lists one main
`revayat-comic` skill, then open `references/native-documents.md` and
`assets/fonts/Vazir-Regular.ttf` under that skill. Use a disposable comic for
import, draft export and package QA. If the main skill appears twice, remove
the extra installation before editing a chapter.

## Native entry points

A nonempty `REVAYAT_BIN` selects the only executable both installers will try. If the path is invalid, installation stops. Clear it to allow discovery in the checkout and then on PATH.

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

See [installation and removal in Hermes](../.hermes-plugin/INSTALL.md).
Hermes v1.0.8 loads the [Agent Plugins manifest](../plugin.json) directly.
Its loader reads the top-level skill and requires string values in
`metadata`. In a new session, check `skills_list` and open
`skill_view("revayat-comic:revayat-comic")`. The plugin registers no hooks
or servers. With a standalone project copy, review the checkout before
using `hermes skills trust`. Keep only one installation active.

### Other loaders

| Host | How to load this repository |
| --- | --- |
| Claude Code | On 2.1.275 or later, run `/plugin install revayat-comic --marketplace KiaroSama/Revayat-Comic-Skill`. On earlier versions, run `/plugin marketplace add KiaroSama/Revayat-Comic-Skill`, then `/plugin install revayat-comic@revayat-comic-skill`. |
| Codex, Cursor | Add the repository through the host's plugin manager. The Codex marketplace lives in `.agents/plugins/`. |
| Gemini CLI | Run `gemini extensions install https://github.com/KiaroSama/Revayat-Comic-Skill` or [link the portable directory](#gemini-cli-with-a-local-copy). |
| Pi | [Install or remove the root package](../.pi/extensions/INSTALL.md). Pi reads the skills entry in `package.json`. |
| Kiro | Install the portable directory as a [Power](../dev.kiro/INSTRUCTIONS.md) with `kiro-cli powers install /absolute/path/to/revayat-comic`. Remove it with `kiro-cli powers uninstall revayat-comic`. The standalone installer also accepts `--agent kiro`. |
| Kimi Code | Run `/plugins install https://github.com/KiaroSama/Revayat-Comic-Skill`, then `/new` and `/skill:revayat-comic:revayat-comic`. |
| Devin | `devin plugins install KiaroSama/Revayat-Comic-Skill` also loads contributor instructions. Use the standalone route for the skill alone. |
| Muse Code | From a checkout, run `muse plugins validate ./` before `muse plugins install ./`. For the skill alone use `muse skills install ./skills/revayat-comic --scope user`. |
| Factory Droid | Use `droid plugin marketplace add KiaroSama/Revayat-Comic-Skill` and select `revayat-comic` from the registered marketplace. Droid reads the Claude format. |
| Qwen Code | `qwen extensions install KiaroSama/Revayat-Comic-Skill` |
| Grok Build | Review `grok plugin install KiaroSama/Revayat-Comic-Skill` before granting trust. |
| Mistral Vibe, OpenClaw | [Load the portable directory](#mistral-vibe-and-openclaw) in the client's plugin manager. |

OpenCode v2.5 can discover the [local plugin](../.opencode/INSTALL.md)
when you open the extracted portable directory. In another project,
add the **absolute package directory** to the `plugins` array in
`opencode.json`. The host loads the TypeScript entry
in `package.json` and registers the main skill with its original resource path.
On v1, use the singular `plugin` array with the local entry
`file:///absolute/path/to/Revayat-Comic-Skill/integrations/opencode/v1.ts`.
The v1 adapter adds the skills directory once. Neither version edits messages.
The standalone installer also works without the adapter.

### Shared Agent Plugins directory

The portable archive includes the [Agent Plugins 1.0 manifest](../plugin.json).
After verification, place the whole extracted directory at
`~/.agents/plugins/revayat-comic/`. The next file down must be
`plugin.json`. A user-level installation can be visible to several clients.
Review the folder before placing it there and avoid a second standalone copy.

| Client | Discovery and scope |
| --- | --- |
| [Cline Core](https://github.com/cline/cline/blob/v4.1.28/sdk/packages/core/src/extensions/agent-plugin/loader.ts) | The SDK scans the user directory. Expect one plugin and one main skill. The separate `--agent cline` installer writes a standalone skill. |
| [VT Code](https://github.com/vinhnx/VTCode/blob/0.192.4/docs/user-guide/agent-plugins.md) | For a project only, place the folder at `<project>/.agents/plugins/revayat-comic/`. For a user install, follow the [VT Code commands](#vt-code) below. |
| [OpenHands SDK](https://github.com/OpenHands/software-agent-sdk/blob/v1.73.1/openhands-sdk/openhands/sdk/plugin/discovery.py) | For a project-only install, use `<project>/.agents/plugins/revayat-comic/` instead. Start a new conversation from that project. |
| [Goose](https://github.com/block/goose/blob/v1.63.0/documentation/docs/guides/context-engineering/plugins.md#plugin-locations) | The project directory works here too. Update manually copied folders yourself. A recursive listing may also show the voice guides. |
| [Command Code](https://commandcode.ai/docs/plugins) | Run `cmd plugins list`. For a private copy outside the shared directory, use `cmd plugins add ./revayat-comic` from the extracted directory's parent. Remove that copy with `cmd plugins remove revayat-comic`. |

Close the clients before upgrading. Move the old folder **outside** the
search path, put the verified replacement at the same path and reopen.
Check that the main skill reaches step 11 and opens `references/delivery.md`
and `assets/fonts/Vazir-Regular.ttf`. To restore, swap the saved directory
back. To remove a manual copy, move it outside the search path and restart.

### OpenHands SDK

Extract the portable plugin into exactly one of two directories.
Use `~/.agents/plugins/revayat-comic/` for your user or
`<project>/.agents/plugins/revayat-comic/` for one project. The directory
must contain `plugin.json` and `skills/`. Start a fresh conversation.
The [host check](../.github/scripts/openhands/check.sh) calls
`openhands.sdk.plugin.discovery.load_available_plugins` in strict mode.
It compares the loaded body and the entire resource inventory, then restores
a customized copy and checks removal. No extra skill registration is needed.

### VT Code

VT Code checks the provider at startup. Configure your provider and its
credentials first, or use the keyless flags shown below. These plugin
commands do not run a model. If your provider is already configured,
you can omit `--provider ollama --model qwen4:35b-a3b`.

Run these commands from the parent of the extracted portable folder. Skip
`add` if you already placed a copy in a shared or project plugin directory.

```sh
vtcode --provider ollama --model qwen4:35b-a3b plugins validate ./revayat-comic
vtcode --provider ollama --model qwen4:35b-a3b plugins add ./revayat-comic
vtcode --provider ollama --model qwen4:35b-a3b plugins info revayat-comic
```

Check for `Skills: 1` in the validation output. VT Code can accept a manifest
and skip an invalid skill. The info command should show the installed version
and the path to `skills/revayat-comic/SKILL.md`. Start a new session to use it.

The `add` command copies the folder into `~/.agents/plugins/`. To upgrade,
move that copy outside the search path and run the commands again with the
new release. Keep the original until you have checked the new installation.
To remove the user copy, run
`vtcode --provider ollama --model qwen4:35b-a3b plugins remove revayat-comic`. For a
rollback, restore the saved folder after removal and restart the client.

### Other Agent Plugins workflows

These instructions follow the client documentation. CI checks the portable
files and size limits. It does not start these applications or upload a comic.

- [Nanobot](https://github.com/HKUDS/nanobot/blob/v0.5.1/nanobot/agent/plugins.py)
  discovers `<workspace>/plugins/revayat-comic/`. Review and enable it in
  Apps. A changed package needs fresh approval. Disable it before removal.
- [NanoClaw](https://github.com/nanocoai/nanoclaw/blob/v2026.11.0/docs/templates.md#the-template-ref)
  accepts the directory at `templates/comics/revayat-comic/`. Check
  `ncl templates list` for `comics/revayat-comic`. A template is copied into
  a group when that group is created. Replacing the template leaves existing
  groups alone. [Make the CLI available inside the group](#nanoclaw-group-cli).
- [Perplexity Computer](https://www.perplexity.ai/help-center/en/articles/2026100802-create-or-upload-a-custom-plugin)
  accepts a custom plugin ZIP. Select the signed portable ZIP after local
  verification. Keep chapters and credentials out of the upload. Running
  the workflow still requires access to the matching CLI and the images.

### NanoClaw group CLI

The template supplies the skill. The group runs in a Linux container with
its own `PATH`. A host installation or a shell export disappears from view
when the group starts a new container. If the group's image already includes
the matching CLI, go straight to the fresh-session check below.

For a Docker group that allows custom images, extend the NanoClaw agent
image approved for that group. Keep the previous image reference for
rollback. In a clean build context, extract just `bin/revayat-comic` from
the verified Linux ZIP for the group's CPU. Use this Dockerfile with
`AGENT_IMAGE` set to the approved base image pinned by digest.

```dockerfile
ARG AGENT_IMAGE
FROM ${AGENT_IMAGE}
ARG AGENT_IMAGE
COPY --chmod=0755 bin/revayat-comic /opt/revayat/bin/revayat-comic
ENV PATH="/opt/revayat/bin:${PATH}"
LABEL dev.nanoclaw.image-source="derived" dev.nanoclaw.derived-from="${AGENT_IMAGE}"
```

Use your image pipeline to build and deliver the derived image to the
group's Docker runtime. Use a distinct tag for each revision. On the host,
set `GROUP_ID` to the group ID and `REVAYAT_IMAGE` to the delivered image
tag. [Pin the image](https://github.com/nanocoai/nanoclaw/blob/v2026.11.0/src/cli/resources/groups.ts#L430-L470)
and restart the group without `--rebuild`, which can replace the custom image.

```sh
ncl groups config update --id "$GROUP_ID" --image-tag "$REVAYAT_IMAGE"
ncl groups restart --id "$GROUP_ID"
```

In a **fresh group session** after the restart, run these checks without
changing `PATH`. Confirm that the first command finds the intended binary
and that the second reports `"ok": true` before importing a chapter.

```sh
command -v revayat-comic
revayat-comic doctor --json
```

Keep the chapter in the writable group workspace. When the image directory
is read-only, the CLI sends diagnostics to stderr if it cannot create its
log. To roll back, pin the saved image reference, restart and repeat the
fresh-session check. This route needs no host mount or access to the
[blocked host directory](https://docs.nanoclaw.dev/operate/hardening) `~/.local/bin`.

### Gemini CLI with a local copy

Keep the extracted folder in a permanent location. Gemini reads changes to
that folder on startup, so link only a directory you control. Review the
extension before accepting the prompt.

```sh
gemini extensions link "/path/to/Revayat Comic/revayat-comic"
gemini skills list
```

Look for one `revayat-comic [Enabled]` entry and check its `Location` against
the extracted `skills/revayat-comic/SKILL.md`. To upgrade, close Gemini, move
the old directory aside and put the new verified copy at the same path.
Run the listing again. To roll back, restore the saved directory and CLI.
To stop loading the extension, run `gemini extensions uninstall revayat-comic`.
This removes the registration and leaves the linked directory in place.

### Mistral Vibe and OpenClaw

These routes follow the clients' published loaders. CI checks the files
in the portable ZIP. Confirm discovery in your own client.

- [Mistral Vibe 3.2.3](https://github.com/mistralai/mistral-vibe/blob/v3.2.3/vibe/plugins/builtins/vibe/skills/create-plugin/SKILL.md)
  reads `plugin.json` at the root. Put the extracted `revayat-comic/` folder
  in a trusted project's `.vibe/plugins/` or in `~/.vibe/plugins/`. Run
  `/reload`, then open `/plugins` and check for `revayat-comic:revayat-comic`.
  To remove it, move the folder outside the plugin directory and reload.
- [OpenClaw 2026.12.11](https://github.com/openclaw/openclaw/blob/v2026.12.11/docs/plugins/bundles.md)
  supports the directory as a bundle. From its parent, run
  `openclaw plugins install ./revayat-comic`, then
  `openclaw plugins inspect revayat-comic`. Expect the `codex` bundle
  format because OpenClaw reads `.codex-plugin/plugin.json` first.
  For just the standalone skill, use
  `openclaw skills install ./skills/revayat-comic --global` from a checkout
  or select the workspace with the installer. Choose a single route.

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

The project and plugin packages expose revayat-comic and four native writing skills (persian, persian-writing, avoid-ai-writing, ux-writing). The standalone transactional installer continues to install only revayat-comic; its complete local writing-guide fallbacks are included in the main skill so all four editorial guides remain available without separate installs.
