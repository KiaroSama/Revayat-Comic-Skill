---
name: persian-writing
description: "Write, edit, translate, and review natural Persian (Farsi) for Iranian readers. Covers register, orthography, cleanup, RTL layout, pagination, and fonts across dialogue, academic and marketing prose, Word, PDF, PowerPoint, HTML, Excel, images, email, and social posts."
metadata: { version: "1.4.0" }
license: MIT
compatibility: "Works in agents that read Markdown skills. Revayat includes these written guides and uses its native CLI for comic lint, typesetting, and PDF verification. Generic document examples require the toolchain named in each reference."
---

# Persian Writing & RTL Documents

Revayat adapts the written guidance from [Persian Writing 1.4.0](https://github.com/ali2000hos/persian-writing/tree/75fcdf313fab65d6d205500ca50f9cb52db25783) under its [MIT license](LICENSE). For comics, follow the [Revayat workflow](../../../SKILL.md), including its glossary, ASCII digits and native verification. The original Python utilities, extra fonts and chat-only entry point are available in the upstream project.

Two failure modes make Persian output look machine-made, and they are independent:

1. **The prose sounds like AI.** Technically correct, but stiff, کتابی, inflated —
   no Iranian would write it that way.
2. **The layout betrays the text.** Persian rendered left-aligned, Arabic ي/ك glyphs,
   Latin digits breaking RTL flow, headings orphaned at page bottoms, fonts falling
   back to DejaVu.

Fixing one without the other still produces something a native reader screenshots
and laughs at. This skill fixes both. Work through the two checklists below, and
read the reference file for your output format before generating anything.

## Step 0: Route by task

| Task | Read |
|---|---|
| Any Persian prose (always) | `references/writing-style.md` |
| Mechanical correctness (always) | `references/orthography.md` |
| Academic: paper, thesis, report, مقاله/پایان‌نامه | `references/academic.md` |
| Educational/technical content, docs, product pages, how-to | `references/content-structures.md` |
| Telegram, Instagram, captions, carousels, reels, stories | `references/social-channels.md` |
| SEO content, blog for search, landing/ad copy, کپشن فروش | `references/seo-copywriting.md` |
| Cleanup/normalize/spell-check existing text (ویرایش، پاکسازی) | [Editorial rules](references/cleanup/paknevis-rules.md) and [cleanup workflows](references/cleanup/usage-patterns.md) |
| Choosing/embedding fonts | `references/fonts.md` |
| Word/.docx or docx→PDF | `references/docx-pdf.md` |
| PowerPoint/.pptx | `references/pptx.md` |
| HTML, email templates, HTML→PDF | `references/html-css.md` |
| Images/posters (PIL), new PDFs (reportlab), Excel | `references/format-skills-fa.md` |

**Visual neutrality — read before copying any code example.** This skill styles
NOTHING. It governs direction, spacing, fonts-for-shaping and text — never
colors, accent bars, card backgrounds, or a house look. Every hex, border, and
fill in the code examples is a stand-in written in plain grey/black; they exist
to show WHERE a property goes, not what value to use. Default output is black
text on default background, no accent color. Take colors and visual form ONLY
from: the user's explicit request, an attached brand/theme skill, or an input
template being matched. Absent those, do not invent a palette and do not carry
one over from example to example — unstyled is the correct default, and a
surprise purple heading is a bug.

This skill composes with the general docx/pptx/pdf skills: those handle file
mechanics; this one overrides and extends them for Persian. When both disagree
about RTL behavior, this skill wins — its rules come from debugging real Persian
documents. If another active skill or the user specifies particular fonts or
colors, those win on aesthetics; this skill still governs RTL mechanics and
orthography. This skill itself is brand-neutral: colors in the code examples are
placeholders. Vazir is the bundled default font.

## Writing: the five-second summary

Full guide in `references/writing-style.md`. The core moves:

1. **Detect register before writing a word — a register error is the costliest
   mistake this skill can make.** Follow the 6-step detection procedure in
   writing-style.md Part 1. The core rules: classify the DELIVERABLE, not the
   tone the user typed in (a casual «یه پروپوزال بنویس» still needs a formal
   proposal); when the text goes to a third party and signals conflict, ask
   ONE short question instead of guessing; no signal at all → formal-but-human.
   - Proposal, invoice, report, official email, website copy → **formal-but-human**:
     full written forms (می‌شود نه میشه), شما, zero slang — but است نه می‌باشد,
     short sentences, concrete claims. Human ≠ خودمونی: proposals/contracts keep
     formal vocabulary (no «جور است»-style idioms); warmth comes from clarity,
     numbers, and one warm closing line (writing-style.md, "warmth trap").
   - نامه اداری → formal + letter conventions (honorifics, «با سلام و احترام؛»
     — writing-style.md).
   - Instagram/Telegram, chat, friendly email → **colloquial written Persian**
     (محاوره‌نویسی): میشه، می‌خوام، رو، particles like دیگه/که/مگه.
   - Blog, newsletter → between: written forms, warm direct voice.
   - Paper, thesis, university report → **academic** (نگارش علمی): measured,
     hedged, passive acceptable, zero تعارف — read `references/academic.md`.
   - SEO/sales copy → register per artifact as above, plus `references/seo-copywriting.md`.
2. **Ban the bureaucratic tells:** می‌باشد، لازم به ذکر است، در راستای،
   از اهمیت ویژه‌ای برخوردار است، نقش بسزایی ایفا می‌کند.
3. **Ban the AI tells:** em dashes (—), rule-of-three triads (سریع، آسان و مطمئن),
   نه تنها ... بلکه, tacked-on «که نشان‌دهنده‌ی ... است», vague «کارشناسان معتقدند»,
   generic «در دنیای امروز» openers, «در نهایت می‌توان گفت» closers.
4. **Hold one point of view.** Explain facts impersonally, address the reader
   directly (the verb carries it — don't repeat «شما»), and use «ما» only for
   what the organization actually did or is responsible for. Sliding between
   the three inside one section is the most common flaw in Persian brand
   content — content-structures.md §1.
5. **Separate teaching from selling.** The explanation must be worth reading
   without buying anything: state the problem before the product, never hide
   the main answer, tie each feature to a checkable result, and never delete
   limitations or prerequisites — they are what make the rest believable.
6. **Claim only what the source supports.** Distinguish واقعیت / نظر /
   پیش‌بینی / ادعا; never invent a statistic, version, price, or quote to fill
   a section; surface contradictions instead of silently resolving them; ask
   one question rather than guessing (content-structures.md §3).
   When paraphrasing a paper (thesis chapters especially), change only wording
   and structure: add no inference or bridging link, keep every qualifier
   (حدود، عمدتاً، ممکن است، تا، حداقل، معنادار) and every number exactly as the
   source states it, and mark the researcher's own reasoning «این بخش در مقاله
   وجود ندارد» instead of folding it in (academic.md §5.5).
7. **The native test:** would an Iranian screenshot this as «متن هوش مصنوعی»?
   If yes, rewrite before delivering. Two properties cause most of it:
   *predictability* (the expected collocation every time — اهمیتِ ویژه، نقشِ
   بسزا) and *uniformity* (every sentence 15–20 words, every paragraph the same
   weight). Real specifics create real variation. Read aloud for flat rhythm and look for the stock phrases in [writing-style.md](references/writing-style.md).
   The goal is prose that is genuinely better, not prose tuned to a detector:
   AI detectors are unreliable and falsely flag second-language writers at very
   high rates, and this skill never helps disguise authorship (§3.6).
8. **Numbers, punctuation, spacing** follow the orthography and edition rules below.

## Orthography: non-negotiables

Full rules in `references/orthography.md`. These apply to every deliverable:

1. **ZWNJ (نیم‌فاصله, U+200C)** — می‌شود نه می شود؛ کتاب‌ها نه کتاب ها؛
   بزرگ‌تر، خانه‌ام، به‌عنوان. In code: `‌` or HTML `&zwnj;`.
2. **Persian characters only:** ی (U+06CC) not ي، ک (U+06A9) not ك.
3. **Persian digits** ۰۱۲۳۴۵۶۷۸۹ in standard Persian prose. Preserve digits in exact tokens such as URLs, emails, codes, hashtags, version numbers and Latin statistical notation. For comics, follow the ASCII digit rule in the [Revayat workflow](../../../SKILL.md).
4. **Persian punctuation:** ، ؛ ؟ and «گیومه» for quotes. No space before, one after.
4b. **هکسره** — never write the ezafe kasre as «ـه»: «کتابِ من»، not «کتابه من».
   The «ـه» ending is only the colloquial «است» («این کتابه» = این کتاب است).
   Test by substituting «است»; if the sentence breaks, you need a kasre.
   Iranians treat this error as a mark of carelessness — orthography.md §5.1.
5. **No em/en dashes** in Persian prose — use «،» or restructure.
6. **Never letter-space Persian** (it breaks letter joining), never fake bold/italic.
7. **Never start a Persian line with a Latin word.** Chat apps, GitHub, Telegram
   and most editors set each paragraph's direction from its FIRST letter, so
   «React یک کتابخانه است.» renders left-to-right — wrong alignment, the period
   on the wrong side, words scrambled. This covers every sentence, bullet,
   heading, table cell and caption. Lead with a Persian word instead:
   «کتابخانه‌ی React…»، «ابزار Docker…»، «دستور `npm install`…».
   For plain text, see [direction marks](references/orthography.md#9-mixed-persianenglish-text-direction-bidi).

For standard Persian prose, check a UTF-8 draft with the native linter. Leave exact tokens out of the checked copy:

```bash
revayat-comic voice lint text.md --check --style --digits persian
```

Apply accepted changes to the original prose in context. Use `--digits keep` when the draft already follows another numeral policy and check that policy by hand. A merged comic uses `revayat-comic falint check --doc comic.json --digits latin`. See the [cleanup reference](references/cleanup/usage-patterns.md) for exact-token and worksheet handling.

## Fonts

Revayat ships **Vazir** and **Estedad** in Regular, Medium and Bold under SIL OFL in [the comic font directory](../../../assets/fonts/). Vazir is the default. Choose Estedad when a distinct family helps readers distinguish a role. See the [font inventory and glyph check](references/fonts.md).

The native comic CLI loads its bundled faces itself. To convert a separate Word or PowerPoint file, make the chosen TTF available to the converter and check the exported result for fallback fonts.

## Documents: the rules that always apply

Format-specific recipes live in the reference files. The universal ones:

1. **RTL means START, not RIGHT.** In OOXML, with `bidirectional: true`,
   `AlignmentType.RIGHT` renders at the *visual left*. Always align `START`.
2. Every Persian run: `rightToLeft: true` + font with `hint: "cs"` (Complex Script).
3. Every section: `bidi: true`. Tables that must flow right-to-left:
   `visuallyRightToLeft: true`.
4. **Persian digits in numbered content** — a Latin "1." flips the paragraph LTR.
   Corollary for docx: never use the built-in `List Number`/`List Bullet` styles.
   Their markers live in `numbering.xml`, which has no bidi and renders Latin
   `1.` on the wrong side plus an OpenSymbol bullet that breaks font embedding.
   Write markers as ordinary runs («۱.  », «•  ») — docx-pdf.md §6.1.
5. **Fix the document defaults before adding content.** python-docx starts from
   a Latin template: `styles.xml` has no Persian font and Word's Heading styles
   carry a blue color you never asked for. Run `persianize_styles(doc)` from
   docx-pdf.md §6.1 immediately after `Document()`. Headers/footers are separate
   XML parts and need the RTL treatment applied to them directly.
6. **Pagination:** headings get `keepNext + keepLines` (no orphan headings);
   cards/boxes go inside a single-cell table with `cantSplit: true` (never split
   across pages); no separator after the last list item; no stray `PageBreak`
   before a section break (blank pages).
7. **Symbols:** the bundled Vazir and Estedad faces cover `•` and `·`. Check the chosen face’s glyph coverage before using other markers. [Font reference](references/fonts.md)

## Verify before delivering

Check a Word file before conversion. Open it in its intended editor, check the package and verify section, paragraph and run direction in the generated XML. The section schema puts `w:bidi` after `w:textDirection` and before `w:rtlGutter` when those elements are present. See the [DOCX and PDF checklist](references/docx-pdf.md).

For typeset document PDFs, verify the expected fonts, blank pages, page count, text extraction and visual order. For raster comic PDFs, run `revayat-comic qa package --doc comic.json --package output.pdf` and inspect the pages in order. Read the final prose aloud and compare it with its source.

## Files

```
persian-writing/
├── SKILL.md                    ← you are here
└── references/
    ├── writing-style.md        ← registers, Persian AI tells, colloquial patterns
    ├── academic.md             ← نگارش علمی: papers, theses, citations, formulas
    ├── orthography.md          ← ZWNJ, characters, digits, punctuation, ezafe
    ├── cleanup/                ← paknevis rules, davat API, usage patterns
    ├── fonts.md                ← bundled faces, weights, and embedding
    ├── content-structures.md   ← POV, education vs promotion, body patterns
    ├── social-channels.md      ← Telegram/Instagram craft, repurposing
    ├── seo-copywriting.md      ← Persian SEO writing + کپی‌رایتینگ
    ├── docx-pdf.md             ← RTL docx recipes, pagination, PDF post-processing
    ├── pptx.md                 ← RTL PowerPoint via python-pptx / html2pptx
    ├── html-css.md             ← RTL web, mixed-direction text, print CSS
    └── format-skills-fa.md     ← PIL posters, reportlab PDFs, Excel RTL
```
