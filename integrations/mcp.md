# Connect a local Revayat server

The server runs `revayat-comic serve --stdio` under your account. Its tools can
read and write files. Review requests before allowing them. No listening port or
provider key is needed for local work. Keep your chapters and original scans
outside the installation directory. Install the [translation skill](../install/README.md)
if you also want the workflow instructions, fonts and references.

## Protocol

The server negotiates [MCP 2025-03-26](https://modelcontextprotocol.io/specification/2025-03-26/basic).
Send `initialize` on its own with `protocolVersion`, `capabilities` and
`clientInfo`. Check the negotiated version before sending
`notifications/initialized`. Use a separate
line for each message or batch. [Batch examples and error handling](../skills/revayat-comic/references/serving.md#requests-and-replies)
apply to that protocol revision. Clients that negotiate a later revision must
follow its framing rules.

## Claude Desktop on Windows

1. Open [Releases](https://github.com/KiaroSama/Revayat-Comic-Skill/releases)
   and download the `.mcpb` for your Windows architecture, x64 or arm64.
   Use the [publisher verification instructions](../README.md) with the bundle's
   exact filename and matching `.sig`. The archive has a detached signature and
   contains one timestamped, Authenticode-signed executable. A managed client
   may require a separate embedded extension signature. Follow its policy.
2. Open the verified bundle with Claude Desktop. Review the extension details
   and confirm installation. Start a new conversation and check for
   `revayat_voice` in the available tools. The [Desktop manifest](claude-desktop/manifest.json)
   locates the executable inside the installed extension, regardless of where
   the app starts.
3. To change versions, keep your verified previous bundle, remove Revayat
   Comic from Desktop's Extensions settings, then open the new or previous
   bundle. To uninstall, remove just this extension. The Claude Code plugin
   has its own installation and validation steps.

## Use an existing executable

Choose this route **or** the Desktop extension in Claude Desktop. Enabling
both can register the tools twice. Extract the verified Windows or Linux CLI
archive to a permanent directory. Open the example for your client and replace
the sample `command` with the absolute path to `bin/revayat-comic.exe`
(Windows) or `bin/revayat-comic` (Linux). Keep the path as one JSON string,
including any spaces. Keep `serve` and `--stdio` as separate arguments.

Back up your settings and merge only the `revayat-comic` entry into the
indicated map. Keep existing servers and permissions.

| Client | Where to put the entry | How to check discovery |
| --- | --- | --- |
| [Claude Desktop](claude-desktop/claude_desktop_config.example.json) | Settings > Developer > Edit Config, under `mcpServers` | Quit and reopen Desktop, then check the local tool list. |
| [Gemini CLI](gemini/settings.example.json) | `.gemini/settings.json` in a trusted workspace, under `mcpServers` | Run `gemini mcp list` and look for `Connected`. |
| [Antigravity](antigravity/mcp_config.example.json) | Workspace `.agents/mcp_config.json`, under `mcpServers` | Open `/mcp` to check the connection. The CLI also lists user entries with `agy mcp list`. |
| [Zed](zed/settings.example.json) | Settings > AI > MCP Servers > Add Local Server, or `context_servers` in settings | Check for a green “Server is active” indicator and the tool in Zed Agent. |

Zed's [local server settings](https://zed.dev/docs/ai/mcp) work independently
of its [proposed registry migration](https://github.com/zed-industries/zed/issues/59351).
No registry account or extension submission is needed.

Try `revayat_voice` on a disposable UTF-8 text file with the arguments
`{"args":["lint","C:/Temp/sample.txt"]}`, substituting your file path.
The tool reports edits and leaves the file unchanged. For diagnostics, see
`logs/` beside `bin/` in the installation. To upgrade or roll back, point the
entry at another verified version and restart the client. To disconnect,
remove just that server entry and reopen the client.

## What the hosted checks cover

The four native CLI artifact jobs run [the protocol check](../.github/actions/mcp/action.yml).
Each example opens a fresh process, initializes MCP, lists tools, checks a
Persian text fixture and closes stdin. Both Windows jobs also open the
generated bundle, compare every member with its source and launch the extracted
executable. Release jobs repeat the Windows check after signing.

In the Linux x64 artifact job, `bash .github/scripts/mcp-validate.sh` checks
the manifest with MCPB 2.1.2 and uses temporary profiles for Gemini CLI 0.73.0
connection checks and Antigravity CLI 1.5.30 configuration discovery. These
checks do not exercise the Claude Desktop or Zed interfaces. No hosted OCR,
translation request or interactive account is part of this check.
