Antigravity now loads the full eleven-step workflow. Keep the three detailed procedures in the skill's `references/` directory. Reinstall the whole skill when upgrading from a copy that stopped at step 5.

The local server accepts JSON-RPC batches for MCP `2025-03-26`. Send `initialize` separately. Use string or integer request IDs and check for a protocol error before reading a tool's result. PDF export now uses pdf-writer 0.16.0.

- For the command line, choose the ZIP for Linux or Windows and your processor.
- For the translation skill, extract the portable ZIP or the dedicated Antigravity ZIP. Keep the matching CLI on your path.
- For Claude Desktop on Windows, choose the matching x64 or arm64 MCPB. It includes the signed CLI. Install only one local server per client.

Each download has a detached signature and a SHA-256 entry. See the [verification guide](https://github.com/KiaroSama/Revayat-Comic-Skill#verify-a-release) and [installation instructions](https://github.com/KiaroSama/Revayat-Comic-Skill/blob/main/install/README.md).
