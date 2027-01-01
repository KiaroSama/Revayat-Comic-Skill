# Revayat Comic portable plugin

Revayat Comic helps an agent translate a comic into Persian. It prepares
page worksheets, fits right-to-left text into balloons and checks the
finished artwork. You can export a CBZ, a PDF or a folder of pages.

## Set up the plugin

1. Download the matching Linux or Windows CLI for your processor from
   [Releases](https://github.com/KiaroSama/Revayat-Comic-Skill/releases).
   [Verify both downloads](https://github.com/KiaroSama/Revayat-Comic-Skill#verify-a-release)
   before use. Add the CLI's `bin` directory to `PATH`, then run
   `revayat-comic doctor --json`.
2. Keep the extracted `revayat-comic` directory intact, including hidden
   folders. In Claude Code, launch `claude --plugin-dir "/path/to/revayat-comic"`
   from your chapter workspace. For other clients, see the
   [installation guide](https://github.com/KiaroSama/Revayat-Comic-Skill/blob/main/install/README.md).
   Use the dedicated Antigravity ZIP for that client.
3. In a fresh session, ask the agent to use `revayat-comic` on a copy of
   your chapter. Specify the source language, sound-effect policy and output
   format. Review the lettering and package checks before accepting delivery.

The workflow starts in `skills/revayat-comic/SKILL.md`. Keep your scans,
workspace and output outside the plugin directory. To roll back an upgrade,
restore the previous verified plugin and its matching CLI together.

## Use the Agent Plugins directory

Cline Core, VT Code, OpenHands, Goose and Command Code can read this folder from
`~/.agents/plugins/revayat-comic/`. Check that `plugin.json` is directly
inside it. This location can expose the plugin to several clients. Choose
one installation per client. Keep backups outside the discovery directory.

Nanobot uses `<workspace>/plugins/revayat-comic/` and needs explicit
approval. For project-only options, NanoClaw templates and custom ZIP
imports, see the [client guide](https://github.com/KiaroSama/Revayat-Comic-Skill/blob/main/install/README.md#shared-agent-plugins-directory).

## Install from the Claude Code marketplace

For a persistent installation on Claude Code 2.1.275 or later, use this
command in place of `--plugin-dir`. Keep only one installation active.

```text
/plugin install revayat-comic --marketplace KiaroSama/Revayat-Comic-Skill
```

The plugin exposes five native skills: revayat-comic plus persian, persian-writing, avoid-ai-writing and ux-writing. Every draft and review uses all four. The standalone CLI installer copies the main skill and full local instruction/data fallbacks; it does not register four separate native skills. Use the plugin or project skills directory for native discovery.
