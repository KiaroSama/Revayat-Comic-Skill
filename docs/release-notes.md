Revayat Comic 2.5.1 fixes the live coverage badge and updates the QA, resume and translation commands to match the Rust CLI. Verify a finished package with `revayat-comic qa package --doc work/comic.json --package chapter.pdf`.

Repeated balloon cleanup now uses the original sampling window and panel clip. External lettering uses the measured ink area when it can be identified. Ambiguous layers can carry source-bound [review evidence](https://github.com/KiaroSama/Revayat-Comic-Skill/blob/v2.5.1/skills/revayat-comic/references/lettering-workflow.md). A reviewer can also protect the actual strokes and halo of a Japanese effect while clearing an adjacent translated gloss. Without a review, the entire kept region remains protected.

After updating the plugin and binary, start a new session. Use `revayat-comic doctor --json` to verify the version, embedded logo and selected device. Use `revayat-comic --cpu-only` before the command to disable Vulkan.

- For the command line, choose the ZIP for Linux or Windows and your processor.
- For the translation skill, extract the portable ZIP or the dedicated Antigravity ZIP. Keep the matching CLI on your path.
- For Claude Desktop on Windows, choose the matching x64 or arm64 MCPB. It includes the signed CLI. Install only one local server per client.

Each download has a detached signature and a SHA-256 entry. See the [verification guide](https://github.com/KiaroSama/Revayat-Comic-Skill#verify-a-release) and [installation instructions](https://github.com/KiaroSama/Revayat-Comic-Skill/blob/main/install/README.md).
