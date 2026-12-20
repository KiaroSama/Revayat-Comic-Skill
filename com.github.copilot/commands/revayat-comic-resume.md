---
description: Continue a chapter from the first incomplete step.
---

Use the revayat-comic skill to resume the document at $ARGUMENTS, defaulting to
`work/comic.json`. Set `DOC` to the selected path and inspect the recorded
stages, worksheet status and QA findings.

```bash
revayat-comic worksheet status --doc "$DOC"
revayat-comic qa check --doc "$DOC" --strict
```

For an interrupted merge, retry with the exact reply at its recorded path.
For `stale-worksheets`, back up the chapter and move the affected `.done.txt`
replies aside. Run `worksheet build --pages` for those pages and use the fresh
headers to restore the accepted Persian and notes after checking the current
overview and sheets. Run `worksheet merge --pages` and verify `merged` in
`worksheet status`. Follow `references/recovery.md` and continue at the first
incomplete or stale step.
