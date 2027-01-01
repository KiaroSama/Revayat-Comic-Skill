# Revayat Comic in Hermes Agent

Choose one installation per workspace. Put the matching signed
`revayat-comic` executable on `PATH` and run `revayat-comic doctor --json`.
The plugin supplies the instructions, fonts and reference files. It starts
no servers and registers no hooks.

## Install the portable plugin

Hermes Agent 1.0.8 reads the root `plugin.json` and the immediate children of
`skills/`. This directory contains only the guide. Review the source before
enabling the plugin.

```sh
hermes plugins install KiaroSama/Revayat-Comic-Skill --no-enable
hermes plugins list
hermes plugins enable revayat-comic
```

To use a downloaded portable ZIP instead, extract its plugin directory
to `~/.hermes/plugins/revayat-comic/` in the default profile. Check that
`plugin.json` sits directly inside that directory. Keep any earlier copy
outside the plugins directory. List and enable the plugin as above.

In a fresh session, use `skills_list` to find one
`revayat-comic:revayat-comic` entry and the four separate writing skills (persian, persian-writing, avoid-ai-writing, ux-writing). Open the main skill with
`skill_view("revayat-comic:revayat-comic")`. From the skill directory,
check `references/native-documents.md` and `assets/fonts/Vazir-Regular.ttf`.

## Update or remove

Use `hermes plugins update revayat-comic` for a repository install. For an
extracted ZIP, disable the plugin, move the old directory aside and replace
it with the verified version. Keep the matching CLI with each version so
you can restore both together.

Run `hermes plugins disable revayat-comic` before removal. For a managed
install, run `hermes plugins remove revayat-comic`. For a manual install,
move just the directory you extracted outside the plugins directory.
Restart Hermes and confirm the entry is gone. Leave other plugins, data
directories and chapters in place.

## Standalone alternative

The Revayat installer with `--agent hermes --scope project` places the
skill in `.hermes/skills/revayat-comic/`. Review the project before
granting trust. Expect the unqualified name `revayat-comic`. Move only
that skill directory out of the discovery path to remove it.
