# Persian text cleanup in Revayat

## Check a prose draft

Copy the Persian prose to a UTF-8 review file. Leave URLs, email addresses, hashtags, handles, code, identifiers, version numbers and exact quotations in the original. Keep statistical expressions and formulas in their original left-to-right form. For a social post, preserve each tag verbatim, including its digit characters.

```bash
revayat-comic voice lint text.md --check --style --digits persian
```

Review suggestions and apply only the requested changes to the original prose. If the task only calls for a half-space change, check each join in context and leave other spacing, punctuation and digits as written. Read back names, quotations and deliberate emphasis before delivery. The `--digits keep` option leaves digits as written. Choose it when numeral conversion is outside the task and check the applicable digit rule by hand. [Orthography](../orthography.md)

## Check a merged comic

```bash
revayat-comic falint check --doc "$WORK/comic.json"
```

Review the reported regions against the source and the chapter glossary. Use Persian digits by default. If the reader requests `--digits latin` or `--digits keep`, apply that option to both linters. Preserve worksheet markers, region IDs and locked text. For drafts before merge, check only the editable prose and follow the same numeral rule. [Revayat workflow](../../../../../SKILL.md)

## Optional upstream tools

The [pinned Persian Writing project](https://github.com/ali2000hos/persian-writing/tree/75fcdf313fab65d6d205500ca50f9cb52db25783) supplies the original cleanup scripts and its dictionary. Its editorial pass can change digits in hashtags. Its compound-verb rule can remove a whole space. Its broader normalization can remove diacritics and tatweel, collapse repeated letters and alter spacing. When a task specifically calls for those changes, keep the original and compare the result before applying it. [Editorial rules](paknevis-rules.md) · [Normalization reference](davat-api.md)
