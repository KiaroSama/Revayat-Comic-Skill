# Read and translate the chapter

Resolve `references/` paths from the [skill directory](../SKILL.md). Keep the same `WORK` and `OUTPUT` throughout the chapter.

## Step 5: Read the page and translate it

**This is the step that makes the result good, and it is yours, not a
script's.** For each `$WORK/worksheets/pNNNN.txt`, write
`$WORK/worksheets/pNNNN.done.txt`.

**One page at a time, merged before the next one starts.** This is the default
and it is the only order that keeps the guarantee below true.
Read `references/voice/index.md` and all four required writing guides before drafting or
reviewing prose. Use their references on register, idioms and orthography.
Write every speech balloon in natural spoken Persian. Match the character's
voice, their listener, and the scene's tension. Use contractions and colloquial
verbs the speaker would say, such as `می‌خوام` or `گفتم که`, and let connected
balloons follow the same spoken rhythm. Reserve elevated wording for characters
who actually speak that way. Read the exchange aloud against the source. For stilted
Persian or ambiguous replies, follow `references/persian-review.md`.

Keep Japanese honorifics in Persian script. Retain the hyphen in `-سان`,
`-چان`, `-تان`, and `-ساما`, as in `میناتو-سان`, so tall, narrow balloons
can wrap after the hyphen instead of shrinking the whole word. Only `-کون`
takes a ZWNJ in place of the hyphen (`ساهاشی‌کون`); keep it on the same line
as the name. Keep `-سنپای` and `-سنسی` in Persian script too. Do not drop
honorifics or replace them with `آقای`, `خانم`, `ارباب`, or `بانو` unless the
user explicitly asks to localize them for that book. Follow the other naming
rules in `references/translation-policy.md`.

Before translating any chapter, look up official character names, pronunciations,
honorifics, and relationships on the web. Check publisher or creator material and
licensed editions. Record source URLs, verified facts, unresolved points, and
agreed Persian forms in `$WORK/glossary.json`. Apply the agreed forms to the
locked `glossary.entries` in `comic.json` before giving worksheets to readers.

A page's context is the pages before it — the dialogue they settled, the register
each character was given, the names that were locked. On a fresh chapter none of
that exists in `comic.json` until a merge puts it there, so a page translated
before its predecessor is merged gets an *empty* context and produces exactly the
drift the context was added to prevent.

```
page 1  →  merge  →  glossary scan / lock  →  build page 2 context
page 2  →  merge  →  glossary scan / lock  →  build page 3 context
...
```

When you translate page N, pages 1…N−1 must already be in `comic.json`.
The context command reads that document and selects recent lines for page N.

After each page, run `worksheet merge` (Step 6) with `--pages` and the ID you just completed, then run `glossary scan` (Step 7). A merge without `--pages` expects replies for the whole chapter.

<details>
<summary>Optional parallel mode and its context boundary</summary>

Pages translated together cannot see each other — they all read the same
pre-merge snapshot. So a batch of four is four pages of lost continuity between
themselves, and the more a chapter introduces (a new character, a place, a term
of address) the more that shows.

With the user's explicit opt-in, follow `references/parallel-workflow.md`:
workers read `story.md`, draft independent assignments, and cross-review
completed drafts in separate files. Each worker prepares a page-keyed story
update. The coordinator gives each worker a turn to update `story.md`, resolves
terms and voices, and merges in source order. Workers never write the shared
story file, canonical worksheets, glossary, or stage state concurrently.
Dependent pages remain ordered. Rebuild context after acceptance and re-review
pending work affected by changes. When independence is absent, parallel reading
preparation/review can help while translation remains sequential.

</details>

### Batch work on independent page ranges

Use shards only when page ranges can proceed independently. Finish the chapter
prep and verify and lock the cast glossary before splitting it. Give one agent
exclusive ownership of each shard, with any scene context it needs. Keep pages
ordered inside each shard. Before drafting, each shard reads the current canonical
`$WORK/story.md` and keeps its page beats in `story.md` in its own shard directory.
After the shard review, update the canonical file one shard at a time in source
order and resolve open handoffs before translating a dependent range. Dependent
ranges use the sequential workflow above.

```bash
revayat-comic batch plan --doc "$WORK/comic.json" --shards 3 --out "$BATCH"
revayat-comic batch status --batch "$BATCH"
revayat-comic batch merge --doc "$WORK/comic.json" --batch "$BATCH"
```

Read `batch-manifest.json` for each shard's `workdir`, relative to `$BATCH`, and its page range. Agents edit and merge worksheets only in their own shard. Keep the original chapter unchanged and wait for all writers to finish before running `batch merge`. Then run chapter-wide QA and review every final page in reading order.

