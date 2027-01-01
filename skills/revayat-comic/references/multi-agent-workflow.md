# Six-Stage Multi-Agent Comic Translation Workflow

Every chapter translation runs through **six distinct, specialized agent roles** in order. Separating translation, layout, bilingual review, execution, visual recheck, and final sign-off prevents one busy pass from rushing Persian tone, missing on-art sound effects, or overlooking visual defects.

## Story Continuity Memory

Use the chapter workspace `$WORK` and the installed skill folder `$SKILL_DIR`
from the main guide. Pass those paths and the title's digit policy to every
worker. Apply the same mode to every `voice lint` and `falint` command, including
fixes. The examples assume the default of Persian digits. Each chapter or book
has a running `$WORK/story.md`.
Each translation worker and shard reads it before drafting, then records their
page beats, current scene, speakers and listeners, relationships, honorifics,
emotional register, and any open cross-bubble or cross-page sentences. Follow
[the translation policy](translation-policy.md#story-continuity-memory) for the
handoff fields. Workers can record their updates privately while drafting; the
coordinator schedules shared writes one worker at a time in page order. A shard
that needs an unresolved handoff waits for the prior shard's update.

## Stage Overview

| Stage | Persian Title | Role | Primary Input | Required Output |
| --- | --- | --- | --- | --- |
| **1** | ترجمه اولیه | Initial Translation Agent | Full page images, crop sheets, OCR/worksheet stubs, chapter glossary, `story.md` | Draft worksheets (`pNNNN.done.txt`), `story.md` updates, glossary proposals |
| **2** | صفحه آرایی | Layout & Typesetting Planner Agent | Draft worksheets + full page images + bubble/region geometry | Line-broken, spaced worksheets + routing tag (`typeset` vs `fullpage_edit`) per region |
| **3** | بازبینی | Bilingual & Tone Review Agent | Original full pages + draft/planned worksheets + Persian voice guide | Reviewed, natural spoken-Persian worksheets with zero AI tells and verified meaning |
| **4** | اعمال ترجمه | Apply Translation Agent | Approved worksheets + `comic.json` | Emptied clean speech bubbles + approved crop edits pasted back in place + Vazir RTL typeset pages |
| **5a** | بازبینی خصمانهٔ تصویر | Adversarial Visual Recheck Agent (read-only) | Strict QA, every full-page comparison, and every 2x review crop | `$WORK/review/ledger.tsv` with each page and crop verdict and exact defect codes |
| **5b** | اصلاح هدفمند مشکلات | Defect Repair Agent | Every confirmed `FAIL` in `$WORK/review/ledger.tsv` | Targeted fixes, strict QA, and a refreshed review pack |
| **5c** | بازبینی مستقل اصلاحات | Independent Re-reviewer (read-only) | Refreshed pack, prior `FAIL` rows, and list of repaired pages | Verdicts on current evidence; repeat 5b -> 5c until zero `FAIL` rows remain |
| **6** | بازبینی نهایی و تحویل | Final Review & Delivery Agent | Verified final pages + `qa check --strict` + `qa review-pack --verify-ledger` | `qa package`, requested editions, translation & QA log |

---

## Stage 1 — Initial Translation (`ترجمه اولیه`)

**Objective:** Read the actual page images and crop sheets with your own eyes, verify character names/terms against official sources, and draft natural, expressive Persian dialogue that sounds like real spoken Persian — never stiff machine translation or bookish officialese.

### Prompt Template (Stage 1)

```text
Role: Stage 1 — Initial Translation Agent (ترجمه اولیه) for Revayat Comic.
Input files:
- Full original pages: $WORK/pages/pNNNN.*
- Open each page's `overview` and all `sheets` listed in $WORK/comic.json. Resolve the paths relative to $WORK.
- Pending worksheets: $WORK/worksheets/pNNNN.txt
- Story Continuity Memory: $WORK/story.md (read before drafting)
- Locked terms: `constraints.glossary` from the current page's `context` output
- Persian voice rules: $SKILL_DIR/references/voice/index.md and all four required writing guides

Instructions:
1. Inspect EVERY full page image and crop sheet visually before translating a single line. Never guess dialogue from OCR alone.
2. Check character names, honorifics, titles, and recurring terms in comic.json's glossary (and confirm canonical spellings once per series). Keep names and pronouns consistent across the entire chapter.
3. Translate into living, spoken Persian matched to each speaker's personality, age, emotion, and relationship:
   - Use natural colloquial spoken Persian for casual/emotional speech (e.g., «می‌رم»، «بگو ببینم»، «ای بابا»، «داره دیر می‌شه») and appropriate formal register only for formal characters, narrators, or official announcements.
   - Avoid literal English calques, passive «... شد» when active impersonal plural fits, stiff «می‌باشد / دارای / توسط / یک ... خوب», and AI-sounding phrasing.
   - Translate sound effects (SFX) and exclamations idiomatically (e.g., "MM-HMM" -> «آره، آره.» or «اوهوم، اوهوم.»; "TCH!" -> «اِه!» or «چِق!»; "UWAAAAH!" -> «آااااه!» with madda ONLY on the first alef).
   - Never soften, omit, or censor meaning.
4. Preserve every stable region ID (`@@ pNNNNrNNN`) and assign an explicit terminal action (`fa:`, `keep`, `drop`, `erase`).
5. Follow the title’s digit policy (Persian by default) in dialogue, titles, captions and translated on-art text. Mark standalone numeric art (volume 15, map pins 1-8, watch 00:00) keep and exclude it from edit masks. Record the source angle and weight of handwritten or tilted sketch lettering and preserve hand-drawn frames.
6. Update story.md with the page or shard beats and open continuations in the assigned write slot. Keep Japanese honorifics in Persian script and read connected balloons aloud together.

Output: Draft worksheets (pNNNN.done.txt), story.md updates, and glossary proposals for the coordinator.
```

---

## Stage 2 — Layout & Typesetting Planning (`صفحه آرایی`)

**Objective:** Shape every translated string to physically fit its bubble or artwork zone, enforce clean line breaks, generous line spacing, proper RTL punctuation, and decide which regions use deterministic Vazir typesetting or cropped on-art editing.

### Prompt Template (Stage 2)

```text
Role: Stage 2 — Layout & Typesetting Planner Agent (صفحه آرایی) for Revayat Comic.
Input files:
- Original full pages: $WORK/pages/pNNNN.*
- Stage 1 draft worksheets: $WORK/worksheets/pNNNN.done.txt
- Region geometry: $WORK/comic.json

Instructions:
1. Inspect every region's shape and width on the full page:
   - Narrow/vertical speech bubbles: keep trailing punctuation with its word. Keep the hyphen in `-سان`, `-چان`, `-تان`, and `-ساما` so the line can wrap after it. Only `-کون` takes a ZWNJ instead (`ساهاشی‌کون`); never break it onto its own line.
   - Map labels, diagram callouts, and stacked captions: balance line lengths evenly and specify generous vertical line spacing (line-height >= 1.38x font size) so Persian dots/ascenders never collide between lines.
   - RTL Persian covers, title pages, and tables of contents: place the circled volume badge on the left of the title (`⑮ سکیری`, in visual order). Keep the original badge at its coordinates. Put the Persian title on its right with room between them.
2. Classify EVERY active region into exactly one rendering route:
   - `typeset`: speech balloons, flat titles and lists, slanted caption boxes, and crisp SFX Rust can match. Keep the speech-balloon size cap separate from the size of captions and SFX.
   - `fullpage_edit`: on-art lettering whose background or hand-drawn shape needs a cropped edit. Use Stage 4's `revayat-comic fullpage-prompt` manifest.
3. Verify the selected digit style and Persian mechanics: proper ZWNJ (`می‌`, `نمی‌`, `‌ها`, `‌ترین`), Persian punctuation (`،`, `؛`, `؟`), and `RLI`/`PDI` isolation for mixed Latin/Persian lines (e.g., `MBI`).

Output: Layout-planned worksheets and per-page `fullpage_edit` region manifests.
```

---

## Stage 3 — Bilingual & Tone Review (`بازبینی`)

**Objective:** Independently audit meaning fidelity, natural Persian comic tone, terminology consistency, and mechanics before a single pixel is rendered. Load and apply all four writing skills in `references/voice/index.md` again, including in every review shard.

### Prompt Template (Stage 3)

```text
Role: Stage 3 — Bilingual & Tone Review Agent (بازبینی) for Revayat Comic.
Input files:
- Original full pages: $WORK/pages/pNNNN.*
- Stage 2 worksheets: $WORK/worksheets/pNNNN.done.txt
- Glossary: the `glossary` field in $WORK/comic.json

Instructions:
1. Perform a line-by-line bilingual read against the original pages:
   - Catch any mistranslation, dropped nuance, swapped speaker, wrong number, or awkward punctuation (e.g., English `...` flipped to the wrong side, `?!` turned into `?`, or wrong madda like `آآآآه!` instead of `آااااه!`).
2. Read every Persian line aloud mentally:
   - Rewrite any stiff, robotic, overly formal, or translationese line into natural spoken Persian that fits the character's voice and emotional beat.
   - Check comedic timing, shouts, whispers, and hesitation markers so dialogue feels like a real Persian manga edition.
3. Run `revayat-comic voice lint "$DRAFT" --check --style` on each Persian draft. After merging accepted worksheets, run `revayat-comic falint check --doc "$WORK/comic.json"`. Resolve mechanical and style findings against the source.
4. On English-source editions (`source_language: en`), confirm every Japanese kana/kanji-only SFX (`ゴゴゴ`, `うわあああ`) is marked `keep` and never translated or erased.
5. Confirm every region has an explicit terminal decision, natural spoken Persian tone, and zero unresolved glossary conflicts.

Output: Approved, review-signed worksheets ready for Stage 4 execution.
```

---

## Stage 4 — Apply Translation (`اعمال ترجمه`)

Clean and typeset speech balloons in bundled Vazir. Use the halftone-preserving cleanup and Rust lettering when they match the source. Where artwork needs a model edit, work on one wide-context crop at a time and keep approved composites in a separate PNG folder.

### Prompt Template (Stage 4)

```text
Role: Stage 4 — Apply Translation Agent (اعمال ترجمه) for Revayat Comic.
Input files:
- Approved Stage 3 worksheets and `$WORK/comic.json`
- Page-level edit manifests (`revayat-comic fullpage-prompt`)
- Gemini 3.1 Flash prompting guide (`references/gemini-flash-prompting.md`)

Instructions:
1. Merge approved worksheets (`revayat-comic worksheet merge`), run `revayat-comic falint fix`, and rebuild masks (`revayat-comic mask`) for the current source, language, geometry, and keep/erase decisions. Retain approved free-lettering mask options.
2. Use `revayat-comic clean` for deterministic lettering, including masked halftone cleanup where needed. Use `clean --bubbles-only` when preparing a page for cropped on-art edits; it leaves the on-art lettering in place for the crop.
3. For each `fullpage_edit` region, follow `references/fullpage-image-edit.md` and `references/gemini-flash-prompting.md`. Measure the original outline. Keep circled badges and adjacent Japanese kana outside the edit and paste masks. For Variant D, run `revayat-comic clean --doc "$WORK/comic.json" --external-dir "$CLEAN_REPAIRS"`. Keep clean-only PNGs separate from Variant C composites and `$WORK/rendered/`.
4. Run `revayat-comic typeset --doc "$WORK/comic.json"` for clean-only Variant D pages. Add `--external-dir "$EDITED"` only for Variant C pages whose composites already have the approved Persian lettering. Rust sets the ordinary speech balloons in Vazir in both cases.

Output: Rendered full pages at the paths recorded in each page's `rendered` field in `$WORK/comic.json`, ready for adversarial visual inspection.
```

---

## Stage 5a — Adversarial Visual Recheck (`بازبینی خصمانهٔ تصویر`, read-only)

Stage 5a checks the current evidence and writes `$WORK/review/ledger.tsv`. The reviewer does not edit pages, masks, or worksheets.

### Prompt Template (Stage 5a)

```text
Role: Stage 5a, read-only adversarial visual reviewer.
Run `revayat-comic qa check --strict --doc "$WORK/comic.json"`, then `revayat-comic qa review-pack --doc "$WORK/comic.json"`. Read `$WORK/review/flags.json` and resolve each crop_path relative to that file.

Open both sets of images with Read:
1. Every native 1:1 full-page [SOURCE | RENDERED] comparison: use the manifest row with `region_id=*` for each page. The CLI currently writes `crops/<page_id>-page-*.png`; if the manifest lists `pages/<page_id>-compare-*.png`, open that path. Scan top left, top right, bottom left, bottom right, then the margins, gutters, and SFX layers. Look for `UNTRANSLATED_TEXT`, `ERASED_GRAPHIC`, `FONT_MISMATCH`, and `UNDERSIZED_BALLOON`. Compare consecutive pages for weight and family drift. The full-page scan must include text with no region ID and text from dropped regions.
2. Every flagged region crop at 2x (`crops/*.png`). The RGB8 pack preserves exact spatial 1:1 for full pages and duplicates pixels at 2x for region crops. If a crop exceeds the 80,000,000-pixel limit per scaled panel, regenerate with `--scale 1` and inspect native crops at 2x viewer zoom. Compare the source and rendered halves using all seven checks below. Cover every high-risk area, on-art edit, title, and SFX. If the manifest omits a crop you need, inspect matching crops from the source and rendered pages. Record findings on the page's `region_id=*` row without adding unofficial ledger rows.

Vision APIs may downscale large images before you see them. Claude rejects images over 8000 px on either axis; a 4500 px page makes a 9004 px comparison. If the viewer downscales or rejects the comparison, inspect matching native 1:1 region crops and split the full page into corresponding source/rendered tiles small enough to view at native resolution. Cover the whole page, including margins, gutters, and areas with no region ID. Keep the original pack and its review ID; tiles are viewing aids.

Defect codes:
1. `UNTRANSLATED_TEXT`: English or other source text meant for translation still visible anywhere. Check for tiny `RUMBLE`, `FLASH`, or `STEP` beside Japanese kana or panel borders, including regions mistakenly marked `drop`. The dropped-source guard applies to every script and meaningful single-character text. A partially matching phrase or overlapping OCR box does not prove complete translation; inspect the original before accepting a `drop_reason`. Intentionally kept artwork is not a translation omission.
2. `OUTLINE_MISMATCH`: The replacement has a thick white sticker halo where the source credit or chapter title had a faint edge, or it lacks the source's crisp white or black outline over textured SFX. Compare thickness, opacity, and polarity.
3. `FONT_MISMATCH`: A font family or weight jumps between comparable regions or pages, such as heavy bold on a light title or table of contents.
4. `ERASED_GRAPHIC`: A circled volume number (`⑮`), panel border, speedline, or adjacent Japanese SFX stroke was erased, smudged, or redrawn.
5. `UNDERSIZED_BALLOON`: Text floats in a roomy speech balloon with far more empty space than in the original. Compare the lettering to the usable balloon interior.
6. `HALFTONE_SMEAR`: A flat white rectangle or blurry patch wipes out halftone or screentone dots behind an SFX.
7. `MISSING_TILT`: Text sits at 0° in a deliberately slanted caption box or over slanted source SFX where the matching `extra.angle` is needed.

Also reject malformed Persian (`PERSIAN_GLYPH`), misplaced RTL punctuation (`BIDI_PUNCT`), crowding or poorly broken lines (`TINY_OR_CRAMPED`), clipping or collisions (`OVERLAP_OR_CLIP`), and stray or residual ink (`SPECKLE_OR_NOISE` or `ERASED_RESIDUAL`).

Start from the current `ledger.template.tsv`. Preserve the exact header (`page_id\tregion_id\tstage\tverdict\tdefect_codes\tnotes\treview_id`), IDs, `stage=5a`, and `review_id`. Write an explicit `PASS` or `FAIL` on every row. A visible defect defaults to `FAIL`; record every applicable code in `defect_codes` and name the location and evidence in `notes`. Leave unreadable or missing evidence unresolved until it is replaced. A clean strict QA result or a previous approval is not a reason to mark `PASS`. Open every current image yourself; never carry approvals across a changed `review_id`.
```

---

## Stage 5b — Targeted Defect Repair (`اصلاح هدفمند مشکلات`)

Fix only the defects Stage 5a recorded. Rebuild from the first affected stage so the reviewer sees the repair on the current rendered page.

### Prompt Template (Stage 5b)

```text
Role: Stage 5b, targeted defect repairer.
Read every `FAIL` in `$WORK/review/ledger.tsv` and the corresponding regions in `$WORK/comic.json`. Repair every confirmed defect without changing passing regions. Correct the worksheet, route a fitting or tilt change to Rust, or repair one approved on-art crop using `references/gemini-flash-prompting.md`. Never overwrite an unfixed `FAIL` with `PASS`. Keep the failure open and block export if the repair is blocked.

Run these stages in order, each against `--doc "$WORK/comic.json"`:
- If a repair changes masking, `keep`/`drop`/`translate` or `erase` decisions, geometry, `source_text`, or source language: `mask` -> `clean` -> `typeset` -> `qa check --strict`. Retain approved mask options, and rebuild approved external crops from the fresh cleaned page where needed.
- If the repair changes a clean-only Variant D PNG within the same mask: `clean --external-dir "$CLEAN_REPAIRS"` -> `typeset` without `--external-dir` -> `qa check --strict`.
- If the repair changes only target text, style, outline, angle, or a lettered Variant C composite within the same mask: `typeset` -> `qa check --strict`. Pass `--external-dir` to `typeset` only for approved composites that already contain the lettering.

When upgrading from v2.0.7 to v2.0.8, rerun `typeset` on existing rotated pages before refreshing the review pack. When strict QA passes, run `revayat-comic qa review-pack --doc "$WORK/comic.json"`. Send Stage 5c the prior `FAIL` rows, repaired-page IDs, and the current template, comparisons, and crops.
```

## Stage 5c: Independent re-review

Assign a reviewer who did not make the repairs. Give them the refreshed pack and the previous ledger as repair history. They apply the Stage 5a checklist and tiled fallback to every repaired page and its crops, checking the original defects and any new ones. If the `review_id` changed, independently review all rows in the current template; never copy old approvals onto new evidence. Keep `stage=5a` in the TSV for compatibility with `--verify-ledger`; Stage 5c is a reviewer role, not a new ledger value. Replace any six-column ledger with the current template and review all its rows. Repeat 5b -> 5c until every row is resolved and zero `FAIL` rows remain.

---

## Stage 6 — Final Review & Delivery (`بازبینی نهایی و تحویل`)

Require strict QA and a complete Stage 5 ledger with zero `FAIL` or unresolved rows.
Follow [the delivery procedure](delivery.md) for every requested edition.

### Prompt Template (Stage 6)

```text
Role: Stage 6 — Final Review & Delivery Agent (بازبینی نهایی و تحویل) for Revayat Comic.
Input files:
- Stage 5 verified pages at the `rendered` paths recorded in `$WORK/comic.json`
- `$WORK/comic.json` and `$WORK/review/ledger.tsv`

Instructions:
1. Run `revayat-comic qa check --strict --doc "$WORK/comic.json"` and `revayat-comic qa review-pack --doc "$WORK/comic.json" --verify-ledger`. Do NOT export if either command exits non-zero.
2. Follow `references/delivery.md`. Compare every rendered page with its source and check consecutive pages for consistent lettering by role and natural Persian tone. Return defects to Stage 5b and repeat independent review.
3. Set OUTPUT for each requested CBZ, PDF or page folder. Run `revayat-comic export --doc "$WORK/comic.json" --out "$OUTPUT"`.
4. Run `revayat-comic qa package --doc "$WORK/comic.json" --package "$OUTPUT"` for each delivery. Check page count, page order, native dimensions and integrity. Stop on failure.
5. Append source and output hashes, page and region counts, strict QA, ledger and package results to the activity log started before step 1. Follow `references/translation-log.md` and read back the log beside each delivered file or inside the delivered page folder.

Output: Verified editions, activity logs and the delivery report.
```
