# Crop edits for lettering on artwork

Use this workflow when lettering over artwork needs a cropped model edit. Read the overview, crop sheets, and `$WORK/story.md` before writing replacements. Use Persian digits (`۰–۹`) for translated numbers unless the reader chose a different numeral policy.

**Graphic badge preservation.** Never erase or redraw circled volume numbers such as `⑮` or other standalone numeric art such as map pins and watch displays. Preserve adjacent Japanese SFX that are kept or not listed for replacement. Mark protected regions `keep: true` (`keep: yes` in the worksheet) and exclude their pixels from the edit and paste masks. Name them in the prompt and verify they are pixel-identical in the composite. On RTL Persian covers, title pages, and tables of contents, the circled volume badge belongs on the left of the Persian title (`⑮ سکیری`, shown in visual order). Position the title to the right of the kept badge without moving or overlapping it.

**Tilt or slant.** Measure the source angle. For slanted caption boxes and crisp tilted SFX over halftone, prefer Rust cleanup and deterministic `extra.angle`. This preserves the screentone that generative diffusion can smear. Send a crop only if Rust cannot reproduce or clean the lettering, and state the measured angle if the model will letter it. If v2.0.7 rendered rotated lettering, rerun `typeset` with v2.0.8 to pick up the rotation sampler, then refresh the review pack.

## Prepare the crop

If the model letters a Persian name, keep the hyphen in `-سان`, `-چان`, `-تان`, and `-ساما` so narrow layouts can wrap after it. Use a ZWNJ only for `-کون` (`ساهاشی‌کون`) so it stays on the same line as the name.

Merge and review the worksheets, refresh masks for the current source and decisions, then clean the speech balloons. Retain any approved free-lettering mask option. Take the page's actual ID from `comic.json`:

```bash
revayat-comic mask --doc "$WORK/comic.json"
revayat-comic clean --doc "$WORK/comic.json" --bubbles-only --capture-editions
revayat-comic fullpage-prompt --doc "$WORK/comic.json" --page p0009 --model imagegen > "$WORK/p0009-edit.json"
```

`fullpage-prompt` writes the page paths, dimensions, and text map to stdout. `--model <MODEL>` names the image editor in the prompt. The example uses the host's built-in image editor. The cleaned page is the crop source. Skip the image edit if the page has no approved on-art replacement.

Crop one lettering zone at a time. Find the full visible footprint of the letters, including the farthest drop shadow, glow, and outline, and leave 120-240 px of artwork beyond it at the original page scale where the page permits. At a page edge, keep all visible effects and pad if the model needs more room without stretching. Record the source rectangle (`x`, `y`, width, height) and any padding. Keep adjacent balloons out of the crop where possible. Stage input crops inside the connection's allowed input root.

Use the editor's supported aspect ratio for the crop. Pad the crop at source scale when the editor needs a square. Record the padding and returned dimensions before registering the edit against the source. Keep all lettering effects and enough surrounding detail to spot alignment drift.

For multiple small SFX or labels, a `2×2` grid can save requests. Use equal square crops with the same shadow-inclusive margins, separated by a 4 px magenta (`#FF00FF`) cross. Specify the exact text per quadrant (`TOP-LEFT`, `TOP-RIGHT`, `BOTTOM-LEFT`, `BOTTOM-RIGHT`). Use solo crops if a grid would clip effects, lose lettering detail, or put a nearby numeric badge at risk. Split the returned cells at the divider and realign each one separately.

## Submit and inspect the edit

Send the crop as the only image reference. State that the target text is Persian when asking the editor to letter. Check the returned image's actual dimensions and keep the source crop and candidates separate.

**Outline fidelity.** Before writing any prompt, measure the source outline at native page scale and state its color, width, and opacity or softness. Write `no outline` if there is none. In a clean-only prompt, use the measurement to define how far to erase. In a replacement prompt, use it to match the new letters. For example, `SAKURAKO GOKURAKUIN` may need a thin, faint 1 px halo with no thick white sticker outline; a chapter title may need a crisp 1.5 px white outline. For `FLASH` or `STEP`, specify a crisp thin white outline matching the original over intact halftone dots, with no flat white wipe box. Scale the width when resizing the crop.

Use the four-part Variant C prompt (or Variant D clean-only restoration followed by Rust Vazir) from `references/gemini-flash-prompting.md`:

1. **Context and framing lock**: state the medium (`full-color` or `monochrome` manga crop), lock exact `1:1` framing, and name how many approved source-text elements are replaced, regardless of script.
2. **Named protected freeze zones**: list every nearby landmark that must stay pixel-identical, especially kept or unlisted adjacent Japanese hiragana/katakana/kanji (`うわあああ`, `ゴゴゴ`), standalone volume badges (`15`), map pins (`1-8`), character faces/hands, and panel or balloon borders.
3. **Step 1, erase and restore texture**: remove only the exact listed source text (including explicitly approved SFX, regardless of script) plus its full drop shadow, outline, and glow, and name the exact surface texture to reconstruct (uniform black-dot halftone grid, sharp radial ink speedlines, flat `#000000` ink, or painted fabric/skin) with zero gray blur.
4. **Variant C only, positive Persian lettering and glyph anatomy**: give verbatim Persian with line breaks, exact ink color and outer outline/halo color + pixel width, angle, scale, and positive Persian glyph descriptions (final/standalone `ی` has a smooth open tail with empty space and zero dots underneath; medial `ـیـ` keeps two small dots; `ک` keeps a clean diagonal top stroke; keep the approved digits exactly as supplied; never write forbidden Arabic glyphs inside the prompt). Variant D stops after texture restoration and must return artwork free of the listed source lettering within its approved footprint.

Flat solid-color pages and multi-line lists (such as a table of contents) use deterministic Rust cleaning and typesetting. Use the reviewed Persian family and weight for ordinary speech. Reserve model crops for repairs that need artwork reconstructed.

Open the returned crop with `Read` at its actual resolution. Compare it with the original for ghost ink, mismatched outlines, lost tilt, smeared halftone, dotted final `ی`, altered badges or kept kana, and framing drift. Reject defective crops. Revise the prompt once or switch to clean-only restoration followed by Rust lettering.

## Paste back and review

1. Resize the return to the crop's original padded dimensions with Lanczos, then remove any recorded padding. Check nearby line intersections; reject the edit if the framing shifted.
2. Start from the bubbles-emptied page. Paste at the recorded `x`, `y` using a mask that includes the entire erased source footprint and all new lettering effects. Use a 4 to 6 px feather in clean surrounding artwork beyond both footprints so the blend cannot bring the old shadow back. Preserve every pixel outside the approved mask, including standalone numbers and hand-drawn frames.
3. Have an independent reviewer inspect the composite at native resolution. Review-pack comparisons preserve exact spatial `1:1` in RGB8 for full pages and exact integer `2x` for region crops by default. If the viewer downsamples a page, inspect matching native source/rendered crops and cover the full page with native tiles. Claude rejects images over 8000 px on either axis; a 4500 px page produces a 9004 px comparison. For a seam or halo, send a small `1:1` crop centered on it. Ask the editor to repair the affected strip, paste only the approved strip at its coordinates, and recheck it.
4. Save each approved composite as `<page_id>.png` in a separate directory at the original page dimensions. Leave the original and cleaned images unchanged. Remove only the temporary crops you staged.

For Variant C, put only composites that already contain the approved Persian lettering in `$EDITED`:

```bash
revayat-comic typeset --doc "$WORK/comic.json" --external-dir "$EDITED"
```

For Variant D, save the approved clean-only `<page_id>.png` in `$CLEAN_REPAIRS`, separate from `$EDITED`. Run full cleaning (omit `--bubbles-only`), then let Rust add the Persian lettering:

```bash
revayat-comic clean --doc "$WORK/comic.json" --capture-editions --external-dir "$CLEAN_REPAIRS"
revayat-comic typeset --doc "$WORK/comic.json"
```

Never put a clean-only PNG in the directory passed to `typeset --external-dir`: that can mark an on-art region as already lettered. Keep rendered pages out of both input directories. The CLI clips edits against kept regions; inspect protected numbers, kept kana, and balloon borders before approval. For either variant, run `revayat-comic qa check --doc "$WORK/comic.json" --strict` and follow Stage 5a -> 5b -> 5c in [the review workflow](multi-agent-workflow.md). Stage 5b repairs every confirmed failure. Never change an unfixed `FAIL` to `PASS` in `ledger.tsv`. An independent Stage 5c reviewer must inspect every repaired page in the refreshed pack. Repeat repairs and re-review until zero `FAIL` rows remain before export.
