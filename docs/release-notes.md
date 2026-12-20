Revayat Comic 2.5.0 includes the official logo in each Windows and Linux executable. Windows Explorer shows the icon at seven sizes. After verifying the archive signature, run `revayat-comic doctor --json` to compare `logo_sha256` with the SHA-256 of `docs/brand/Logo.png` in the same archive. The CLI, skill and plugin manifests share version 2.5.0.

Large image operations can now use Vulkan automatically. Check `compute` in the doctor report, or start any command with `revayat-comic --cpu-only` to bypass the GPU.

Shared English nicknames now accept one approved Persian form even when two glossary entries use different spacing. Hosted translation checks the current scene, speaker, model and endpoint before reusing drafts. The new `ocr --verify` reports disagreements without changing the chapter. Optional `clean --provider openai` sends the entire page for solid-mask repairs, so use it only with permission.

- For the command line, choose the ZIP for Linux or Windows and your processor.
- For the translation skill, extract the portable ZIP or the dedicated Antigravity ZIP. Keep the matching CLI on your path.
- For Claude Desktop on Windows, choose the matching x64 or arm64 MCPB. It includes the signed CLI. Install only one local server per client.

Each download has a detached signature and a SHA-256 entry. See the [verification guide](https://github.com/KiaroSama/Revayat-Comic-Skill#verify-a-release) and [installation instructions](https://github.com/KiaroSama/Revayat-Comic-Skill/blob/main/install/README.md).
