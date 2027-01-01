<div align="center">

<a href="docs/brand/Logo.svg"><img src="docs/brand/Logo.png" width="240" alt="Revayat Comic"></a>

# Revayat Comic (روایت کمیک)

**Translate manga, manhwa, manhua and Western comics into Persian, and deliver a lossless CBZ or PDF with verified artwork preservation.**

[![Continuous integration](https://img.shields.io/github/actions/workflow/status/KiaroSama/Revayat-Comic-Skill/ci.yml?branch=main&label=CI&style=flat-square&color=0369a1)](https://github.com/KiaroSama/Revayat-Comic-Skill/actions/workflows/ci.yml)
[![Workspace function coverage](https://kiarosama.github.io/Revayat-Comic-Skill/coverage.svg)](https://github.com/KiaroSama/Revayat-Comic-Skill/actions/workflows/ci.yml)
[![Gitleaks push scan](https://img.shields.io/github/actions/workflow/status/KiaroSama/Revayat-Comic-Skill/gitleaks.yml?branch=main&event=push&label=Gitleaks&style=flat-square&color=be123c)](https://github.com/KiaroSama/Revayat-Comic-Skill/actions/workflows/gitleaks.yml)
[![GNU General Public License v3.0 or later](https://img.shields.io/badge/license-GPL--3.0-2563eb?style=flat-square)](LICENSE)
[![Latest GitHub version tag](https://img.shields.io/github/v/tag/KiaroSama/Revayat-Comic-Skill?style=flat-square&color=ea580c)](#releases-and-tags)
[![Latest GitHub release](https://img.shields.io/github/v/release/KiaroSama/Revayat-Comic-Skill?style=flat-square&color=dc2626)](https://github.com/KiaroSama/Revayat-Comic-Skill/releases)
[![Rust 1.100.1 pinned toolchain](https://img.shields.io/badge/Rust-1.100.1-8b5cf6?style=flat-square)](rust-toolchain.toml)
[![Supported platforms: Linux and Windows 64-bit x64 and arm64](https://img.shields.io/badge/platform-Linux%20%7C%20Windows%20%28x64%20%7C%20arm64%29-0891b2?style=flat-square)](.github/workflows/ci.yml)
[![Install an agent plugin or the standalone CLI](https://img.shields.io/badge/install-plugins%20%7C%20CLI%20binary-4f46e5?style=flat-square)](#install)
[![Documentation in English and Persian](https://img.shields.io/badge/docs-English%20%7C%20Persian-0284c7?style=flat-square)](README.fa.md)
[![GitHub repository size](https://img.shields.io/github/repo-size/KiaroSama/Revayat-Comic-Skill?style=flat-square&color=ca8a04)](#development)
[![Pure Rust runtime with zero Python dependencies](https://img.shields.io/badge/runtime-pure%20Rust%20%7C%20zero%20Python-059669?style=flat-square)](#architecture)
[![Six-stage multi-agent workflow and cropped image editing](https://img.shields.io/badge/workflow-6%20agents%20%7C%20crop%20edits-7c3aed?style=flat-square)](skills/revayat-comic/references/multi-agent-workflow.md)
[![Bundled Humanizer 4.0 and Persian voice guides](https://img.shields.io/badge/voice-Humanizer%204.0%20%7C%20Persian-b45309?style=flat-square)](skills/revayat-comic/references/voice/index.md)
[![Support donations](https://img.shields.io/badge/Support-donations-d04a9a?style=flat-square)](#donate)

[English](README.md) · [فارسی](README.fa.md) · [Skill spec](skills/revayat-comic/SKILL.md) · [Multi-agent workflow](skills/revayat-comic/references/multi-agent-workflow.md) · [On-art crop edits](skills/revayat-comic/references/fullpage-image-edit.md)

</div>

Revayat Comic is a pure Rust CLI binary (`revayat-comic`) paired with an AI agent skill for translating comics into natural Persian. It accepts CBZ, CBR, PDF, image folders, and single pages, detects panels and balloons, lets you review text directly from rendered crops, removes source lettering inside verified masks, typesets right-to-left Persian with bundled Vazir fonts, checks every page against pixel and layout gates, and exports a lossless CBZ, PDF, image folder, or bilingual review DOCX.

## What makes v2.0 different

- Pure Rust from input to export, compiled with Rust `1.100.1` (`edition = "2024"`, `#![forbid(unsafe_code)]`) and zero Python, PyMuPDF, OpenCV, or external unrar binaries at runtime.
- Pure Rust PDF inspection, rasterization, and lossless PDF writing via `lopdf`, `pdf-writer`, and `hayro`, including stencil-mask and Form XObject pixel-budget checks before raster allocation.
- Pure Rust CBR (`rars`), CBZ (`zip`), and Persian RTL DOCX (`quick-xml`) support.
- Real Persian shaping and bidi layout on every platform via `cosmic-text` (HarfRust shaping, `unicode-bidi`, and Swash rasterization) with bundled Vazir TTF fonts (`Regular`, `Medium`, `Bold`), at least `1.38x` line spacing, zero-dot interior bubble sweeps, and non-overlapping text guards.
- On-art crop edits (`fullpage-prompt`) for covers, speedlines, titles and sound effects. Empty the speech balloons, then crop the whole lettering footprint, including shadows and outlines, with 120-240 px of surrounding artwork. Send the verified source and exact Persian replacement, then paste the approved edit back at its original coordinates.
- Six-stage multi-agent workflow with reusable prompt templates for initial translation, typesetting, review, application, recheck and fixing, and final delivery, plus series canon lookup before drafting.

## Architecture

The workspace has 14 crates under `rust/`:

- Core kernels: `hotcore-rs`, `pixcore-rs`, `maskcore-rs`, `textcore-rs`, `detectcore-rs`, `qacore-rs`, `cleancore-rs`, `layoutcore-rs`, `packcore-rs`.
- Domain crates: `revayat-ir` (document state, worksheets, glossary, batching, atomic journaled I/O, UTC run logs), `revayat-io` (CBZ, CBR, PDF, folder, and bilingual DOCX), `revayat-vision` (detection, masking, bubble cleaning, `cosmic-text` typesetting, full-page edit prompt builder, strict QA), and `revayat-tools` (MCP stdio and loopback HTTP server, hosted OCR/translation clients with HTTPS Bearer guards, Persian linter and lexicon lookup, transactional installer, evaluation harness).
- Binary entry point: `revayat-comic-cli`, built to `bin/revayat-comic.exe` on Windows and `bin/revayat-comic` on Linux.

## Supported platforms

Prebuilt release binaries and CI cover four 64-bit targets:

| OS | Architecture | Target triple |
| --- | --- | --- |
| Linux | x64 | `x86_64-unknown-linux-gnu` |
| Linux | arm64 | `aarch64-unknown-linux-gnu` |
| Windows | x64 | `x86_64-pc-windows-msvc` |
| Windows | arm64 | `aarch64-pc-windows-msvc` |

32-bit platforms and macOS are not built by default.

## Releases and Tags

Version `2.5.3` rejects shard merges that change or remove PDF paper dimensions. Approved repairs can clean clipped balloons when no permitted paper sample is available. Crop overviews can add room for short region IDs on small pages. [Release notes](docs/release-notes.md)

Version `2.5.1` measures external lettering separately from its repair margin. The [lettering guide](skills/revayat-comic/references/lettering-workflow.md) explains how to review overlapping patches and preserve the strokes of a Japanese effect next to a translated gloss. Automatic balloon cleanup reuses the same source search window as masking. The three plugin commands now follow the Rust CLI, and the coverage badge reads the latest function coverage status from CI.

Version `2.5.0` embeds the [official logo](docs/brand/Logo.svg) in each Linux and Windows CLI. Windows also displays the icon in Explorer. Run `revayat-comic doctor --json` and compare `logo_sha256` with the SHA-256 of `docs/brand/Logo.png` in the CLI archive. Verify the archive signature before running it.

Version `2.1.11` puts approved aliases and Persian variants on the [worksheet](skills/revayat-comic/references/worksheet-translation.md). A character can say “Hello” without naming herself. If the line mentions her by name, strict QA checks the translation against the glossary.

Version `2.1.10` protects existing Word files when you run `review-docx`. The [review receipt](skills/revayat-comic/references/native-documents.md#export-an-editable-word-companion) identifies the chapter and the finished DOCX separately. Choose a new filename for each review. If you export the comic and review together, save a copy of your edits first.

Version `2.1.9` preserves worksheet replies across different line endings, keeps review notes out of translated dialogue and respects `worksheet status --pages`. See [worksheet recovery](skills/revayat-comic/references/recovery.md#interrupted-worksheet-merge) before retrying an interrupted merge or moving a reply folder.

In `2.1.8`, Antigravity can read all eleven steps. Keep the [procedures](skills/revayat-comic/references/) beside the skill when copying it. The [local MCP server](integrations/mcp.md) accepts batches under protocol `2025-03-26` and separates invalid requests from tool results.

Version `2.1.7` checks page order, page count and any paper dimensions recorded for a PDF. PDFs and CBZs need a whole-file digest. An unchanged archived scan can prove its own orientation. If a PDF or reprocessed page lacks a matching original scan, QA warns that it could not verify orientation. The delivery can still pass the other checks. [How to recover a receipt](skills/revayat-comic/references/native-documents.md#checking-a-delivery)

Version `2.1.6` honors camera rotation and mirroring when processing scans and writing PDFs. Untouched CBZ and folder pages retain their source bytes. Imported scans with a misleading raster extension use their actual format. [Scan recovery](skills/revayat-comic/references/native-documents.md#camera-scans)

The same release verifies moved editions by content, recovers interrupted comic and Word exports, preserves Unicode filenames, and converts whole scientific ranges in Persian prose. The installer checks only the selected hosts and supports [Copilot, Hermes and other agents](install/README.md).

Version `2.1.5` stages the comic and its Word companion together, checks folder metadata during package QA, and refuses to reduce floating-point TIFF samples in lossless PDFs. To archive an unchanged floating-point TIFF, export a draft CBZ or page folder at the default quality of zero. Export uses any rendered or cleaned page in preference to the source. Cleaning, lettering and certified delivery require 8-bit or 16-bit integer samples.

Strict QA checks legibility against the delivered outline around each native glyph. Both Persian editing commands preserve filenames, URLs, email addresses, version labels and code while formatting numbers in prose. [Delivery and recovery guide](skills/revayat-comic/references/recovery.md)

Version `2.1.4` fixes strict QA for supported rotated outlines and fits outlined manual lines to the space available. Persian numeral cleanup preserves filenames and version strings, including build metadata, and formats scientific ranges as numbers. To repair a document affected by an older formatter, restore the exact text from the trusted worksheet before rerunning the pipeline. [Recovery details](docs/reviews/2026-12-03-recheck.md#exact-technical-literals-in-persian-text)

Choose the ZIP for your 64-bit target. It contains `revayat-comic` on Linux or `revayat-comic.exe` on Windows. [GitHub Releases](https://github.com/KiaroSama/Revayat-Comic-Skill/releases) · [Source tags](https://github.com/KiaroSama/Revayat-Comic-Skill/tags)

Dispatch the CI workflow for the candidate and for the resulting main commit.
The release workflow receives the successful main run ID for the annotated
tag's commit and checks the matching Gitleaks push results before signing.

### Verify a release

Download the ZIP for your platform and its `.zip.sig` file, along with `publisher-key.pem`, `SHA256SUMS`, and `SHA256SUMS.sig`, from the same release. Run these OpenSSL commands in the download folder in PowerShell or Bash.

```sh
openssl pkey -pubin -in publisher-key.pem -outform DER -out publisher-key.der
openssl dgst -sha256 publisher-key.der
```

The public key fingerprint must be `bf9c3a3c5117f4bf82749dd587657b51acb22534c2b61d11c774ba3a5a0d4415`. Compare it with `public_key_sha256` in the publisher record from a trusted repository checkout. [Publisher record](docs/signing/publisher.json)

The example uses the `v2.5.3` Linux x64 filenames. Substitute the ZIP and signature names from the release you downloaded.

```sh
openssl dgst -sha256 -verify publisher-key.pem -signature SHA256SUMS.sig SHA256SUMS
openssl dgst -sha256 -verify publisher-key.pem -signature revayat-comic-v2.5.3-linux-x64.zip.sig revayat-comic-v2.5.3-linux-x64.zip
openssl dgst -sha256 revayat-comic-v2.5.3-linux-x64.zip
```

Extract the archive after both signatures verify and the ZIP's SHA-256 digest matches its entry in `SHA256SUMS`. Windows Authenticode uses the same self-signed publisher certificate and requires explicit trust in that certificate.

## Install

### Prerequisites

- Put the extracted binary on `PATH` when using an agent plugin, or place it in `bin/` at the repository root for the examples below.
- Use PowerShell 7 (`pwsh`) on Windows or Bash on Linux for the command examples.

### Plugin install

Choose the [portable skill ZIP or dedicated Antigravity ZIP](install/README.md#choose-a-release-file)
and keep the matching CLI on `PATH`. The portable directory includes a Kiro Power
and local OpenCode discovery. See the [Hermes](.hermes-plugin/INSTALL.md)
and [Pi](.pi/extensions/INSTALL.md) guides for installation and removal.

For Claude Desktop on Windows, choose the matching signed `.mcpb`. It includes the
CLI. For Zed, Gemini CLI, Antigravity or an existing Desktop installation, see
[local server setup](integrations/mcp.md). Use the same verification steps above
with the exact archive and signature filenames.

For GitHub Copilot, run `copilot plugin marketplace add KiaroSama/Revayat-Comic-Skill` and then `copilot plugin install revayat-comic@revayat-comic-skill`. For Hermes, run `hermes plugins install KiaroSama/Revayat-Comic-Skill --no-enable`, review the entry and enable it with `hermes plugins enable revayat-comic`.

The [installation guide](install/README.md#install-a-plugin) covers Codex, Cursor, Antigravity, Kimi, Devin, Muse, Pi, OpenCode, Gemini CLI, Mistral Vibe, OpenClaw and other hosts. Cline Core, VT Code, OpenHands, Goose and Command Code can use [one shared plugin directory](install/README.md#shared-agent-plugins-directory). The [standalone installer](install/README.md#standalone-destinations) accepts 22 names. Pick one method per host.

In Claude Code:

```text
/plugin marketplace add KiaroSama/Revayat-Comic-Skill
/plugin install revayat-comic@revayat-comic-skill
```

### Build from source

Maintainers build and verify the selected ref in GitHub Actions with Rust `1.100.1`. Download the matching `revayat-comic-bin-<platform>` artifact from the completed [CI run](https://github.com/KiaroSama/Revayat-Comic-Skill/actions/workflows/ci.yml). For regular installation, use the signed ZIP from [GitHub Releases](https://github.com/KiaroSama/Revayat-Comic-Skill/releases).

Contributors who want an independent build can install from a fresh checkout with Rust `1.100.1` and the native linker, including the MSVC build tools on Windows. Run this command from the repository root in PowerShell 7 or Bash. It installs the executable in `bin/`.

```sh
cargo install --path rust/revayat-comic-cli --locked --root . --no-track
```

With the executable in `bin/`, run `.\bin\revayat-comic.exe doctor --json` on Windows or `./bin/revayat-comic doctor --json` on Linux. Public release signing runs in the protected GitHub Actions workflow.

### Bundled voice guides

Revayat Comic bundles four local writing guides under `skills/revayat-comic/references/voice/`.

- `persian` for comic dialogue, narration, captions, sound effects, and Persian prose (`revayat-comic voice lint` and `revayat-comic voice lookup`).
- `persian-writing` for Persian dialogue register, typography and orthography. Use it with `persian` when translating.
- `humanizer` v4.0.0 (`revayat-comic:humanizer`) for English documentation and editorial prose.
- `great-russian` (`revayat-comic:great-russian`) for Russian prose when requested.

See [the voice index](skills/revayat-comic/references/voice/index.md) for license attribution and upstream commit pins.

## Usage

Run `revayat-comic doctor --json` to see the selected compute adapter. Version 2.5 uses a compatible Vulkan GPU automatically for large pixel operations. A dedicated GPU is optional. For CPU-only operation, put `--cpu-only` before the command or set `REVAYAT_DEVICE=cpu` in the process environment. This also works for `serve`.

```bash
revayat-comic --cpu-only doctor --json
revayat-comic --cpu-only detect --doc work/comic.json
```

See [compute limits and fallback](rust/revayat-comic-cli/README.md#compute-device) for eligible operations and cold-start costs.

### Pipeline commands

`import` creates `comic.json` and stores the original pages in `pages/`. Later stages write their own files and leave those originals untouched.

Windows (PowerShell 7):

```powershell
.\bin\revayat-comic.exe import chapter.cbz --out .\work --direction rtl
.\bin\revayat-comic.exe detect --doc .\work\comic.json
.\bin\revayat-comic.exe mask --doc .\work\comic.json
.\bin\revayat-comic.exe crops --doc .\work\comic.json
.\bin\revayat-comic.exe worksheet build --doc .\work\comic.json --worksheets .\work\worksheets
```

After filling the worksheets (manually or through the six-stage agent workflow):

```powershell
.\bin\revayat-comic.exe worksheet merge --doc .\work\comic.json --worksheets .\work\worksheets
.\bin\revayat-comic.exe glossary check --doc .\work\comic.json
.\bin\revayat-comic.exe falint check --doc .\work\comic.json
.\bin\revayat-comic.exe mask --doc .\work\comic.json
.\bin\revayat-comic.exe clean --doc .\work\comic.json
.\bin\revayat-comic.exe typeset --doc .\work\comic.json
.\bin\revayat-comic.exe qa check --doc .\work\comic.json --strict
.\bin\revayat-comic.exe export --doc .\work\comic.json --out .\work\chapter-fa.cbz
.\bin\revayat-comic.exe qa package --doc .\work\comic.json --package .\work\chapter-fa.cbz
```

`export` uses the output path to select the format: `.cbz`, `.pdf`, or a folder.

To keep both lossless cleanup PDFs, run `clean --capture-editions --bubbles-only`
and export with `--cleanup-edition balloons`. Then run `clean --capture-editions`
and export with `--cleanup-edition all-lettering` to a different PDF. Verify both
with `qa package` before delivering them alongside the final translation.

Additional commands:

- `fullpage-prompt --doc <comic.json> --page <id>`: print the page-level manifest for on-art crop edits to stdout. The default model is `antigravity/gemini-3.1-flash-image`.
- `review-docx --doc <comic.json> --out <review.docx>`: export an RTL Persian bilingual review document.
- `watermark --doc <comic.json> ...`: mark an exact authorized watermark rectangle for removal.
- `batch plan|merge|status`: split long chapters into shards and merge them safely.
- Supply licensed workspace faces with `typeset --font speech=fonts/dialogue.ttf` and select them with `font:speech` in worksheet styles. Strict QA checks font receipts and declared straight-line repairs.
- `voice lint <file> --check --style` checks Persian prose; `voice lookup <text>` searches the terminology glossary. `falint` and `voice lint` default to Persian digits in translated text. Use `--digits latin` or `--digits keep` for a different numeral policy.
- `serve --stdio` starts the MCP server. For loopback HTTP, set `REVAYAT_HTTP_TOKEN` and run `serve --http 127.0.0.1:8765`.
- [Optional provider checks](rust/revayat-comic-cli/README.md#optional-provider-checks) include read-only `ocr --verify`, context-aware draft translation and `clean --provider openai`. A repair sends a whole page and its mask. Use it only with permission. For local repairs, supply `--external-dir`.
- `install`: transactional skill installer.
- `eval`: synthetic fixture generator and scorer.

### Six-stage multi-agent workflow

For full chapters, follow [references/multi-agent-workflow.md](skills/revayat-comic/references/multi-agent-workflow.md):

1. Initial translation (`ترجمه اولیه`): look up official series character names and terminology online first, then translate into natural spoken Persian.
2. Typesetting and layout (`صفحه آرایی`): assign line breaks, punctuation, font scales, and on-art edit zones.
3. Review (`بازبینی`): check fidelity against source crops, terminology consistency, and Persian mechanics.
4. Apply translation (`اعمال ترجمه`): merge worksheets, run `clean` and `typeset`, and paste approved crop edits back at their original coordinates.
5. File recheck and fix (`چک مجدد فایل و اصلاح مشکلات`): inspect every rendered page visually and run `qa check --strict`, fixing all issues in one batch.
6. Final review and delivery (`بازبینی نهایی و تحویل`): export lossless CBZ and PDF and verify outputs with `qa package`.

### Runtime logs

Pipeline commands write UTF-8 logs under `logs/revayat-comic_YYYY-MM-DD_HH-mm-ss_UTC.log`. The `logs/` folder sits next to `bin/` or alongside a standalone binary whose directory is not named `bin`. CLI logs contain command metadata and exit status. Review the log before sharing it with a bug report.

## Documentation

- [SKILL.md](skills/revayat-comic/SKILL.md): full agent workflow and QA codes
- [references/multi-agent-workflow.md](skills/revayat-comic/references/multi-agent-workflow.md): six-stage agent roles and prompt templates
- [references/fullpage-image-edit.md](skills/revayat-comic/references/fullpage-image-edit.md): on-art crop editing, paste-back, and targeted edge repairs
- [references/translation-policy.md](skills/revayat-comic/references/translation-policy.md): translation rules, spoken register, and glossary discipline
- [references/persian-typesetting.md](skills/revayat-comic/references/persian-typesetting.md): RTL shaping, line spacing, and balloon fitting
- [references/detection.md](skills/revayat-comic/references/detection.md): region detection thresholds and manual corrections
- [references/artwork-preservation.md](skills/revayat-comic/references/artwork-preservation.md): masks, cleaning tiers, and pixel QA
- [references/sound-effects.md](skills/revayat-comic/references/sound-effects.md) and [references/sfx-glossary.md](skills/revayat-comic/references/sfx-glossary.md): SFX handling and Persian glossary
- [references/serving.md](skills/revayat-comic/references/serving.md): MCP stdio and loopback HTTP server
- [references/recovery.md](skills/revayat-comic/references/recovery.md): atomic export journal and recovery
- [AGENTS.md](AGENTS.md): contributor and agent repository guide

## Development

Run `cargo fmt --all --check` and `git diff --check` for local checks. Dispatch the full build, Clippy and test suite on GitHub Actions. Use the candidate branch in place of `main` during review.

```powershell
gh workflow run ci.yml --ref main -f compare_release=true
```

The Linux x64 suite must exercise more than 85% of workspace functions. The CI log reports both line and function coverage. Each run on `main` publishes just [the coverage badge](https://kiarosama.github.io/Revayat-Comic-Skill/coverage.svg) to GitHub Pages. The SVG description identifies the commit that CI measured. Packaging checks also exercise OpenHands installation and removal at both user and project scope.

Tests generate synthetic fixtures. CI verifies all four 64-bit Linux and Windows targets and checks plugin manifest versions. Separate workflows run CodeQL, Gitleaks, Semgrep and dependency review.

The [dependency audit](.github/workflows/dependency-audit.yml) runs `cargo audit --deny yanked` against `Cargo.lock`. Two unmaintained dependencies remain. Neither advisory lists a patched version.

- On Windows, `rars 0.13.5` brings in [`chrono 0.4.46`](https://rustsec.org/advisories/RUSTSEC-2026-0543.html) even with default features off. Check RAR import before replacing the reader.
- Persian text layout still brings in `ttf-parser 0.25.1`. The locked `cosmic-text 0.19.0` requires `fontdb 0.23`, which still uses it. `fontdb 0.24.0` removed that dependency. [RustSec advisory RUSTSEC-2026-0192](https://rustsec.org/advisories/RUSTSEC-2026-0192.html)

## Author

Author: Kiaro Sama
GitHub: https://github.com/KiaroSama

## License

Copyright (c) Kiaro Sama. Released under the [GNU General Public License v3.0 or later](LICENSE).

## Donate

If this project helps you, donations are appreciated.

| Currency | Network | Address |
| --- | --- | --- |
| Bitcoin (BTC) | Bitcoin | `bc1qmth5m03pu5hujw5xw5jmywam3jj3sqwqupesdt` |
| USDT, BNB, USDC, etc. | BEP20 | `0x0Bd0BA443a8B9cf15922bf7f0Bb0a4b495fD06Ef` |
| USDT, TRX, USDC, etc. | TRC20 | `TWBA3xFTqgZAeAYMxqo85xWnzvty3DcAhw` |
| Ethereum (ETH) | ERC20 | `0x0Bd0BA443a8B9cf15922bf7f0Bb0a4b495fD06Ef` |
| TON | TON | `UQCN8Umo_OfOWqImZetQsrNStPcmLkMAKajFyiCOhso23NDb` |
| Litecoin (LTC) | LTC | `ltc1qntqnnrunadurnw4cshv3qgspywrueyyeyngwuy` |
| Solana (SOL) | Solana | `7B2wkczUjmkDhETwQuknBL8sUsbuV7nErxc317TmQuwR` |
| Polygon (POL) | Polygon | `0x0Bd0BA443a8B9cf15922bf7f0Bb0a4b495fD06Ef` |

The project and plugin include four native writing skills: persian, persian-writing, avoid-ai-writing and ux-writing. Every translation and independent review uses all four with language-aware scope, while source fidelity, character voice, glossary and worksheet boundaries stay authoritative. The standalone installer includes the full local guides inside the main skill.
