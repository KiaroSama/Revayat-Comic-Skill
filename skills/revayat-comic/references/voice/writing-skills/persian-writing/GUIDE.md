---
name: persian-writing
description: Natural Persian writing and translation, dialogue register, spelling, localization and layout.
license: MIT
---

# persian-writing

This is the native Revayat Comic editorial adapter to [ali2000hos/persian-writing](https://github.com/ali2000hos/persian-writing/tree/960d70a3cb3eff2a16f26bcdcc835bdcd2ea3c9f). Read [the complete pinned upstream skill](UPSTREAM.md) and its relevant local reference files before working.

For every comic translation and review, read and use these rules wherever they apply; restrict Persian-specific mechanics to Persian passages. Use them together with the other three bundled writing skills and Revayat Comic's source, dialogue, glossary, worksheet, typography, and QA rules. Source fidelity and established character voice take precedence over generic prose or interface style. UX writing is a lens for concise readable signs, labels and on-art/interface text, not a reason to compress dialogue or apply English punctuation to Persian. Avoid AI Writing is English-calibrated: apply only relevant, language-aware editorial findings, never detector scoring or authorship claims.

This bundle is instruction/data only. Upstream scripts, executable detectors, fonts and installers are not bundled or run. Where the upstream text names those helpers, use the project's Rust voice lint/lookup and document workflow for supported Persian mechanics; otherwise perform the relevant editorial check manually. Do not install external scripts, use online cleanup services, rewrite locked text or pass whole worksheets through generic rewriters. Read local references from this directory even when the host does not activate separate skills.
