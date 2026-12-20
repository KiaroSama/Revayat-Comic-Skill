# Prepare, letter and review the pages

Resolve `references/` paths from the [skill directory](../SKILL.md). Keep the same `WORK` and `OUTPUT` throughout the chapter.

## Step 7: Names and typography

```bash
revayat-comic glossary scan --doc "$WORK/comic.json"
```

Read `needs_target` for entries with a blank or missing text target. Review
unlocked suggestions separately, even if they already contain text. The
`added` list covers only this scan. Speaker labels, proposed names and short
source lines count separately. If a source spelling belongs to one locked
entry and has no entry of its own, the scan credits that name.

In `$WORK/comic.json`, edit `glossary.entries`. Set a Persian `target` before
you set `"locked": true`. Leave undecided terms unlocked. Use a JSON boolean,
never a quoted string. For example, this entry lets the translator use either
Persian spelling when the source actually mentions Alexandra or Lex.

```json
{"Alexandra":{"target":"الکساندرا","locked":true,"aliases":["Lex"],"target_forms":["لکس"]}}
```

Run `revayat-comic glossary check --doc "$WORK/comic.json"` after merging.
If you see `invalid_glossary`, correct the entry or explicitly unlock it.
The check skips blank translations. Use strict QA to find unfinished lines.
If you see drift, review the indicated words in the bubble. A speaker label
alone never requires a name in the translation. Strict QA and normal comic
export require a valid glossary and a matching translation for each active
mention. A canonical name takes priority over another character’s nickname.
For a nickname shared by two characters, use an approved form for the
character in this scene. A missing rendering produces one finding for that
nickname. Check the panel to decide who the speaker means.
Keep the worksheet and run lettering again when you change dialogue.

Run the scan **after each page**. Locking a name on page 1 keeps it in
the context for every later page. Carry the locked entries into the next
chapter's document too.

Run `revayat-comic voice lint "$DRAFT" --check --style` on a UTF-8 file containing the Persian draft. Review its suggestions in context. Then check and fix the merged chapter with the comic-aware linter:

```bash
revayat-comic falint fix --doc "$WORK/comic.json"
```

Both commands use Persian digits by default. If the title calls for
`--digits latin` or `--digits keep`, append that option to every check and fix.
Compare the worksheet and rendered page against the selected policy.

Strict QA runs independently of the lint options. With `--digits keep`, an
approved Arabic-Indic number such as `١٥` can still trigger `arabic-forms`.
Check every digit and letter in the flagged region against the approved text.
Fix unintended Arabic letter forms first. If the digits are intentional and
the rest of the region is correct, enter `reviewed: arabic-forms` in that
region of the current reply worksheet. Retain other valid codes on the same
line, separated by commas. Merge the reply and rerun strict QA. Review any
changed source or target again. An acknowledgement never waives the layout,
glyph or artwork checks.

If a Persian sentence
starts with an English word, put U+2067 (RLI) before the sentence and U+2069
(PDI) after it. Both linters add only missing isolation; keep pure English and
Persian-leading sentences unwrapped.

## Step 8: Clean the artwork

Refresh masks after merging worksheets: source text, language, geometry, or keep/erase decisions may have changed. Retain any approved free-lettering mask option when rebuilding.

```bash
revayat-comic mask --doc "$WORK/comic.json"
revayat-comic clean --doc "$WORK/comic.json"
```

When delivering separate cleanup PDFs, set `OUT_DIR` to the delivery folder.
Capture and inspect the balloon edition before clearing on-art lettering.
Keep both PDFs beside the translated edition with distinct filenames.

```bash
revayat-comic clean --doc "$WORK/comic.json" --capture-editions --bubbles-only
revayat-comic export --doc "$WORK/comic.json" --cleanup-edition balloons --out "$OUT_DIR/01-balloons.pdf"
revayat-comic clean --doc "$WORK/comic.json" --capture-editions
revayat-comic export --doc "$WORK/comic.json" --cleanup-edition all-lettering --out "$OUT_DIR/02-all-lettering.pdf"
revayat-comic qa package --doc "$WORK/comic.json" --package "$OUT_DIR/01-balloons.pdf"
revayat-comic qa package --doc "$WORK/comic.json" --package "$OUT_DIR/02-all-lettering.pdf"
```

