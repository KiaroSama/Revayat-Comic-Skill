---
description: Run the quality gate over a Revayat Comic working folder and explain what it found.
argument-hint: [path to comic.json, default work/comic.json]
allowed-tools: Read, Bash, Glob, Grep
---

Set `DOC` to **$ARGUMENTS** (default `work/comic.json`) and run strict QA.

```bash
revayat-comic qa check --doc "$DOC" --strict
```

Report, in this order:

1. `artwork-changed` and `artwork_pixels_changed`. Identify pages whose pixels
   changed outside authorized masks and block their delivery.
2. The top-level `ok`, `errors` and `warnings`. Strict QA fails when either
   count is nonzero.
3. Each entry in `findings`, grouped by its `code` or `finding.code`. Include
   the page, region when present, and the repair from `SKILL.md`.

If a package has already been exported, set `PACKAGE` to its path and verify it.

```bash
revayat-comic qa package --doc "$DOC" --package "$PACKAGE"
```

Report `ok`, `pages_expected`, `pages_found` and any package `findings`. Keep
the chapter and outputs intact.
