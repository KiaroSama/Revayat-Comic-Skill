---
description: Translate a manga, manhwa, manhua or comic chapter into Persian and produce a finished CBZ or PDF.
argument-hint: <chapter.cbz | chapter.pdf | folder of pages> [source language] [sound-effect policy]
allowed-tools: Read, Write, Edit, Bash, Glob, Grep, Task, Agent, AskUserQuestion
---

Use the `revayat-comic` skill to translate this chapter into Persian: **$ARGUMENTS**

Follow `SKILL.md`, the 6-stage multi-agent workflow (`references/multi-agent-workflow.md`), and the full-page image-edit workflow (`references/fullpage-image-edit.md`) in order.

Load and apply all four bundled native skills (`persian`, `persian-writing`, `avoid-ai-writing`, `ux-writing`) on every translation and review pass, using the local fallback in `references/voice/index.md` if necessary.

Before filling in a worksheet, open the page's `overview` and every path in
`sheets` from `comic.json`. Confirm the source language from the pages when the
user leaves it unspecified. Pass it to `import --source-language` and set
`meta.sfx_policy` before masking and cleaning. The default policy is `keep`.

Require `qa check --strict` and `qa review-pack --verify-ledger` to pass before
normal export. Normal `export` reruns strict publication QA. The independent
review ledger is verified separately. After export, run `qa package --package`
on each delivery. Report any failed check and keep the delivery open. Use
`--draft` only for an explicitly requested draft.

Report the verified output paths, page count, sound-effect policy and translation
activity log. Report any unresolved QA or review findings before delivery.