The balloon pass can refine stored contours. If the next capture reports stale
masks, keep the first PDF, run `revayat-comic mask --doc "$WORK/comic.json"`
with the same free-lettering options and retry the full capture. Check both PDFs
against the current evidence before delivery.

If capture cannot verify a speech or thought balloon, inspect the original at native size.
First correct the ink box and check the panel edge. For an open or irregular balloon,
a reviewer can trace a smaller, safe area of paper. In that locked region, set
`reviewed_paper` to an object with `text_bounds` equal to its current `bbox` and
`points` containing eight distinct `[x, y]` vertices in clockwise page order.
Trace a strictly convex shape inside the outline. Leave clearance for the two-pixel
cleanup inset and check every glyph, corner, and adjacent drawing. Never reuse a
detector's cached contour as approval.

The shape must fit the panel, cover the ink center and at least three quarters
of its box, and contain at least half paper by brightness. Its bounding box can
cover up to 16 times the ink box area and at most 16,777,216 pixels. If the shape
cannot safely cover all the letters, stop and record the region. Moving the
worksheet box clears the review. After every edit, run `mask` again, repeat
both cleanup captures, and inspect the source, clean page and lettering at 1:1.

For a locked on-art region whose automatic mask misses part of a glyph or halo,
trace the actual ink at native size. In the workspace, save an 8-bit grayscale
PNG at `reviewed-masks/<region_id>.png`. Use 255 only for the approved footprint
and 0 everywhere else. Set the region's `reviewed_ink` object to the current
`text_bounds` (its `bbox`), the crop's absolute `bounds` as `[x,y,width,height]`,
the relative `path` above, and the PNG's lowercase file digest in `sha256`.
Keep the crop on the page and within 32 pixels of the text box on each side.
Moving the text box clears this approval. Rebuild masks after any change.

This region needs an approved repair. Use `clean --external-dir` with a native
clean page that covers **all** on-art edits on that page. Compare the repaired
texture, adjacent strokes, and every retained detail against the source.
Balloon and watermark cleanup use their own safeguards.

Dark restored dots or outlines can trigger the ink detector. In this case,
run ordinary `clean --external-dir` for inspection first. Have a second reviewer
compare each source and clean crop at 1:1. Reject visible lettering, broken lines,
texture seams and changes beyond the footprint. Record the decision in the
activity log. For each approved textured repair only, add `restoration` inside
`reviewed_ink` with these fields.

| Field | Value |
| --- | --- |
| `reviewer` | Name of the independent reviewer |
| `source_sha256` | Original page SHA-256 from the document |
| `mask_sha256` | Reviewed ink PNG SHA-256 |
| `rgb_sha256` | SHA-256 of the inspected final clean crop at `bounds`, decoded as row-major RGB8 bytes without headers |

Rebuild masks and capture with the same external pages. For these regions the
CLI verifies the exact approved composite in place of the brightness test.
It rejects unchanged or token edits. The receipt records a reviewer claim.
It cannot authenticate a person or judge the artwork. Never create receipts
automatically from uninspected renders. All later visual checks still apply.

Use approved external repairs with the relevant `clean` call when required.
For a line interrupted by source lettering, record both visible source endpoints
on the same straight stroke. In the region record, add a `restored_lines` array
with up to 16 segments. Use native page coordinates and choose the stroke
polarity. For example, `"restored_lines": [{"start": [110, 142], "end": [252, 310], "tolerance_px": 2}]`.
Use `"light": true` for light ink on a dark background. Run `qa check --strict`
and inspect the cleaned page with its new lettering hidden. Compare it with the
original at the same zoom. Verify adjacent artwork, halftone phase and both
connections visually.

To match a supplied reference, compare recognizable repeated words across its
dialogue, thought, captions, and effects. Bind the verified typefaces to those
roles in the worksheet. Copy licensed font files into the document workspace
and pass a separate binding for each single-face TTF or OTF:

