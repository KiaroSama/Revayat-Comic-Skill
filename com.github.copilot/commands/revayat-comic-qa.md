---
description: Inspect the chapter and its exported edition without changing either.
---

Use the revayat-comic skill to check $ARGUMENTS. Set `DOC` to the selected
`comic.json` and run strict QA.

```bash
revayat-comic qa check --doc "$DOC" --strict
```

If the user supplies an exported edition, set `PACKAGE` to its path and verify it.

```bash
revayat-comic qa package --doc "$DOC" --package "$PACKAGE"
```

Report `ok`, `errors`, `warnings`, `artwork_pixels_changed` and the affected
pages and regions in `findings`. Give `artwork-changed` findings first. For an
exported edition, report `pages_expected`, `pages_found` and package findings.
Leave the chapter and outputs intact.
