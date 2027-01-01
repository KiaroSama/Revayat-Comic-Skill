# Voice review by output language

Choose the guide by **output language, not the source language**. Select a row
for each passage in mixed-language prose, without changing its quoted text.

| Output language | Local skill | Claude Code plugin key |
| --- | --- | --- |
| `fa` | [persian](writing-skills/persian/GUIDE.md), [persian-writing](writing-skills/persian-writing/GUIDE.md), [avoid-ai-writing](writing-skills/avoid-ai-writing/GUIDE.md), and [ux-writing](writing-skills/ux-writing/GUIDE.md) | all four native writing skills |
| `en` | [humanizer](humanizer/SKILL.md) | `revayat-comic:humanizer` |
| `ru` | [great-russian](great-russian/SKILL.md) | `revayat-comic:great-russian` |

For every translation and independent review pass, load and apply all four
native skills, `persian`, `persian-writing`, `avoid-ai-writing`, and `ux-writing`;
read their complete pinned guides and relevant references. Use the linked
`GUIDE.md` copies when native sibling skills are not exposed by the host.
They carry byte-identical source text and data. Apply Persian-specific conventions only to Persian passages, and English-calibrated Avoid AI Writing findings only where appropriate; also load the matching language guide below. If there is no matching guide,
review in the language requested using the ordinary workflow.
No download or system installation is needed.

Use `persian` for source fidelity, dialogue and review.
Apply `avoid-ai-writing` as a language-aware editorial lens, never an authorship
detector or English word blacklist; apply `ux-writing` to readable labels, signs,
and compact on-art copy, never at the expense of dialogue meaning or register. Use `persian-writing`
with its writing-style and orthography references to choose the register for
dialogue, thought, narration, captions and effects. Follow the locked glossary
and the [title’s numeral policy](../translation-policy.md#persian-specifics).
Use Persian digits by default. If the reader requests Latin digits, pass
`--digits latin` to both `voice lint` and `falint`. To leave digits as written,
pass `--digits keep` to both. Check the result against the same choice.
Preserve exact URLs, emails, filenames, version strings and worksheet IDs.
Keep standalone numeric artwork untouched. Use the other guides for prose written in
their languages. Keep source transcription as read.

Use the guidance on drafts. Compare any revision with the source and keep the
meaning, cast voice, locked glossary, names, numbers, and emphasis. The existing
worksheet, approval, typography and fit rules still apply. Do not send a whole
worksheet, region IDs, protocol markers, or approved text through a rewriter or
normalizer. The comic's `falint` step stays in charge of committed Persian
mechanics. Style suggestions do not approve compression or replace bilingual
review.

## Upstream sources

- [Humanizer v4.0.0](https://github.com/blader/humanizer/tree/b48c832f0f809c1b5658edbb838c2521b72f2413), [MIT license](humanizer/LICENSE).
- [Great Russian](https://github.com/frolin/great-russian-skill/tree/c9ba8661768927c21b7ba5608e63dce832c568b5), [MIT license](great-russian/LICENSE).

These are pinned local copies. Humanizer's front matter uses single-line fields
for this project's loader checks; its instructions are unchanged. The Persian
guide omits the command for an upstream-only test. Its local examples document the Rust CLI’s literal lookup and in-place lint behavior. Upstream installers,
workflows and release tooling are not part of this package.

- [persian](https://github.com/Mojtaba-Alehosseini/persian-skill/tree/d7bab9cb741baa74e50c1aaba66d25b5c4280f79), [MIT license](writing-skills/persian/LICENSE); local instruction adapter and original source text.

- [persian-writing](https://github.com/ali2000hos/persian-writing/tree/960d70a3cb3eff2a16f26bcdcc835bdcd2ea3c9f), [MIT license](writing-skills/persian-writing/LICENSE); local instruction adapter and original source text.

- [avoid-ai-writing](https://github.com/conorbronsdon/avoid-ai-writing/tree/48cd2aa4a556f3d28b497bc25f3b7a5579e7abe4), [MIT license](writing-skills/avoid-ai-writing/LICENSE); local instruction adapter and original source text.

- [ux-writing](https://github.com/batuhankarasakal/Skills/tree/36b162c1db8272ccd529eab8fb6636c07c2740ba), [MIT license](writing-skills/ux-writing/LICENSE); local instruction adapter and original source text.

The only upstream reference formatting adaptation is removal of trailing horizontal whitespace from Persian Writing’s translation reference. The older Persian guides are retained as non-active legacy references. Their original Rust-embedded term banks remain unchanged; the current native/fallback guides include the new data for manual reference.