```bash
revayat-comic typeset --doc "$WORK/comic.json" \
  --font speech=fonts/dialogue.ttf --font thought=fonts/thought.ttf
```

A worksheet entry such as `style: font:thought, outline` requests that exact
face. The path is relative to the document folder. QA reopens the pinned bytes
and checks the recorded face before accepting the render. Use a valid bundled
face when the licensed local face lacks a required glyph. The native fitter
reserves 8% of the shorter balloon dimension up to 28 px in larger
balloons. It preserves room for text in balloons narrower than 96 px and separates
joined lobes. QA recognizes pages rendered under the earlier margin policy. Rerun
typeset to apply the wider clearance to an older render. Inspect narrow and shared balloons at reading scale before delivery.

The cleanup PDFs preserve native samples and paper geometry. Continue to
typesetting and strict review before exporting the final translation.

Inspect the cleaned pages before setting new text. For masked on-art lettering over halftone or screentone, Rust uses nearby texture to fill the cleared strokes. Check the dots at 2x. Reject white wipe boxes and smeared texture. If an on-art region needs a cropped model edit, follow `references/fullpage-image-edit.md` and start with `clean --bubbles-only` for that page. Keep every page at its original dimensions and leave unapproved effects untouched.

To mark an authorized watermark at the same coordinates on every page, read `references/watermarks.md`, then run:

```bash
revayat-comic watermark --doc "$WORK/comic.json" --box "12 1840 300 44"
revayat-comic mask --doc "$WORK/comic.json"
```

Mark a watermark that moves from page to page in the worksheet for each page instead.

## Step 9: Set the Persian

```bash
revayat-comic typeset --doc "$WORK/comic.json"
```

The CLI uses the bundled Vazir fonts. Its page-wide balloon size cap uses speech balloons only: tiny SFX, captions, and signs must not shrink dialogue. Compare the lettering with the usable interior of each roomy balloon. If a line does not fit, reflow it before shortening it; keep the full wording in `fa_full` and review the shorter `fa` before merging again.

Set numeric rendering overrides and `drop_reason` on the matching region in the IR (`comic.json` stores `extra` keys directly on the region). Keep translation edits in the worksheet.

| Setting | When to use it |
| --- | --- |
| `extra.angle` | Match a slanted caption or crisp tilted SFX, in degrees from `-45` to `45`. Manual angles with magnitude at least `0.5°` rotate and are flagged for review; smaller angles render level. Automatic tilt detection starts at `2°`. Positive rotates clockwise; negative tilts up to the right. |
| `style: font:alias` | Select a licensed local font previously registered with `typeset --font alias=fonts/face.ttf`. |
| `extra.outline_px` | Match the original outline with an integer radius of `1` to `12` native pixels. |
| `extra.outline_alpha` | Match opacity on a scale of `1` to `255`; `255` is opaque. Use a lower value for a faint original halo. |
| `no-outline` in `extra.style` | Suppress automatic outlining when the source has no outline and the replacement remains legible. In a worksheet, use `style: no-outline`. |
| `extra.drop_reason` | Explain why a dropped detection containing source text should stay excluded, such as a duplicate region already covered elsewhere. Never use it to excuse missed lettering. |

Dropped source lettering is checked in every script, including a single letter or ideograph. Numeric-only labels and punctuation do not trigger this text check; the English-source Japanese protection policy remains separate. Automatic duplicate coverage requires the complete dropped rectangle inside an active translated rectangle and its complete source token sequence, in order, within the active source. A shared word, omitted negation, repeated-word mismatch, or partial overlap is insufficient. Inspect ambiguous OCR boxes or differently normalized text and record a truthful `drop_reason` only for a confirmed exclusion; restore and translate actual omissions.

Use `keep: yes` with empty `fa:` and `fa_full:` for protected Japanese lettering. Leave circled volume numbers and adjacent kept SFX outside the masks.

Protection requires alphabetic kana, including Japanese iteration and prolonged-sound
marks. A common punctuation character or a
standalone voicing mark from a kana Unicode block does not make a Han-only label
Japanese; inspect that region and resolve its translation or exclusion explicitly.

