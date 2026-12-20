---
description: Pick up a half-finished Revayat Comic chapter and carry on from wherever it stopped.
argument-hint: [path to comic.json, default work/comic.json]
allowed-tools: Read, Write, Edit, Bash, Glob, Grep, Task, Agent
---

Resume the `revayat-comic` chapter at **$ARGUMENTS** (default
`work/comic.json`).

Set `DOC` to the selected `comic.json`. Read its `stages` and check the current
worksheet and QA results.

```bash
revayat-comic worksheet status --doc "$DOC"
revayat-comic qa check --doc "$DOC" --strict
```

Use `pending`, `completed`, `merged` and `stale` to identify which worksheets
need work. A `completed` reply still needs to be merged. Continue from the first
incomplete or stale step in `SKILL.md` and keep accepted translations.

Two things to watch for:

- **`stale-worksheets`.** After an interrupted merge, retry `worksheet merge`
  first with the exact original reply at its recorded path. For a genuinely
  stale reply, back up the chapter and move the old `.done.txt` out of the
  worksheet folder. Run `worksheet build --pages` for the affected page IDs.
  Review the current overview and sheets, map the accepted Persian and notes
  to the verified regions using the new worksheet header, and save each reply
  as `<page_id>.done.txt`. Run `worksheet merge --pages` for those pages and
  confirm they appear under `merged` in `worksheet status`. See
  `references/recovery.md` for the exact commands.
- **`overflow` from a previous typeset run.** Reflow the complete translation
  first. Retain full meaning in `fa_full` if a reviewed shorter display is needed;
  review the current source/full/display pair and keep the agreed font floor.
  Rerun merge, falint, and the affected stages before strict QA and visual review.

Tell me where it had got to before you carry on.
