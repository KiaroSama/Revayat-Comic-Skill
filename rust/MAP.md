# Pure-Rust Workspace Map (v2.0.0)

| Crate | Path | Responsibility |
| --- | --- | --- |
| `cleancore-rs` | `rust/cleancore-rs` | Feather alpha, ring sampling, mask-bounded RGB composite |
| `detectcore-rs` | `rust/detectcore-rs` | Panel gutters, connected components, balloon detection |
| `hotcore-rs` | `rust/hotcore-rs` | Box gaps, clustering, row width scanning |
| `layoutcore-rs` | `rust/layoutcore-rs` | Mask span scanning, line fitting, font harmonization |
| `maskcore-rs` | `rust/maskcore-rs` | Balloon interior flood-fill, L-inf erosion and dilation |
| `packcore-rs` | `rust/packcore-rs` | Natural page sorting, RGB page analysis, PDF layout |
| `pixcore-rs` | `rust/pixcore-rs` | Outside-mask diff, changed pixel masks, overlap checks, [Vulkan and CPU fallback](revayat-comic-cli/README.md#compute-device) |
| `qacore-rs` | `rust/qacore-rs` | Outline bleed, region contrast, halo detection |
| `textcore-rs` | `rust/textcore-rs` | Persian normalization, RTL bidi isolates (RLM+RLI/PDI) |
| `revayat-ir` | `rust/revayat-ir` | Comic IR, worksheets, content-bound reviews, glossary, sharding, publication evidence, journal, UTC logs |
| `revayat-io` | `rust/revayat-io` | Pure-Rust CBZ, CBR, PDF (R01 guards), folder, RTL DOCX |
| `revayat-vision` | `rust/revayat-vision` | Cleaning, `cosmic-text` typesetting with Vazir, Estedad and licensed workspace fonts, full-page prompt, strict QA |
| `revayat-tools` | `rust/revayat-tools` | MCP stdio/HTTP server, hosted HTTPS providers, Persian lint/lookup, installer, eval |
| `revayat-comic-cli` | `rust/revayat-comic-cli` | Unified binary `bin/revayat-comic` (`bin/revayat-comic.exe`) |