## Step 10: Check the rendered pages

```bash
revayat-comic qa check --doc "$WORK/comic.json" --strict
revayat-comic qa review-pack --doc "$WORK/comic.json"
```

Stop if `ok` is false. Fix the findings and rerun the affected stages. Then give the read-only Stage 5a reviewer `$WORK/review/flags.json`, the full-page `[SOURCE | RENDERED]` comparisons (`region_id=*`), and every 2x review crop, including high-risk regions, on-art lettering, titles, and SFX. Scan all four quadrants, margins, and SFX layers of every page, then inspect each crop. Use the Stage 5a checklist in `references/multi-agent-workflow.md` for the seven required defect classes: `UNTRANSLATED_TEXT`, `OUTLINE_MISMATCH`, `FONT_MISMATCH`, `ERASED_GRAPHIC`, `UNDERSIZED_BALLOON`, `HALFTONE_SMEAR`, and `MISSING_TILT`.

A visible defect is a `FAIL`. Record its exact codes in `$WORK/review/ledger.tsv` and never overwrite an unfixed `FAIL` with `PASS`. Stage 5b repairs every confirmed Stage 5a `FAIL`, reruns strict QA, and refreshes the pack. In Stage 5c, an independent reviewer who did not make the repairs opens every repaired page and its crops in the refreshed pack, then fills the current ledger template. Repeat 5b -> 5c until no `FAIL` or unresolved row remains. Before export, run:

```bash
revayat-comic qa review-pack --doc "$WORK/comic.json" --verify-ledger
```

Start `ledger.tsv` from the generated `ledger.template.tsv`. Preserve its seven-column header, every row, and each `review_id`; the reviewer fills verdicts, defect codes, and notes after opening the current images. Every page has a required `region_id=*` full-page row in addition to its flagged region crops. Resolve each manifest `crop_path` relative to the directory containing `flags.json`.

Review comparisons preserve exact spatial `1:1` in RGB8. Region crops use exact integer `2x` by default (`--scale 1` gives native `1:1`); full pages stay native at either setting. Each comparison panel has an `80,000,000`-pixel limit. If a `2x` crop exceeds it, regenerate with `--scale 1` and inspect its native pixels at `2x` viewer zoom. Older packs may contain downsized images; regenerate a rejected pack and review its current evidence.

A vision viewer may downscale the comparison even when the PNG is native. The Claude vision API rejects images over 8000 px on either axis; a 4500 px page produces a 9004 px side-by-side. If the viewer downscales or rejects it, inspect native `1:1` region crops and split matching source and rendered pages into tiles that display at native resolution. Cover the whole page and record findings for unlisted regions in its `region_id=*` row.

The review ID binds approvals to the current document context, source and rendered hashes, and exact crop bytes. Keep the previous ledger as repair history. A changed ID requires a fresh review of every current row, including pages outside the repair set. Use the current seven-column template and keep `stage=5a` on Stage 5c verdicts too; that is the verifier's ledger format. Legacy six-column ledgers also require regeneration and fresh review. An unchanged regeneration keeps the same review ID. Strict QA remains a separate requirement.

If the artwork changed outside the approved edit areas, compare the original with the cleaned and rendered pages before trying again. Check `artwork_pixels_changed` and reopen the rendered pages after every repair.

QA checks original integer color samples and alpha, including 16-bit precision,
as well as the RGB lettering proof. Normal export also requires current cleaning,
rendering and compression-review evidence. After a masking, geometry, action,
source-text, or source-language change, run `mask` -> `clean` -> `typeset` ->
`qa check --strict`. After a change limited to target text, target language,
style, outline, or angle, start at `typeset` and run strict QA again. If an
approved clean-only repair PNG changes, rerun `clean --external-dir`, then
`typeset` without that directory and run strict QA again. Open any
new linguistic or compression findings, then regenerate the review pack for
Stage 5. If v2.0.7 rendered any rotated pages, rerun `typeset` with v2.0.8 to
pick up the rotation sampler before refreshing their review pack. Older
workspaces may need a one-time rebuild from the first stale stage; detection
does not need to run again.
An export's own old stamp does not prevent producing a new edition.

