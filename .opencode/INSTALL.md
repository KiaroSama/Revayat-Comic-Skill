# Revayat Comic in OpenCode

Use one route per workspace. The plugin loads instructions and bundled files.
Put the matching signed `revayat-comic` executable on your PATH to process pages.

## OpenCode 2.5

Open the checkout or the extracted portable plugin as a project. Review
`integrations/opencode/index.ts` before trusting it. The local
`.opencode/opencode.json` resolves `../` from its own directory to the
package root. The adapter finds the skill relative to its module, even when
the process starts elsewhere.

For a different project, add the absolute path of this package directory
to its `plugins` array in `opencode.json`. Keep existing entries. A relative
`skills` path would follow the active working directory and could pick up a
different project's files.

After the project opens, wait for the plugin to become active in
`opencode api GET /api/plugin`. Run `opencode api GET /api/skill` against the
same running server. A one-shot server can return an empty list during startup.
Look for five entries (revayat-comic, persian, persian-writing, avoid-ai-writing, ux-writing). The `revayat-comic` entry’s `path` ends in
`skills/revayat-comic/SKILL.md`. Read `references/voice/index.md` and
`assets/fonts/Vazir-Regular.ttf` beside that file.

## OpenCode 1.19

In the target project's `opencode.json`, add the absolute file URL of
`integrations/opencode/v1.ts` to the singular `plugin` array. Encode spaces as
`%20`. For example, use `file:///opt/Revayat%20Comic/integrations/opencode/v1.ts`.
Run `opencode debug skill` in that project and check the main entry's
`location`. This loader can also list the bundled voice guides.

## Switching versions or removing the plugin

Extract a new release in its own directory. Change the configured path and
restart OpenCode. Restore the previous path to roll back. For removal, delete
only the entry you added or close the portable project. Keep chapters outside
the plugin directory. A standalone copy under `.opencode/skills/` is an
alternative to these plugin routes.
