# Sound effects

Why they are treated separately from dialogue, and how to choose a policy.

## They are artwork

A speech balloon is a container with text in it. A sound effect is *drawn* —
stretched along a motion line, wrapped around a fist, outlined three times,
leaning at forty degrees, sometimes forming part of the composition. Replacing
one is a lettering job, not a translation job, and doing it badly is worse than
not doing it: you erase artwork and put a rectangle of Persian where a drawing
was.

So `sfx` is its own region kind, the default policy leaves them alone, and what
`revayat-comic` will match is the slant and nothing more — see the last section
for exactly where that line is drawn.

## The four policies

Set it in `comic.json` under `meta.sfx_policy`, before `clean`.

### `keep` — the default

The original stays exactly as drawn. Nothing is masked, nothing is repainted,
nothing is typeset over it.

Right for: almost every chapter. Readers of translated manga are used to
Japanese sound effects and read them as part of the art.

Still transcribe them in the worksheet. The transcription costs nothing, lands
in the glossary, and helps the next page.

### `translate`

The original lettering is removed and Persian is set in its place, inside the
region the original occupied.

Right for: clean, simple, upright lettering on a plain background — a `ドン` in
its own white gutter. Wrong for: anything stretched, rotated, outlined, or
overlapping a face.

Note what this costs: the artwork under the lettering has to be reconstructed by
the inpainter, and the result is only as good as that reconstruction. Check
`inpaint_heavy_pages` after cleaning.

### `bilingual`

The original stays and the Persian is produced — but **nothing reserves a place
to draw it**, so it is recorded against the page under `annotations` and `qa`
raises `annotation-unplaced` naming the region. It is not printed over the
effect it was supposed to sit beside: that is neither of the two things this
policy promises, and it was what happened.

Right for: study and reference editions where you place the gloss yourself, or
ship it as a note track. Wrong for: expecting a finished bilingual page out of
the box — use `translate` if you want the effect replaced.

### `annotate`

The artwork is untouched and the meaning is recorded in the document rather than
drawn on the page.

Right for: pages where you want the information available without touching a
pixel — and for producing a translator's note track separately.

## Choosing

| The lettering is | Use |
| --- | --- |
| stretched or perspective-warped | `keep` |
| rotated, on a readable background | `translate` sets it on the same slant |
| overlapping a face or detailed artwork | `keep` |
| part of the composition rather than a label | `keep` |
| upright, on flat background, in its own space | `translate` if you want |
| anything you are unsure of the reading of | `keep` |

The rule when in doubt is `keep`. Erasing hand-drawn lettering to replace it
with a guess trades a thing readers understand for a mistake.

## Translating one

An SFX is a *sound*, not a description. `ドドド` is `دادادا` or `غرش` — not
`صدای پای سنگین`.

Some usable equivalents (see `references/sfx-glossary.md` for the full manga SFX table and common mistranslation traps):

| Japanese | Sense | Persian |
| --- | --- | --- |
| ドン | a heavy impact | بوم / دام |
| ドドド | rumbling, approach | غرررش / غرش |
| バン | a bang, a slam | بنگ |
| ゴゴゴ | ominous pressure | غررر |
| ザッ | a sudden step, rush, footsteps | قدم / تَقِ قدم / خِش |
| キラ | a sparkle | برق |
| シーン | *silence* — the sound of nothing | سکوت |
| ドキドキ | a heartbeat | تُپ‌تُپ / تپش |
| ガシャン | breaking glass | شترق |

`シーン` is the one worth knowing: Japanese has a sound effect for silence, and
a literal reading of it makes no sense at all.

If you cannot read a sound effect from the crop, write what you can see in
`note:` and leave `fa:` empty. QA will report it as `sfx-untranslated`, which
under `keep` is expected and harmless.

## What QA says

| Code | When |
| --- | --- |
| `sfx-untranslated` (warning) | an SFX has no Persian and the policy does not require one |
| `untranslated-region` (error) | the policy *is* `translate` and one was left empty |
| `low-confidence-region` (warning) | the detector guessed this was lettering and nobody checked |

