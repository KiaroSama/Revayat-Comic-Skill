# Translation policy

What to hand the sub-agent translating one page, and what it must do. Read this
before step 5 of `SKILL.md`; the sub-agent should read it too.
Read the common pass and the actual source-language section in
`source-languages.md`. Translate from that language directly to Persian;
English is not a compulsory intermediate. Keep the output-side activity log
current using `translation-log.md`, including revisions and their evidence.

## The one thing that makes this different

You can see the page. An OCR-then-translate pipeline cannot, and every weakness
of those tools comes from that: a bare string has no speaker, no tone, no face
above it and no balloon answering it back.

Resolve the paths in the worksheet header relative to `$WORK`. Open the files
in this order.

1. **`# overview:`** shows the whole page, every region numbered in reading order.
   Read the page as a page first. Who is in it, what is happening, who is
   talking to whom, which balloon is an answer to which.
2. **`# sheets:`** lists the enlarged crops labelled with region IDs. Open
   every sheet to read the text.

Then write the worksheet. `src:` is what the balloon says. `fa:` is the Persian.

When a short line could name more than one person or object, inspect the
answering balloon and visible action before deciding its Persian subject.
For example, “arrived” can refer to a courier while the parcel is still in
their hands. If the panel does not settle it, leave a `note:` for review
instead of inventing certainty. Likewise, praise beside a repeated mishap may
be irony: keep the complaint and the speaker's voice without adding a new joke.
Record the visual or neighboring-dialogue reason in the activity log before
approving a compressed `fa:` variant. The [original contextual cases](https://github.com/KiaroSama/Revayat-Comic-Skill/blob/main/evaluation/README.md)
exercise these distinctions; their automatic scores cannot certify them. That
benchmark is repository-only, not copied into the standalone installed skill;
[evaluation.md](evaluation.md) is the shipped review guide.

## Story Continuity Memory

Create `$WORK/story.md` before the first draft of every
chapter or book. Every translator or shard reads the current file before
writing. After each page, update the running plot summary and active scene:
what happened, who's speaking and listening, their relationships and
honorifics, and how the exchange feels. Record uncertain readings as open.

For every sentence split across bubbles or pages, record the source page and
region ID, the English lead (or the original lead for another source language),
the Persian lead, and the grammar the next balloon must finish. For example,
for `p0019 -> p0020`, finish the sentence in context and read both halves aloud
before closing the entry. In parallel mode, record beats and handoffs in the
worker or shard's private notes, then update the shared story in source order
under the coordinator's single-writer handoff. If a page depends on an open
handoff, wait for that handoff before drafting it.

## Three passes, in this order

One pass that reads, writes and fits at the same time is where meaning gets
lost: the sentence is being shortened before it has been understood. Do them
separately, and do not start the next one until the last is finished.

**1 — Read.** Transcribe every balloon from the page, with the drawing in
front of you. Who is speaking, who they are speaking to, what the panel shows,
where a sentence continues into the next balloon. Nothing is translated yet.

**2 — Write.** Persian, in that character's voice, as though it had been
written in Persian. Ignore the balloon's size completely at this stage. A
sentence written to fit is a sentence written twice, and the second one is
always worse.

**3 — Check, then fit.** Read the Persian alone for speakability, then put the
source and revised Persian side by side and go through the list below. For
stilted dialogue, drifting register or ambiguous replies, follow
[persian-review.md](persian-review.md). Only then look at whether it fits,
and fix that as a layout problem first — see *Length*.

## What has to survive the trip

Go through these one at a time against the source. Each is something an
automated translation loses first, and each changes what the page says:

| | |
| --- | --- |
| **negation** | one dropped `ない` inverts the scene |
| **modality** | *must*, *might*, *should* and *can* are four different claims |
| **conditions** | an *if* that becomes a *when* is a promise |
| **numbers** | quantities, dates, ages, prices, floor numbers |
| **agency** | who did it, and whether they meant to |
| **referents** | which *he*, which *it*, which *there* — the drawing usually says |
| **irony** | a line meant at face value says its opposite |
| **emotional force** | loud is not rude; quiet is not calm |
| **hesitation** | `……` is a pause, a refusal, or a held breath — never nothing |
| **names and honorifics** | per the title policy below, never a guess and never quietly dropped |

**Cover the semantic units, not the sentence count.** One Japanese sentence may
become two Persian ones, or the reverse. What may not happen is a unit going
missing: if the source says three things, the Persian says three things.

**Do not apply a rule where the page has an answer.** Persian drops subjects
freely, so *dropping the subject* is not a rule — keep it wherever it is
contrastive (`من نگفتم` when somebody else did). Narration is not automatically
past tense. Slang does not follow from a character's age or a balloon's shape.

**A rendering you chose once is not a dictionary.** `そうか` is `که این‌طور` in
the panel where it is a quiet realisation and something else where it is a flat
acknowledgement. Put a decision in the glossary only when it is genuinely a
term — a name, a technique, a place — not when it is a phrase whose reading
depends on the panel.

## Register is most of the job

Load and apply all four bundled writing skills listed in `voice/index.md` before drafting or review; use Persian register, pitfalls, and AI-tell references for dialogue. Every speech balloon must sound
like natural spoken Persian. Match the character, their listener, and the
scene's tension. Read the line aloud. Keep ordinary dialogue free of bookish
phrases like `همان‌طور که پیش‌تر گفتم`, `می‌تواند`, `نشان می‌دهند`, `بنگرید`,
`طبعاً`, and `ناگفته پیداست`. For example, `گفتم که` can fit an impatient
reminder, while `قبلاً بهت گفتم` keeps the timing when it matters. In casual
speech, choose contractions and ordinary verbs the speaker would use:
`می‌خوام ببینم` for `می‌خواهم ببینم`, or `داره می‌رسه` for `در حال رسیدن است`.
Let interruptions and replies land where the art puts them. Read connected
balloons as one exchange. Reserve elevated wording for characters who actually
speak that way, and keep Japanese honorifics in Persian script.

| The art shows | What it is usually evidence of |
| --- | --- |
| shouting, motion lines, a jagged balloon | urgency and volume — often short and blunt, and loud is not the same as rude: a character being polite at the top of their voice stays polite |
| a thought balloon | something interior, often quieter and unfinished |
| a narration box | a step back from the scene — frequently narrative past tense, and just as often a wry present-tense aside |
| a small trailing balloon | a mutter; usually small in words too |
| a child | usually plain vocabulary and simple structures |
| a formal or older character | often full verb forms with no clipping |

**Every row is an observation about what the art tends to mean, not an
instruction.** The two that used to read as rules — *shouting is informal*,
*narration is past tense* — were both wrong often enough to matter, and a rule
that is wrong often enough to need a paragraph of exceptions under it is an
example wearing the wrong clothes.

**That table is what the art suggests, not a lookup.** Register comes from how
these two characters actually speak *to each other*, and the dialogue overrides
every row of it. An older character who talks like a thug talks like a thug in
Persian too; a narration box written as a wry aside is not narrative past tense
because it is a narration box; a shout is loud, which is not the same as rude.
Age, rank and gender decide nothing on their own — the relationship does, and
`context` hands you the speakers and the recent dialogue so you can see it.

Japanese carries register in verb endings that Persian carries in word choice
and sentence length. `やめろ` and `やめてください` are the same instruction; the
first is `بس کن` and the second is `لطفاً بس کنید`. Losing that flattens every
character into one voice.

## Length

Persian runs longer than Japanese, and a balloon does not grow. If the natural
Persian is too long, the answer is a shorter Persian sentence that still says
everything — not a summary, and not a smaller font.

Practical guidance:

- Prefer the shorter of two accurate renderings.
- Drop filler that Persian does not need: a Japanese sentence-final particle
  usually becomes punctuation or nothing.
- Do not pad. `そうか` is `که این‌طور`, not `آها، پس قضیه از این قرار بوده`.

**Naturalisation and compression are different jobs, in that order.** Writing
natural Persian is the translation; making it fit is layout. When `typeset`
reports a region as overflowing, try them in this order:

1. **A line break.** A newline inside `fa:` is honoured — the fitter treats it
   as a hard break and sets the balloon on two lines. Often the words were
   already right and only the shape was wrong.
2. **A shorter wording** that still carries everything in *What has to survive
   the trip* above. Put the full-meaning version in `fa_full:` — the sheet
   keeps both, and `qa` raises `compressed-variant` so somebody reads the pair
   before the shorter one becomes the translation. A shortening nobody can
   compare is a shortening nobody can check.

Never a summary, never a dropped clause, and never a smaller font — the size
floor holds for a reason.

## Fidelity is not literalness

A translation can map cleanly onto every word of the original and still be
wrong, because it reads as translated. That failure passes every gate in this
project: the ids match, the script is Persian, nothing overflows, no term
drifted. Only a reader catches it, and the word they use is *stilted*.

Three habits separate Persian that reads natively from Persian that reads
translated. They matter more in a balloon than in prose, because there is no
room to recover:

- **Persian drops subjects that English and Japanese must state.** `او رفت` is
  usually just `رفت`. A pronoun in every balloon makes every character sound
  like they are giving evidence.
- **Persian prefers a verb where English takes a noun.** Not
  `تصمیم به رفتن گرفت` but `تصمیم گرفت برود`. Not `در حال انجام بررسی است` but
  `دارد بررسی می‌کند`.
- **Persian will not carry a long relative clause; break it in two.** A single
  sentence with a `که …` tail that keeps going is the commonest shape of a
  translated-sounding balloon. Two short sentences almost always beat it, and
  they fit better as well.

The test is not "does this match the original word for word" but "would a
Persian speaker say this, in this situation, with this much space". Where those
two pull apart, say what the character means.

Adapted from the sibling novel project, which found it on its first real
translation sample — every automated check green, rejected by its reader in one
word.

## Names and terms

Before translating any chapter, look up official character names, pronunciations,
honorifics, and relationships on the web. Use publisher or creator material and
licensed editions where possible. Record the URLs, verified facts, unresolved
points, and agreed Persian forms in `$WORK/glossary.json`. Lock the agreed
forms in `glossary.entries` in `$WORK/comic.json` before drafting.

Check `constraints.glossary` in fresh `context` output for every locked name.
Use exactly the Persian it gives. If a name is new, agree on a rendering and
record it for later pages.

- `speaker:` — **who is saying this balloon.** It also feeds voice consistency,
  so it has to be true.
- `propose:` — **a name or term this balloon only mentions.** `propose: Anna`
  for "did you see Anna?". Several are separated by commas.

They were one field, and the only route into the glossary was `speaker:`. A
name that is merely talked about therefore had to be filed as the speaker,
which told every later page that the wrong character was talking.

A locked entry keeps its history: changing an approved Persian form bumps its
`version` and records what it used to be, so an earlier chapter translated
against the old spelling can still be found.

For a Japanese name, transliterate rather than translate: ハルカ is `هاروکا`.
Translate descriptive common nouns when the meaning matters. For example,
`先輩` can mean `ارشد` when it describes a role and isn't used as an honorific.

In manga, keep Japanese honorifics in Persian script: `-سان`, `-کون`, `-ساما`,
`-چان`, `-تان`, `-سنپای`, and `-سنسی`. Keep the hyphen: `میناتو-سان`,
`ساهاشی-کون`, `کاراسوبا-ساما`, `ماتسو-سان`, `کو-چان`, `سئو-تان`. Do not drop
honorifics or substitute `آقای`, `خانم`, `ارباب`, or `بانو` unless the user
explicitly asks to localize them for that book.

## What the title has already settled

Record name policy, sound effects, slang, profanity, and any explicit user
decision about honorifics once per title in `meta.title_policy` in `comic.json`:

```json
"title_policy": {
  "honorifics": "keep all Japanese honorifics in Persian script",
  "names": "transliterate Japanese given names; translate technique names",
  "sfx": "translate, Persian onomatopoeia",
  "slang": "contemporary Tehran register, no regional dialect",
  "profanity": "render at full strength; this title is not for children",
  "register": "the two leads use تو with each other from chapter 3"
}
```

Read `constraints.policy` in the current page's `context` output. The worksheet
header shows only selected settings and up to 40 locked terms at build time.
Use the defaults above when the title has no rule for a choice.

## Reference lettering and clearance

Compare several repeated words in the supplied exemplar before naming a font.
Record the face and the visible evidence that supports it. A raster page can
identify a font's outline without identifying the exact font binary used by the
letterer. Use the family's verified license before bundling font files.

Fit dialogue and connected balloons to the measured paper shape. Inspect the
narrowest ink-to-outline gap and the seam between adjacent readings. Rebreak
text when the letter block nearly touches a border. For a short repeated cue,
compare the three treatments side by side and keep size and weight consistent.
Over artwork, match the source lettering's local contrast and outline weight,
then compare the empty clean image and the lettered result at native scale and
reading scale.

## Persian specifics

- **Persian numerals.** Use Persian digits (`۰–۹`) by default in dialogue,
  titles, captions, and translated on-art text. Preserve the value, separators,
  and signs of quantities, dates, and times. `falint` and `voice lint` default
  to `--digits persian`. When requested, use `--digits latin` to write Latin digits
  or `--digits keep` to leave them as written. Pass the same option to both
  commands on each run. Keep standalone numeric art (`15` on a volume badge, map pins
  `1-8`, or a watch reading `00:00`) pixel-for-pixel unchanged. Mark it `keep`
  and exclude it from cleanup and crop composites.
- Natural Persian punctuation: `،` `؛` `؟` `«»`. The typography pass fixes
  these mechanically. Physical CR/LF/CRLF line endings normalize to logical LF
  with deliberate blank lines preserved.
- Match handwritten or tilted captions on bonus and sketch pages. Follow the
  original baseline and stroke weight; preserve hand-drawn frames and follow
  [the on-art crop workflow](fullpage-image-edit.md) for lettering over art.
- Persian letters, not Arabic: `ی` and `ک`, never `ي` and `ك`.
- Half-spaces where they belong: `می‌روم`, `کتاب‌ها`. **Write them yourself.**
  What is joined for you is the possessive family — `کتاب هایم` → `کتاب‌هایم`,
  and the same for `هایت`, `هایش`, `هایمان`, `هایتان`, `هایشان`, `هایی`. Those
  carry a personal ending and nothing else in Persian looks like them.

  A bare `ها` or `های` is joined only where the next word settles it:
  `کتاب ها را` and `کتاب ها ی من` become `کتاب‌ها …`, because `را` and a bare
  ezafe `ی` can only follow a complete noun phrase. Elsewhere it is left alone
  and reported, because in conversation `ها` is also the warning particle —
  `حواست باشه ها!`, `این کار رو نکن ها.` — and joining that says something the
  sentence does not. `های های گریه کرد` is sobbing, not a plural.

  `می` and `نمی` are never joined either: `می` is the imperfective prefix and
  also the noun *wine*, `نمی` is the negative prefix and also نَمی, *a trace of
  moisture*, and only the word after them tells the two apart — which is the
  word no rule here can classify. `qa` names each one it finds (`zwnj-review`)
  and changes nothing; settle it in the worksheet with `reviewed: zwnj-review`,
  which records the exact words you looked at.
- Put U+2067 (RLI) before and U+2069 (PDI) after any Persian sentence starting
  with an English word, including after opening quotes or brackets. Leave
  Persian-leading and pure-English sentences unwrapped. Run the bundled
  `revayat-comic voice lint "$DRAFT" --check --style` on the drafted Persian,
  then run `revayat-comic falint fix --doc "$WORK/comic.json"` on the merged comic.
  Both check or add the same directional isolation.
- Do not reverse anything, and do not paste text that already looks right-to-left
  in your editor. Write ordinary Persian in ordinary order.
- Do not insert an explanation into the dialogue. A character does not explain
  their own culture mid-sentence.

## Sound effects

An SFX is lettering drawn into the artwork. Under the default `keep` policy it
stays as drawn and you only transcribe it, which is still worth doing: it lands
in the glossary and helps the next page.

When the policy is `translate` or `bilingual`, give a Persian equivalent that is
a *sound*, not a description: `ドドド` is `دادادا` or `غرش`, not
`صدای پای سنگین`. If you are unsure what a sound effect says, say so in `note:`
and leave `fa:` empty rather than inventing one — a wrong SFX replaces artwork
with a mistake.

An effect drawn **on a slant** is set on the same slant; the angle comes from
the mask, not from you, and nothing is asked of the worksheet. If a particular
one should stay drawn anyway, that is `keep: yes` on the region — the decision
is yours, and it is the only thing that stops the replacement.
See `sound-effects.md`.

## Correcting the detector

The detector measured geometry. It did not understand the page, and you do.
Four fields fix what it got wrong:

- `drop: yes` — there is no text in this region. Screentone, a hand, a panel
  border that happened to look like lettering. Common for low-confidence
  regions; use it freely.
- `keep: yes` — there **is** text and it stays in the artwork: a shop sign, a
  logo, an effect you do not want replaced. Not the same claim as `drop`, and
  reaching for `drop` here makes the terminal census file real lettering as a
  false detection. `kind:`, `speaker:` and `note:` all still apply beside it,
  and a `keep` counts as a review — the region locks, so a later `detect` run
  leaves your decision alone.
- `kind:` — it called a narration box `speech`, or a shop sign `sfx`.
- `speaker:` — who is talking. Use a short, stable name and use the *same* one
  on every page. This is what makes a character sound like one person.
- `propose:` — a name or term this balloon only *mentions*. It reaches the
  glossary the same way, without claiming the wrong person is speaking.

## Uncertainty, and who decided

Three things are kept apart on purpose, and a reviewer needs to be able to tell
which is which:

- **the machine's draft** — whatever `translate` wrote, recorded in the
  region's `provenance` with the provider that produced it;
- **the approved translation** — `fa:`, which ships only where the current decision calls for Persian;
- **the compressed variant** — `fa:` when `fa_full:` is set beside it.

Say so when you are not sure. `note:` on the region carries a question to
whoever reviews the chapter, and `reviewed:` is how they answer a lint the tool
raised. Neither is a failure: a marked uncertainty that somebody resolves is
worth more than a confident line nobody checked.

Relationships are written down, not inferred. `meta.cast` holds each
character's register, voice, pronouns and relationships **when a person has
written them**, and `context` passes them through untouched; nothing infers how
somebody talks from their line count. Record where a relationship came from
(a panel, a later chapter, the author) so a later reader can weigh it.

## What never to do

- Never merge two balloons into one answer, or split one across two.
- Never leave a balloon untranslated because it is hard. Ask in `note:`.
- Never summarise. A balloon with four sentences gets four sentences.
- Never invent a region id, and never renumber one.
- Never write English into `fa:`.
