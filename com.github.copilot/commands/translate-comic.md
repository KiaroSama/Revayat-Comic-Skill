---
description: Translate a chapter into Persian and check the lettering before delivery.
---

Use the revayat-comic skill for the chapter identified by $ARGUMENTS. Treat the
arguments as input paths and options. Keep the originals intact. Read the
`overview` and `sheets` paths in `comic.json`, then follow the bundled Persian
guides. Set `meta.sfx_policy` before masking and cleaning. The default is `keep`.
Require `qa check --strict` and `qa review-pack --verify-ledger` before normal
export. Normal export reruns strict publication QA. Run `qa package --package`
on each exported edition. Use `--draft` only for an explicitly requested draft.
