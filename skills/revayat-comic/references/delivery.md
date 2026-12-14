# Verify the finished comic and deliver it

Resolve `references/` paths from the [skill directory](../SKILL.md). Keep the same `WORK` and `OUTPUT` throughout the chapter.

## Step 11: Export and report

If a paired export stops, keep the chapter, staging files and journal together.
Retry the same export to finish the pair or roll it back. Use `qa package`
with the original chapter after moving a delivery. It compares file hashes or
the folder's metadata and ordered pages. Restore changed bytes or re-export
when evidence conflicts. A missing original scan limits PDF orientation checks.

Before packaging, open **every** rendered page listed in `comic.json` and compare it with its
original. Check white boxes over outlines or hair, leftover English, overlapping
text, text crossing balloon outlines, and untranslated balloons. Confirm the
original pixel dimensions on each page. A spot-check or a green automated QA
report does not count. Repair defects, rerender and recheck affected pages, and
package only after the full page-by-page audit is complete.

```bash
revayat-comic export --doc "$WORK/comic.json" \
  --out "$OUTPUT"
revayat-comic qa package --doc "$WORK/comic.json" \
  --package "$OUTPUT"
```

`--out` decides the format: `.cbz`, `.pdf`, or a folder.

When an editable Word translation/review companion is requested, read
`references/native-documents.md` and run the shipped `review-docx` stage. Use `export --review-docx` when both deliverables must come from the same snapshot.
It keeps source/region identity and review notes; it is separate from the
primary book and does not bypass its QA. The same guide owns PDF intake,
optional OCR evidence and delivered-PDF validation. No separate Docx or PDF
Processing Pro installation is needed by agents using this skill.

To archive a floating-point TIFF without changing its samples, use `export --draft` to a CBZ or page folder at quality zero on a page with no rendered or cleaned artifact. Cleaning, lettering and certified delivery require 8-bit or 16-bit integer samples. Keep the original and import a separate integer working copy for edits.

Interrupted publication, an orphaned claim, changed input files or an old PDF
reference: read `references/recovery.md` before retrying or removing anything.
Native PDF hashes and exact visible-pixel comparisons provide integrity evidence;
coarse similarity and OCR do not. External originals and worksheets are protected.

**Do not tell the user the file is ready while `qa package` reports
`"ok": false`.**
Read back the activity log beside `OUTPUT`, append the actual final result and
artifact hash, and include its path with the delivery. An absent, empty or
out-of-date activity log means the workflow is incomplete.

Report the output path, page and balloon counts, sound-effect policy, and any QA findings you left unresolved. Explain the sound-effect policy if it affects the delivery:

> Sound effects drawn into the artwork are kept as drawn unless you asked for
> them to be replaced. Redrawing hand-lettered art is a lettering job, not a
> translation job, and doing it badly damages the page.
