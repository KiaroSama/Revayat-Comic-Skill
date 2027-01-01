# Revayat Comic CLI 2.5.3

## Before import

Use a fresh work directory. Import refuses an existing `comic.json` or a nonempty `pages` folder. To keep editing, resume the existing chapter.

## Compute device

`revayat-comic doctor --json` reports the hardware adapter and backend under `compute`, or a reason for CPU fallback. The default is `REVAYAT_DEVICE=auto`. A leading `--cpu-only` or `REVAYAT_DEVICE=cpu` bypasses adapter discovery, including in long-lived servers. An unrecognized device setting conservatively selects CPU.

The CLI shares a Vulkan compute pipeline across pages in a process. It accelerates luminance, ink histograms and thresholds, mask erosion and dilation, edge feathering, flat fill, diffusion, blending, native sample composition and pixel comparisons. Integer kernels preserve alpha, unchanged 16-bit samples and the original mask boundary. Archive and document I/O, text shaping, connected-component analysis and irregular repairs still use the CPU.

The GPU path accepts 65,536 to 16,777,216 pixels and up to 64 MiB per input, radii through eight pixels and up to 64 diffusion passes. Larger or smaller work, incompatible devices and failed GPU operations use the CPU path. Hardware setup and transfers can outweigh the savings on short jobs. Reuse a process for a whole chapter where possible.

## Optional provider checks

Use these commands only when the owner approves sending the relevant material to the configured endpoint.

- `ocr --doc work/comic.json --verify --model MODEL` compares existing readings, including locked text, without writing the document.
- `translate --doc work/comic.json --page p0001 --model MODEL` reuses a hosted draft while its request and answer match. A changed model, endpoint, scene, speaker, visual revision or supplied context prompts a fresh request. Manual changes and locked lines stay intact. Review `declined` before continuing.
- `clean --doc work/comic.json --provider openai` uses `REVAYAT_IMAGE_MODEL` for selected speech balloons and on-art lettering. It sends the original page and combined confined glyph mask at most once per affected page, and refuses missing masks, a declined edit or surviving original ink rather than falling back to local paint. With `--bubbles-only` it sends balloon masks only. Run `mask` first, inspect the cleanup, and run `typeset` separately. The local cleanup mode without `--provider` remains available; `--external-dir` supplies approved local repairs. Capturing cleanup editions in hosted mode is unsupported; use reviewed local repairs for edition capture.

`revayat-comic` imports comic pages, prepares translation worksheets, sets Persian lettering in the cleaned artwork, and exports CBZ, PDF, or page images. The executable uses Rust for the local pipeline and includes the Vazir fonts and Persian terminology data. Hosted OCR and translation are optional.

## Install