The last one is common on textured pages. Look at the crop; `drop: yes` if the
detector found screentone rather than a sound effect.

## The one it did not find at all

Detection misses effects, and a whole panel taken for a balloon silences the
free-lettering pass across everything drawn inside it — which is how a `BUMP`
went undetected on a real page while every count reported success. Add it from
the worksheet rather than accepting the loss:

```
@@ +bump sfx horizontal
box: 760 435 42 24
src: BUMP
fa: تلپ
```

`box:` is `x y w h` in the page's own pixels. The overview is downscaled on a
page longer than 1600 pixels, and the worksheet header prints the factor to
divide by when it is. Add `polarity: dark` for white lettering on black, and
re-run `mask` afterwards.
See `detection.md` for the same mechanism used to split a merged pair.

## Reconstructing what was under it

Under `translate` the original lettering has to come off the artwork, and the
built-in cleaners are limited: diffusion carries surrounding pixel values
inwards and will not redraw a speed line it has erased. For effects that sit on
real drawing, give the cleaner the whole patch. Set `CLEAN_REPAIRS` to the
directory of approved clean-only repairs for this chapter. Save each page
as `<page_id>.png`.

```bash
revayat-comic mask  --doc "$WORK/comic.json" --free-lettering solid
revayat-comic clean --doc "$WORK/comic.json" --external-dir "$CLEAN_REPAIRS"
```

`clean` refuses an unrepaired solid patch without an approved image supplied
through `--external-dir`, because flat fill or diffusion can blank or smear the
artwork. A missing external repair does not authorize that fallback. See
`artwork-preservation.md`.

## Leaving one effect as drawn under `translate`

The policy is document-wide; `keep: yes` is the per-region exception to it.

```
@@ p0004r012 sign vertical
src: 出雲荘
keep: yes
note: a background shop sign — artwork, not dialogue
```

The region ends as `kept_by_policy`, `clean` and `typeset` leave it alone, and
QA does not report it as untranslated.

**Do not use `drop: yes` for this.** `drop` means *there is no text here*, and
using it for real lettering makes `stats.states` count that lettering as
`dropped_false_detection` — which is the exact thing the census exists to rule
out. This project made that mistake on its first real chapter, on a Japanese
billboard, because `keep` did not exist yet.

## Matching lettering that was drawn

The current CLI sets local text with the shared Persian fitter and explicit
worksheet styles such as `bold`, `outline`, and `shadow`. It does not
automatically measure an effect's brush weight or reproduce its rotation,
curvature, perspective, or per-stroke pressure. It has no `--flat-sfx` flag or
automatic `typeset.contrast`, `stroke`, or `modulation` records.

For an effect whose drawn form matters, use `fullpage-prompt` and a reviewed
external page, then `typeset --external-dir`. The full-page request carries the
source, Persian, and geometry; the compositor limits the accepted edit to the
approved area. Inspect joins, line direction, stroke quality, and the repaired
artwork after composition. This workflow is described in
`artwork-preservation.md`.

The Rust library has separate measurement and transformed-lettering helpers in
`rust/revayat-vision/src/lettering.rs`, with synthetic tests for rotated and
curved output. Those helpers are not called by the current CLI typesetting
stage. Their presence is not evidence that a delivered page matched the source
lettering automatically.

## A placement under review stays unresolved

If the local typesetter cannot establish a safe lettering area, it records an
`unreliable` status and omits that overlay. QA blocks publication until the
region has an accepted result or an explicit policy decision. Check the cleaned
page as well: absence of a Persian overlay does not prove the earlier cleaner
left the original lettering in place.

An explicit `keep: yes` is the way to preserve an effect as drawn. Do not mark an
unrendered effect as translated to make the census pass. Source typeface
matching and individual brush flourishes require an externally reviewed edit
or lettering work; they are not inferred by the local command.

