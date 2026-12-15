# Native Word companions and comic PDF workflows

Use the helpers shipped with this Revayat installation. A separate Docx or PDF
Processing Pro plugin is not required. The Word companion is an editable
translation/review snapshot; the primary book remains CBZ, PDF or page images.

## Export an editable Word companion

After importing and recording the translations or review notes you want to
share, select `REVIEW_OUTPUT` as a new `.docx` file path. For a CBZ/PDF primary
edition, place it beside the actual `OUTPUT` file. For a delivered page folder,
it may be a new file inside that folder. `OUTPUT` keeps its meaning from the
main skill; do not append filenames to a primary edition's file path. Run:

```bash
revayat-comic review-docx \
  --doc "$WORK/comic.json" --out "$REVIEW_OUTPUT"
```

Choose a **new** filename. Existing files, folders and symlinks are refused;
there is no overwrite option. A review companion may contain unresolved content,
so it does not require the primary publication gate to pass first.

To deliver the comic and its Word companion from one chapter snapshot, use
the paired export command:

```bash
revayat-comic export --doc "$WORK/comic.json" --out "$OUTPUT" \
  --review-docx "$REVIEW_OUTPUT"
```

Unlike a standalone review, paired export can replace an existing book and
companion. Save manual Word edits under another name before repeating it.
Paired export stages both outputs before publication. The
companion records the digest of the committed chapter, including its
primary edition record. For an interrupted export, follow the
[publication recovery instructions](recovery.md#interrupted-publication).

The companion contains the chapter identity and source/target languages,
the exact input-document hash, every source page ID and its pixel dimensions,
known PDF point dimensions, and every region in recorded reading order. Each
region retains its stable ID, kind, speaker, state, source text, displayed
Persian, full Persian variant, and available review/processing notes and
recorded review decisions. Empty pages and absent Persian are explicit.
Recorded review codes are history, not fresh semantic approval.

Text is editable Word text, not a screenshot. Persian remains in logical
Unicode order with its ZWNJ, ezafe and deliberate blank lines. Paragraph and
run direction are separate so Latin identifiers are not blindly forced RTL.
The writer emits editable Word tabs, including consecutive and trailing
tabs. It requests Vazir for Persian and Latin text. Fonts are not embedded.
A viewer may substitute an installed font.

The JSON result includes `path`, `sha256`, `snapshot_sha256`, `pages`, `regions`
and `review_only: true`. A paired export puts these fields under `review`.
Compare `sha256` with the DOCX and `snapshot_sha256` with the exact bytes of
the chapter. Even a change to JSON whitespace affects the chapter digest.
These counts describe the source snapshot, not Word's
rendered pagination. Word can repaginate editable text; this companion makes
no claim to preserve the comic's physical layout or to certify its artwork.

### Check an existing review

Keep an untouched copy of the DOCX, the chapter and the JSON receipt before
editing. If you saved the command's JSON output as `receipt.json`, this
read-only check works for either form of receipt in Bash with jq and OpenSSL.
Set `REVIEW_OUTPUT` to the file you want to check. The receipt never chooses
which file to open.

```bash
(
  set -euo pipefail
  hash_file() { openssl dgst -sha256 -r < "$1" | cut -d' ' -f1; }
  word_hash=$(hash_file "$REVIEW_OUTPUT")
  chapter_hash=$(hash_file "$WORK/comic.json")
  jq -se --arg word "$word_hash" --arg chapter "$chapter_hash" '
    length == 1 and (.[0] | (.review // .) |
      .review_only == true and .sha256 == $word and .snapshot_sha256 == $chapter)
  ' receipt.json
)
```

A result of `true` means both files match this receipt. If either changed,
compare the two digests separately before applying corrections. Use the
primary package check for the comic itself.

## Make corrections without losing identity

1. Review the source/Persian pair and notes under the unchanged region ID.
2. Apply accepted changes to that ID in the existing worksheet. Preserve its
   mapping headers; use the [recovery workflow](recovery.md) for stale mappings.
3. Merge and repeat the affected processing and QA stages from the main skill.
4. Export another companion to a new filename when a fresh snapshot is needed.

Editing Word does not automatically change `comic.json`, worksheets or the
primary edition. Full variants must survive any reviewed shortening. A Word
file edited after export also no longer has the hash printed by that export.

## Safe publication and practical limits

Standalone `review-docx` holds the workspace claim while reading the chapter, then uses a
separate destination claim and publishes a complete staged file without
replacing an existing destination. It rechecks the input generation before
publication. It never writes the document or its primary-export metadata.
Keep the review outside source, asset and worksheet directories, including
any folder set with `--worksheets`. Reserve the folder's parent directories
even before you create the folder. If you open the chapter through a
symlink, keep deliveries outside the worksheet folders beside both the
link and the actual chapter. Rust callers with a relative worksheet
setting must pass the chapter path to `export_review_document`.
If another process holds a claim, wait for
it to finish. If an earlier export is pending, follow the [recovery guide](recovery.md#interrupted-publication).
A standalone review leaves that journal intact.

| Limit | Reason |
| --- | --- |
| 64 MiB input `comic.json` | Bound the JSON read before parsing. |
| 2,000 pages and 20,000 regions | Bound chapter traversal and document structure. |
| 2,000,000 emitted text characters | Bound transcript content, including headings and repeated review material. |
| 100,000 paragraphs and 100,000 text runs | Bound blank-line and mixed-direction markup expansion. |
| 32 MiB main document XML | Bound the uncompressed document before ZIP publication. |

Exceeding a limit fails rather than truncating. Review exceptionally large work
as separate chapter workspaces. No images or font binaries are embedded.
The standalone writer stages the complete file in the destination directory
and uses a no-replace operation. It never falls back to overwriting a file
that appeared while the document was being prepared.

If a standalone export fails at runtime, the CLI returns a nonzero status,
writes a diagnostic to stderr and emits JSON with `ok: false` on stdout.
Invalid XML control characters are errors, never silently deleted or substituted.
Resolve the reported issue and use a new output path when an existing artifact
must be kept. Preserve evidence from an interrupted write for inspection.

CLI diagnostic logs use the shared run logger. They do **not** replace the
[translation activity log](translation-log.md). The using agent must record the
actual companion result, snapshot/artifact hashes and remaining review items in
the output-side activity record. Keep that record beside the delivered Word
file when its folder differs from the primary edition's folder.

## Use the existing PDF preservation path

For a comic PDF, follow the main import workflow:

```bash
revayat-comic import "$INPUT" --out "$WORK"
```

Specify the source reading direction/language as described in the main skill.
The importer uses the embedded image when the PDF structure proves it is the
whole visible page; other pages use the bounded render path. Known visible PDF
paper dimensions are recorded separately from immutable raster dimensions.
An arbitrary fixed-DPI OCR conversion must not replace that baseline.
Composite-page rendering retains the native density of embedded scans within
the allocation bound; an oversized page is refused rather than downsampled.
An undersampled visible-pixel reference cannot certify the delivered page.

Use the existing mask, cleaning, typesetting and QA stages. For the PDF example
below, `OUTPUT` is the actual new primary PDF path, such as
`out/chapter-fa.pdf`; its parent is the delivery directory:

```bash
revayat-comic qa check --doc "$WORK/comic.json"
revayat-comic export \
  --doc "$WORK/comic.json" --out "$OUTPUT"
revayat-comic qa package \
  --doc "$WORK/comic.json" --package "$OUTPUT"
```

Check the real exit statuses and report contents. The PDF writer uses recorded
paper dimensions when available; a raw image's pixels alone do not establish a
physical paper size. Package checking concerns the committed visible page and
artifact bytes. Extracted text, OCR confidence or approximate page similarity
cannot substitute for integrity verification.

When source detail is poor, inspect separately identified reading/enhancement
copies under the [artwork rules](artwork-preservation.md). Optional OCR is
evidence for reading, not permission to replace originals or approve meaning;
see [OCR guidance](ocr.md). This installation does not claim to ship general
PDF form filling, table extraction, arbitrary PDF editing or Word import.

## Verify the companion's presentation

Check that the file opens in a compatible Word viewer and that source text,
Persian, Latin/numeric spans, punctuation and blank paragraphs remain readable.
Inspect early, middle and final source-page sections and an empty/unresolved
page. Make a correction in a separate copy to confirm the text is editable.

Word or LibreOffice can provide an optional PDF preview for visual inspection.
Keep that preview separately named; it is a rendering of the review companion,
not the primary comic PDF. A renderer is not bundled or automatically installed.
If none is available, report structural checks and the missing visual check
separately. XML/ZIP validity alone does not prove readable Persian.

## Camera scans

New imports use the display orientation written by the camera. Bounding boxes, masks, sheet images and PDF pages use those coordinates. A quality-zero archive or page folder keeps the original bytes of an untouched scan, including its orientation tag. When a supported raster has the wrong extension, Revayat names the imported and delivered page for its actual encoding.

If a chapter created before 2.1.6 contains a rotated or mirrored scan, keep the chapter and its deliveries. Import the original into a separate workspace, reopen the source and displayed page side by side, and transfer text by region after checking each box. Recreate masks and renders in the new coordinates. Old chapters containing only ordinary upright images can continue in place. Package QA reports a warning when a legacy PDF receipt can verify the delivery bytes but its matching original scan is unavailable. Restore the original to check its display orientation. An invalid orientation marker or a known mismatch produces an error.

Receipts using the earlier `schema_version` and `source_path` field names can be checked in place. Standalone `review-docx` records the SHA-256 digest of the file it reads, including the original field names and whitespace. With `export --review-docx`, the companion records the digest of the serialized chapter snapshot committed with that delivery. Compare it with the chapter saved after export. Earlier bytes can differ even if the dialogue stayed the same.

## Checking a delivery

An empty page folder cannot pass QA even with an empty chapter and a matching
metadata digest. When moving identical copies, keep the page count if it was
recorded. A legacy receipt can omit the count. A null or incorrect count
conflicts with the manifest. Restore a known matching receipt before retrying.

Run `qa package --doc "$WORK/comic.json" --package "$OUTPUT"` with the chapter that produced the delivery. Match each page ID and its position, and check the declared count. A PDF must match any paper dimensions recorded in the chapter. Older chapters without paper dimensions still use the PDF export manifest.

A CBZ or PDF needs the SHA-256 of the whole file. A page folder uses the recorded hash of `ComicInfo.xml` and the hashes of its pages. If a digest is missing, recover the matching chapter backup or export to a new destination. Never compute a replacement hash from the file under review and paste it into the receipt.

An unchanged archived scan can prove its own display orientation. Rendered pages and JPEG copies may have the rotation baked into their pixels. Restore the matching scan to check the original orientation if QA warns that the scan is unavailable. For an orientation conflict, keep both copies and follow [Camera scans](#camera-scans) before transferring edits.