Download the signed archive for Windows or Linux on x64 or arm64 from [GitHub Releases](https://github.com/KiaroSama/Revayat-Comic-Skill/releases). Verify the publisher key, signatures and SHA-256 digest before extracting it. Place the executable in the repository's `bin/` directory. [Release verification instructions](../../README.md#verify-a-release)

Windows, in PowerShell 7:

```powershell
.\bin\revayat-comic.exe doctor --json
```

Linux:

```sh
./bin/revayat-comic doctor --json
```

For an optional independent source build, use Rust `1.100.1` and the native linker. Run the following from the root of a fresh checkout. It installs the executable in `bin/`.

```sh
cargo install --path rust/revayat-comic-cli --locked --root . --no-track
```

Maintainer builds, verification and release signing run in GitHub Actions.

## Translate a chapter

Run `revayat-comic <command> --help` for flags. The examples assume `revayat-comic` is on your PATH; otherwise use the executable path above.

```sh
revayat-comic import chapter.cbz --out work --source-language ja --direction rtl
revayat-comic detect --doc work/comic.json
revayat-comic mask --doc work/comic.json
revayat-comic crops --doc work/comic.json
revayat-comic worksheet build --doc work/comic.json
```

Keep each worksheet's fingerprint and region IDs. Fill in the source text and the Persian `fa:` fields, then save a sibling `<page>.done.txt` for each page. Use `worksheet status` to inspect the handoff before merging.

If a short region ID needs more space on a small page, `crops` adds padding to the overview image only.

```sh
revayat-comic worksheet merge --doc work/comic.json
revayat-comic falint fix --doc work/comic.json
revayat-comic mask --doc work/comic.json
revayat-comic clean --doc work/comic.json --capture-editions --bubbles-only
revayat-comic export --doc work/comic.json --cleanup-edition balloons --out 01-balloons.pdf
revayat-comic clean --doc work/comic.json --capture-editions
revayat-comic export --doc work/comic.json --cleanup-edition all-lettering --out 02-all-lettering.pdf
revayat-comic typeset --doc work/comic.json
revayat-comic qa check --strict --doc work/comic.json
revayat-comic export --doc work/comic.json --out translated.cbz --review-docx review.docx
revayat-comic qa package --doc work/comic.json --package translated.cbz
```

Use `.pdf` for a PDF or a directory path for page images. Export checks the original and rendered artifacts against their committed digests. Use `--draft` only for an unfinished edition. `review-docx --doc work/comic.json --out review.docx` creates a separate bilingual review under a new name. If the output exists or a chapter write is in progress, this command refuses to publish. Paired export can replace both outputs together.

Check the review receipt's `sha256` against the Word file and `snapshot_sha256` against the chapter bytes. Paired export returns the receipt under `review` and uses the committed chapter. See the [Word review guide](../../skills/revayat-comic/references/native-documents.md).

The two cleanup editions are optional. Each is a lossless PDF tied to the
captured stage, with native image and paper dimensions. Run `qa package` on
each PDF. For standard delivery, use one full `clean` followed by typesetting,
strict QA and ordinary export.

- `glossary scan --doc work/comic.json` lists new names under `added` and entries without a nonblank text target under `needs_target`. Review unlocked suggestions separately, even when they already contain text. A repeat scan with no changes writes nothing. If your script used `added` to find blank targets, switch to `needs_target`.
- `glossary check --doc work/comic.json` checks translated regions for a locked name or alias in the source. If the Persian contains no approved form, the command reports drift and exits with status 1. It skips blank translations. Use strict QA to find unfinished regions. Fix `invalid_glossary` by using a boolean lock and a nonblank target for each locked name. Strict QA and normal comic export also check these decisions.
- `falint check` reports text issues without writing. `falint` and `voice lint` default to Persian digits. Both commands accept `--digits latin` and `--digits keep`.
- `watermark --doc work/comic.json --box x,y,w,h` marks a fixed erase rectangle. Run `mask` again before `clean`; omit `--bubbles-only` to process the watermark.
- `fullpage-prompt --doc work/comic.json --page p0001` emits the full-page edit manifest after cleaning. It does not contact an image service. Use `<page>.png` filenames for `typeset --external-dir`; imported edits are confined to the lettering mask and remain unverified until the lettering is reviewed. The CLI will not certify them as locally fitted text.
- `context --doc work/comic.json --page p0001` prints page context. `ocr` and `translate` use an OpenAI-compatible endpoint configured through `REVAYAT_API_BASE`, `REVAYAT_API_KEY`, and the relevant `REVAYAT_OCR_MODEL` or `REVAYAT_TRANSLATION_MODEL` variable. Set `--model` to override the model. Hosted transcription and translation send source material to that endpoint. Local manga-OCR is not included.
- `batch plan --doc work/comic.json --shards 2`, `batch status --batch <dir>`, and `batch merge --doc work/comic.json --batch <dir>` manage local translation shards. Merge stops before publishing if a shard changes or removes the original PDF paper dimensions.
- `voice lint --check --style lines.txt`, `voice lookup <text>`, `install --repo <checkout> --base <target> --agent <name>`, and `eval build --out <dir>` / `eval score <answers.json>` run the corresponding support tools.

## Clients

`revayat-comic serve --stdio` uses newline-delimited MCP JSON-RPC. Each tool's `arguments.args` array contains the same flags and values as the CLI subcommand. `revayat-comic serve --http 127.0.0.1:8080` runs loopback REST. Set `REVAYAT_HTTP_TOKEN` before starting it and send that value in `X-Revayat-Token`. Use `GET /tools` or `POST /tools/<stage>` with `{"args":[...]}`.

Paired comic and Word exports stage both files before replacing a previous delivery. If either destination is invalid, correct it and rerun the same command. A page folder records the SHA-256 of `ComicInfo.xml`. Re-export folders created before 2.1.5 once to establish that evidence. Lossless PDF requires 8-bit or 16-bit integer samples. For an unchanged floating-point TIFF, use `export --draft` to a CBZ or page folder at the default quality of zero. A rendered or cleaned artifact takes precedence. Nonzero library export quality converts non-JPEG pages to JPEG. Cleaning, lettering and certified delivery require integer samples. Keep the source TIFF and import a separate 8-bit or 16-bit working copy for those stages.

## Kernel commands

| Command | Standard input | Standard output |
|---|---|---|
| `doctor [--json]` | None | Version, overall status and one result per kernel. JSON fields are `version`, `ok`, `kernels`, `compute` and `logo_sha256` (the embedded PNG digest). |
| `normalize-persian` | UTF-8 text | Normalized text in logical order. |
| `wrap-lines` | `{"word_widths":["5","5"],"space_width":"1","band_widths":["11"]}` | Zero-based `[start, end)` word-index pairs, or `[]` when the words do not fit. |
| `sort-pages` | `["page10.png","page2.png","page2.png"]` | Names in natural order, including duplicates. Does not touch files. |
| `check-geometry` | `{"dimensions":[[1200,1800]],"max_aspect_ratio":2,"min_edge":100,"max_pixels":4000000}` | JSON with `ok` and zero-based `invalid_pages`. |

For custom lettering, place a licensed single-face TTF or OTF in the comic
workspace. Run `typeset --doc work/comic.json --font body=fonts/dialogue.ttf`
and use `font:body` in the matching worksheet styles. Each alias pins the file
digest. Re-run typeset with an explicit binding to adopt new bytes deliberately.

The kernel commands cap stdin at 1 MiB. `wrap-lines` accepts 4,096 word widths and up to 128 band widths. Supply widths as strings of up to 128 ASCII digits. `sort-pages` and `check-geometry` each accept at most 4,096 entries.

## Status and logs

Exit `0` means success; exit `1` means a check reported findings or a kernel failed. Exit `2` means invalid arguments or malformed kernel input. Exit `4` means a pipeline stage could not finish. Commands emit machine-readable reports to stdout when available and diagnostics to stderr.

The executable creates UTF-8 `logs/revayat-comic_YYYY-MM-DD_HH-mm-ss_UTC.log` files beside its directory, or one level above if installed in `bin/`. Logs record command names, versions, results, and duration, without arguments, source text or credentials. If file logging fails, the CLI reports it on stderr and preserves the command's exit status. It does not rotate logs; remove old logs when you no longer need them.

## Test

Dispatch [CI](https://github.com/KiaroSama/Revayat-Comic-Skill/actions/workflows/ci.yml) on the exact ref. It builds, lints and tests the locked workspace with Rust `1.100.1` and verifies the native CLI artifact on all four targets.

Camera scans use their displayed orientation. For older chapters with oriented scans, see the [scan recovery guide](../../skills/revayat-comic/references/native-documents.md#camera-scans).