## Keep a Japanese effect beside a translated gloss

Leave the whole kept box protected by default. If a Latin gloss overlaps a gap
between Japanese strokes, inspect the original at native size. Have an independent
reviewer mark the complete Japanese ink, punctuation and white halo. Stop if
the letters share ink that cannot be separated.

The kept region must be locked, marked `keep`, and recognized by the Japanese
script guard. The neighboring editable gloss needs its own locked `reviewed_ink`
mask. Add `reviewed_keep` on the kept region only after the review.

| Field | Value |
| --- | --- |
| `text_bounds` | Current kept `bbox` in native coordinates |
| `source_sha256` | SHA-256 of the immutable source page |
| `path` | `reviewed-keeps/<kept_id>.png` inside the document folder |
| `sha256` | SHA-256 of that PNG |
| `gloss_id` | ID of the single adjacent translated gloss |
| `ink_sha256` | Current SHA-256 of that gloss's reviewed ink mask |
| `reviewer` | Independent reviewer who checked the two outlines |

Use an 8-bit grayscale PNG the size of the kept box. Paint 255 over protected
pixels. Use 0 only in verified gaps. Cleanup can reach only those zeros that
also fall inside the named gloss's reviewed ink. Other regions still see a
fully protected box. The mask does not authorize drawing new lettering over
the Japanese effect. Refresh masks after changes. Check both clean editions
and the lettered page against the source, including every protected outline.

## Reviewed external lettering evidence

`typeset --external-dir` measures changed pixels against the native clean page. When the changed pixels of a placement are unambiguous, the measured area becomes its QA ink box. An empty delta or changed pixels shared with another external placement retain the conservative clipped patch box without review evidence. The paint permission and occupied area remain the full existing clipped patch.

For an ambiguous external placement, a reviewer can attest to its authored pixels in `region.reviewed_external_ink`. Supply evidence for the original locked region, its current target text, the current clean page and the exact external input.

| Field | Required value |
| --- | --- |
| `region_id` | Current locked region ID |
| `text_bounds` | Current region bounding rectangle `[x,y,width,height]` |
| `target_text_sha256` | SHA-256 of the exact UTF-8 target text |
| `source_sha256` | Current immutable source-page file SHA-256 |
| `bounds` | Native half-open rectangle enclosing the reviewed masks within the clipped patch |
| `path` | Document-relative `reviewed-external-ink/<region_id>.png` |
| `sha256` | Exact SHA-256 of that mask file |
| `clean_rgb_sha256` | SHA-256 of the clean-page crop at `bounds` |
| `external_rgb_sha256` | SHA-256 of the external-page crop at `bounds` |
| `reviewer` | Nonempty independent reviewer identity |
| `background` | Optional object containing `path` and `sha256` for `reviewed-external-ink/<region_id>-background.png` on the same grid |

Hash crop samples as raw row-major RGB8 bytes with no padding or file headers. The PNG masks must be 8-bit grayscale, nonempty, the exact size of `bounds`, and use only 0 and 255. A value of 255 in the primary mask marks a changed native pixel that carries this region’s authored lettering. The optional second mask marks changed art-only pixels that were reviewed separately. It grants no new authorization or cleanup approval.

Build the masks from the actual native lettering layers whenever available. Compare the edited image with the native clean page and with any reviewed pre-lettering artwork. Review all changes within each participating clipped patch. A change can be claimed by one or more reviewed ink layers, or by a reviewed background mask. A change left unclassified in an explicitly reviewed patch, claimed as both ink and background, unchanged, or outside the permitted patch causes the typeset stage to refuse it. Shared authored pixels remain present in both QA ink bounds.

Keep the underlying source and clean work intact and rerun `typeset` with the same external input after attaching the reviewed evidence. If any bound input changes, regenerate the evidence and obtain current review. The resulting `typeset.ink_box_basis` records `reviewed-mask`, `pixel-delta` or `legacy-patch`. Run the normal strict QA and final preservation checks.
