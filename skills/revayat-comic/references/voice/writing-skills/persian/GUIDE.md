---
name: persian
description: Faithful natural Persian translation, register, terminology, orthography and RTL review.
license: MIT
---

# persian

This is the native Revayat Comic editorial adapter to [Mojtaba-Alehosseini/persian-skill](https://github.com/Mojtaba-Alehosseini/persian-skill/tree/d7bab9cb741baa74e50c1aaba66d25b5c4280f79). Read [the complete pinned upstream skill](UPSTREAM.md) and its relevant local reference files before working.

For every comic translation and review, read and use these rules wherever they apply; restrict Persian-specific mechanics to Persian passages. Use them together with the other three bundled writing skills and Revayat Comic's source, dialogue, glossary, worksheet, typography, and QA rules. Source fidelity and established character voice take precedence over generic prose or interface style. UX writing is a lens for concise readable signs, labels and on-art/interface text, not a reason to compress dialogue or apply English punctuation to Persian. Avoid AI Writing is English-calibrated: apply only relevant, language-aware editorial findings, never detector scoring or authorship claims.

This bundle is instruction/data only. Upstream scripts, executable detectors, fonts and installers are not bundled or run. Where the upstream text names those helpers, use the project's Rust voice lint/lookup and document workflow for supported Persian mechanics; otherwise perform the relevant editorial check manually. Do not install external scripts, use online cleanup services, rewrite locked text or pass whole worksheets through generic rewriters. Read local references from this directory even when the host does not activate separate skills.