The plan records a frozen digest of the chapter, shared glossary/policy and
chapter assets. A merge refuses changed canonical files or changed shared
worker decisions before writing anything; it never silently drops a worker's
glossary edit. Only an exact repeat of the already merged result is accepted.
If the snapshot is missing (an older plan) or inputs changed, retain all worker
drafts, reconcile the changed terms/decisions with the coordinator, create a
fresh plan and reapply the reviewed drafts against that plan. Do not edit the
snapshot digest to force a stale merge. New terminology discovered in a shard
is a coordinator decision before a replacement plan is issued.

**Lock what you already know before page 1.** If this is chapter 12 of a series
you have already translated, copy the locked `glossary.entries` from the previous
chapter's `comic.json` into this one and run `glossary scan` *before* translating
anything. Names decided in chapter 3 should constrain page 1 of chapter 12, not
be rediscovered.

**First, build the page's chapter context.** A sub-agent that sees only its own
page translates it correctly and inconsistently: a character who was `شما` on
page 4 becomes `تو` on page 5, and a settled term drifts. This is bounded,
deterministic and cheap:

```bash
revayat-comic context --doc "$WORK/comic.json" --page pNNNN
```

Use `constraints.glossary` for all locked translations and `constraints.policy`
for the chapter rules. Each worksheet shows the first 40 locked entries as of
the build. The optional `aliases` and `forms` in a comment correspond to
`source_aliases` and `forms` in context. Check current context after an edit.
Keep the approved spelling when a name appears in the bubble. Use the speaker
field to choose the voice. See [glossary decisions](lettering-workflow.md).

`context.translation_memory` lists up to 24 recent translated lines in reading
order, oldest first, within the character budget. If `budget.truncated` is true,
check `$WORK/story.md` and the earlier pages for continuations. The result also
includes speakers, the first eight non-dropped regions of the next page and
available scene or style notes. Worksheets, memory and previews follow
`reading_order`. Ties keep their original order.
Give the assigned worker the JSON as returned. Leave unknown details open.

It reads `comic.json`, so it only knows what has been **merged**. Build it
immediately before translating that page, after the previous page's merge —
building it earlier gets you a snapshot missing exactly the pages it was supposed
to carry.

**This is enforced, not just advised.** If an earlier page has a `.done.txt`
that has not been merged, `context` refuses and tells you to merge first.
Use `--allow-unmerged` only for a deliberate exception. Record any pending
pages in the activity log. The command still reads only merged content.

**Use this reading brief yourself in sequential mode. For an opted-in worker,
replace its output path with the assigned private draft path and include the
assignment/snapshot contract from `references/parallel-workflow.md`:**

