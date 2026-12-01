# Persian fonts: catalog, pairing, embedding

The [comic font directory](../../../../assets/fonts/) includes Vazir and Estedad under SIL OFL. These are the faces available offline with Revayat:

| Family | Weights | Files |
|---|---|---|
| Vazir | Regular (400), Medium (500), Bold (700) | `Vazir-Regular.ttf`, `Vazir-Medium.ttf`, `Vazir-Bold.ttf` |
| Estedad | Regular (400), Medium (500), Bold (700) | `Estedad-Regular.ttf`, `Estedad-Medium.ttf`, `Estedad-Bold.ttf` |

Use Vazir Regular for body text and Vazir Bold for headings. Estedad can give captions, display text or another writing role a distinct face. These families ship upright faces. Use the actual face and weight in document examples.

## Typography rules for Persian

- **Line height:** Persian needs more leading than Latin — 1.6–2.0 in CSS,
  `line: 312+` (≥1.3) in docx, more for headings. Tight leading clips
  ascenders and dots.
- **Size:** Persian x-height runs small; bump body ~1pt/10% over the Latin
  equivalent (11–12pt docx body, 16–18px web).
- **Never letter-space** (`letter-spacing`/character spacing) — Persian letters
  join; tracking tears the joins apart. Not even for headings. Use size/weight/
  color for emphasis instead.
- **Never fake bold/italic.** Use real weights. Italic barely exists in Persian
  type; for emphasis use bold, color, or «گیومه».
- **Kashida (کشیده):** justification by stretching connections. Word processors
  do it automatically with justify; don't insert manual ـ characters.
- **Justified text** is traditional for print Persian body; START-aligned
  (ragged left) is fine for web and modern docs. Headings: never justify.

## Embedding per format

### docx (docx-js / python-docx)
Use the exact family name, `"Vazir"` or `"Estedad"`. Set `hint: "cs"` in docx-js or `w:rFonts w:cs` in python-docx. Make the chosen family available to the application that opens or converts the file. [DOCX reference](docx-pdf.md)

### HTML / CSS

Place the chosen TTF beside the site’s styles under `fonts/`. Adjust the URL for the actual location.

```css
@font-face {
  font-family: "Vazir";
  src: url("fonts/Vazir-Regular.ttf") format("truetype");
  font-weight: 400; font-display: swap;
}
body {
  font-family: "Vazir", "Segoe UI", Tahoma, sans-serif; /* Tahoma = classic Persian-safe fallback */
  line-height: 1.8;
}
```
Declare a separate `@font-face` for each additional weight you use. Keep the corresponding license beside redistributed fonts.

### pptx
Set the font on both latin and cs typefaces of every run (see pptx.md).
PowerPoint font embedding is unreliable cross-platform; if the deck must
travel, export a PDF (with fonts installed) alongside it.

### Checking a glyph exists

Run the following example from the `skills/revayat-comic/` directory with FontTools in the document-authoring environment.

```python
from fontTools.ttLib import TTFont
cmap = TTFont("assets/fonts/Vazir-Regular.ttf").getBestCmap()
ok = all(ord(c) in cmap for c in "•·۱۲۳؟،؛«»٪٬")
```
All six bundled files contain `•` and `·`. Check the chosen face for other markers, then use `pdffonts` to check the rendered document PDF for unexpected substitutions.
