# Sound effects

Why they are treated separately from dialogue, and how to choose a policy.

## They are artwork

A speech balloon is a container with text in it. A sound effect is *drawn* —
stretched along a motion line, wrapped around a fist, outlined three times,
leaning at forty degrees, sometimes forming part of the composition. Replacing
one is a lettering job, not a translation job, and doing it badly is worse than
not doing it: you erase artwork and put a rectangle of Persian where a drawing
was.

Mark effects as `sfx` regions. The default policy preserves them. For effects
you translate, check the source slant, outline and artwork after lettering.

## The four policies

Set it in `comic.json` under `meta.sfx_policy` before building edit masks.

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

Inspect the cleaned image and the region's `fill` strategy to check how the
source lettering was removed. The `clean` report gives a page count under
`cleaned`.

### `bilingual`

The original stays. `typeset` records the supplied Persian gloss in the page's
`sfx_notes` for use in a reference or study edition. Plan any printed gloss
placement separately.

### `annotate`

The original stays. `typeset` records the supplied meaning in `sfx_notes`,
the same output used by `bilingual`. Use it to prepare a separate translator's
note track.

## Choosing

| The lettering is | Use |
| --- | --- |
| stretched or perspective-warped | `keep` |
| rotated, on a readable background | `translate` with a verified slant |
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
`note:` and use `keep: yes`. On English-source editions, Japanese kana or
kanji-only lettering stays as artwork.

## What QA says

| Code | When |
| --- | --- |
| `pending-region` | an editable effect still needs an accepted outcome, including when type fitting failed |
| `protected-japanese-modified` | protected Japanese lettering on an English-source page was treated as editable or its pixels changed |
| `artwork-changed` | pixels changed outside authorized masks |
| `dropped-source-text` | a dropped region contains source lettering without a valid exclusion or a proven duplicate |

Use `drop: yes` when the crop confirms a false detection. For each finding,
follow the recovery action in `SKILL.md` and rerun strict QA.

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

`box:` is `x y w h` in the page's own pixels. Divide coordinates taken from
a scaled overview by the factor in the worksheet header. Add `polarity: dark`
for white lettering on black and rerun `mask` after merging.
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

The region ends as `kept` and retains its original pixels. Use `drop: yes`
for false detections or a verified duplicate, and document the reason for
dropping any region that contains real source lettering.

## Matching lettering that was drawn

The local Persian fitter uses worksheet styles such as `bold`, `outline`,
and `shadow`. It can detect the slant of some effects and accepts an explicit
`extra.angle` in degrees. Use `extra.outline_px` and `extra.outline_alpha`
when the source outline calls for an exact radius and opacity. Inspect the
result against the source.

For an effect whose drawn form matters, use `fullpage-prompt` and a reviewed
external page, then `typeset --external-dir`. The full-page request carries the
source, Persian, and geometry; the compositor limits the accepted edit to the
approved area. Inspect joins, line direction, stroke quality, and the repaired
artwork after composition. This workflow is described in
`artwork-preservation.md`.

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

