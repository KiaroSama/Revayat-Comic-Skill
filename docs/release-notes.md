The worksheet now shows approved aliases and Persian forms beside each locked entry in the header. If Alexandra says “Hello”, the name can stay out of the translation. If a line mentions Alexandra or her nickname, strict QA and normal comic export check the Persian against the approved choices.

When a lock is invalid, correct it before rebuilding worksheets. Use a Boolean flag and a nonempty target for each locked term. After `glossary scan`, read `needs_target` for entries without a nonblank text target and `added` for new entries only. Review unlocked suggestions separately. Repeating an unchanged scan or adding a duplicate spelling leaves the chapter untouched.

Translation memory keeps the most recent lines in reading order. The preview starts at the first line on the next page. OpenHands SDK 1.73.1 and VT Code 0.192.3 now run in the [installation checks](https://github.com/KiaroSama/Revayat-Comic-Skill/blob/main/install/README.md#what-ci-verifies).

- For the command line, choose the ZIP for Linux or Windows and your processor.
- For the translation skill, extract the portable ZIP or the dedicated Antigravity ZIP. Keep the matching CLI on your path.
- For Claude Desktop on Windows, choose the matching x64 or arm64 MCPB. It includes the signed CLI. Install only one local server per client.

Each download has a detached signature and a SHA-256 entry. See the [verification guide](https://github.com/KiaroSama/Revayat-Comic-Skill#verify-a-release) and [installation instructions](https://github.com/KiaroSama/Revayat-Comic-Skill/blob/main/install/README.md).
