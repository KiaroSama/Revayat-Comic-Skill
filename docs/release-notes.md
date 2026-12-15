Standalone Word reviews now require a new filename. If someone saves a file under that name while Revayat is working, their copy stays intact. The command also refuses to publish from a busy or changing chapter. Finish pending exports first.

Check `sha256` against the DOCX and `snapshot_sha256` against the chapter. Both standalone and paired reviews include these hashes and preserve editable tab stops. Paired export can still replace both outputs together. Save any manual Word edits separately before repeating it. See the [review guide](https://github.com/KiaroSama/Revayat-Comic-Skill/blob/main/skills/revayat-comic/references/native-documents.md).

Worksheet merges now preserve the reply body across LF, CRLF, CR and mixed line endings. Status reads only the pages you select. An unchanged merge can remember a moved reply folder without reapplying translations. The worksheet writer keeps review notes separate from Persian dialogue.

A retry now checks the original reply even when only the dialogue changed. Titles that resemble worksheet stamps and blank lines around metadata survive a header repair.

The portable plugin includes setup instructions for Cline Core, OpenHands, Goose, Command Code, Nanobot, NanoClaw and Perplexity Computer. Keep a single copy in each client's search path.

If an older version lost a reply body, preserve the chapter and any original reply before rebuilding. The [recovery guide](https://github.com/KiaroSama/Revayat-Comic-Skill/blob/main/skills/revayat-comic/references/recovery.md#interrupted-worksheet-merge) explains how to recover the accepted text and check the result.

- For the command line, choose the ZIP for Linux or Windows and your processor.
- For the translation skill, extract the portable ZIP or the dedicated Antigravity ZIP. Keep the matching CLI on your path.
- For Claude Desktop on Windows, choose the matching x64 or arm64 MCPB. It includes the signed CLI. Install only one local server per client.

Each download has a detached signature and a SHA-256 entry. See the [verification guide](https://github.com/KiaroSama/Revayat-Comic-Skill#verify-a-release) and [installation instructions](https://github.com/KiaroSama/Revayat-Comic-Skill/blob/main/install/README.md).