> Read `$WORK/worksheets/pNNNN.txt` and write `$WORK/worksheets/pNNNN.done.txt`.
>
> **Open the overview and every crop sheet named in the worksheet with `Read` before writing.** The overview shows the whole page in reading order. Use it to identify the speakers and connect replies. The sheets show enlarged crops labelled with their region IDs.
>
> Before drafting, read `$WORK/story.md` and check the open continuations.
> After finishing the page, update it with the confirmed story beats and the
> continuation status. Use an assigned private update if working in parallel.
> Read `$SKILL_DIR/references/translation-policy.md` first and follow it.
> Read the common pass and matching section in `references/source-languages.md`.
> For sound effects, use `references/sfx-glossary.md`. Verify unfamiliar readings
> against the scene and record recurring choices in `$WORK/glossary.json`.
> Translate directly into Persian; retain the book's established voices and
> glossary. Report reading/revision events to the coordinator for the mandatory
> output-side activity log described in `references/translation-log.md`.
>
> The chapter context below is bounded and already filtered. Everything under
> `constraints` is settled — use the locked glossary terms exactly as written.
> Everything under `context` is there to keep you consistent with the pages
> before this one: match the register the same characters were given, and keep
> a sentence that continues from the previous page reading as one sentence.
>
> ```json
> <paste the context package here>
> ```
>
> Output format — this is mechanical, get it exactly right:
> - Preserve the `# fingerprint:`, `# content-fingerprint:` and `# scheme:` headers from the worksheet. They bind geometry and current editable content; never edit a stamp to force an old reply through.
> - Copy each `@@ <id> …` line **unchanged**, in the same order.
> - Under it, `src:` is what the balloon says in the original, and `fa:` is the
>   Persian.
> - A field continues on the following lines until the next field or the next
>   `@@`. Output nothing else: no preamble, no commentary, no summary.
> - Prefix literal backslashes and protocol-looking value lines (`# `, `fa:`,
>   `@@`) with a backslash, including the first value line. A lone backslash
>   preserves an explicit blank paragraph; ordinary blank lines between blocks
>   are formatting. Generated commentary always begins `# ` on every line.
>
> Rules:
> - Use the Persian forms in `constraints.glossary` exactly. Check the worksheet
>   header against those locks before writing.
> - Translate what the character is *saying*, in the register they are saying it
>   in. A shout is short and blunt; a thought is quieter. Match the art.
> - Persian runs longer than Japanese. Keep balloons tight — this is dialogue in
>   a small space, not prose.
> - Never summarise, never skip a balloon, never merge two.
> - If a crop shows the detector was wrong, correct it:
>   - `drop: yes` when there is no text there at all
>   - `keep: yes` when there **is** text and it should stay in the artwork — a
>     background shop sign, a logo, an effect you do not want replaced. Do not
>     reach for `drop` here: it means "no text", and using it makes the terminal
>     census count real lettering as a false detection. `kind:`, `speaker:` and
>     `note:` still apply beside it, and a `keep` counts as a review: it locks
>     the region, so a later `detect` run leaves the decision alone.
>   - `erase: yes` when the ink should be **removed with nothing put back** — a
>     watermark, a site stamp, a scan credit. `drop` would claim there is no ink
>     there and leave it printed; `keep` leaves it on purpose. Only for marks
>     the user has the right to remove: `references/watermarks.md`.
>   - `kind: sfx` / `sign` / `narration` / `thought` when it is misclassified
>   - `style: bold` / `italic` / `bold-italic` / `outline` / `no-outline` / `shadow` / `shout`
>     (comma-separated combinations such as `bold,outline` are supported) to match
>     shouts, inner thoughts, titles, or SFX over artwork. The skill ships
>     official SIL OFL-1.1 **Vazir** fonts (`assets/fonts/Vazir-{Regular,Medium,Bold}.ttf`)
>     and selects them by default.
>   - `speaker: <short stable name>` — the same name every time, on every page
>   - `fa_full: <the full-meaning Persian>` — when `fa:` above is a
>     shortened variant that had to fit the balloon. Both are kept, and
>     `qa` raises `compressed-variant` so somebody reads the pair.
>   - `reviewed: <lint code>` — a lint you have looked at and settled, so
>     the gate stops asking. `reviewed: zwnj-review` on a line where `می`
>     is wine and not the verb prefix. It records **which words** you
>     settled, so a later edit that introduces a different ambiguity is
>     still raised rather than covered by the old decision.
>     Merged and rebuilt lint and compression approvals carry `code@<fingerprint>` as
>     prior evidence, not a fresh decision. Changed source/revision or displayed
>     wording reopens lint review. Compare the edited pair before replacing a
>     stamp with its bare code to explicitly approve it again. Compression also
>     binds the full rendering and layout; old decisions remain in history.
>     Omitting `src` retains a known source. Keep the original reading visible when reviewing protected artwork.
>   - `propose: <name>, <name>` — a name or term this balloon *mentions*
>     but does not say. It reaches the glossary without claiming somebody
>     else is talking.
>   - `note: <anything a person should read>` — the one field that may
>     appear more than once in a block. A rebuilt worksheet prints every
>     note the region carries, and the merge takes the sheet as the whole
>     truth: a note you edit is edited, a note you delete is deleted.
>     Lines beginning `# ` are what the pipeline itself recorded — that
>     `clean` refused a patch, that an effect was left as drawn — and they
>     are read back as comments, never as your answer.
> - **Check every crop for two balloons in one box.** This is the commonest way
>   the page loses text, it happens several times a volume, and the detector
>   cannot see it — four different measurements were tried and none separates a
>   touching pair from one balloon with a tail. **You can see it instantly**: the
>   crop shows two outlines and two blocks of text. When it does, `drop: yes` the
>   region and add each balloon back with its own `box:`.
> - **If the overview shows text with no region on it, add one.** Free lettering
>   is the weak case, and a whole panel is occasionally taken for a balloon and
>   swallows what is drawn inside it — so a full worksheet is not the same as a
>   full page. Translate chapter titles, map/diagram callouts, and standalone
>   English SFX glosses (as `kind: sign` with `style: bold,outline` or `italic`
>   where appropriate) while leaving drawn Japanese kana SFX art intact unless
>   requested.
>
>   ```
>   @@ +bump sfx horizontal
>   box: 742 436 58 24
>   src: BUMP
>   fa: تلپ
>   ```
>
>   `box:` is `x y w h` in the page's own pixels. The overview image is drawn at
>   most 1600 pixels on its longest side, so on a longer page a box measured on
>   it is NOT in the page's pixels — the worksheet header prints the factor to
>   divide by whenever that applies. Add `polarity: dark` for white lettering on
>   black. Merging allocates the real region id.

Check what is left at any time:

```bash
revayat-comic worksheet status --doc "$WORK/comic.json"
```
