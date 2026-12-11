# Legal-document fidelity spike

**Date:** 2026-12-11
**Decision:** **No-go** for production Ontario legal filing documents or as Linchpin's authoritative DOCX-to-PDF e-sign conversion path. It is promising for non-authoritative draft review, subject to a controlled-font follow-up.

## Scope and guardrails

This spike tested a private, local corpus of Ontario legal DOCX files. The corpus, rendered pages, PDFs, per-file results, names, and document text remain outside this repository. This report contains only aggregate results and anonymised observations.

The corpus combined DOCX files from two private local sources, excluded dependency directories, and SHA-256-deduplicated copies before testing. It was not committed or copied into this repository. The spike used the official `rust:1.95-bookworm` Docker image, did not add dependencies, and did not use LibreOffice or other GPL/LGPL/AGPL tools.

| Corpus category | Unique DOCX files |
| --- | ---: |
| Other legal material | 20 |
| Affidavit | 13 |
| Notice | 13 |
| Factum | 10 |
| Pleading | 8 |
| Form or requisition | 8 |
| Agreement | 7 |
| Order | 6 |
| Letter | 4 |
| **Total** | **89** |

## Method

1. Opened, laid out, rendered every page, saved, reopened, and compared the extracted text of each unique DOCX using `xtask docx-corpus`.
2. Compared WordCraft's laid-out page count with the stored page count in `docProps/app.xml` only where the document identified Microsoft Office Word as its producer. This is a pagination proxy, not a visual Word comparison.
3. Converted every file to PDF with strict mode enabled.
4. Visually reviewed 20 rendered pages from 16 representative documents, spanning agreements, court forms, affidavits, a factum, a pleading, a requisition, and correspondence.
5. Performed basic byte-level checks on three representative PDFs for embedded font programs, text mappings/operators, and AcroForm/widget markers. This proves only the checked output properties; it is not a PDF conformance or accessibility audit.

## Results

### Open, render, save, and reopen

| Measure | Result |
| --- | ---: |
| Files opened | 89/89 |
| Files saved and reopened | 89/89 |
| Text mismatches after round trip | 0 |
| Successful round-trip page-count deltas | 0 |
| Laid-out pages | 691 |
| Words processed | 88,094 |
| Render failures | 1 |

The sole failure was an internal page-count inconsistency in one long, non-court document: layout and inspection reported 16 pages, while rendering rejected requested page 16. It was not an open, save, reopen, timeout, or text-round-trip failure.

### Pagination against Word-produced metadata

Eighty-eight files had Microsoft Word producer metadata and a stored page count. The host did not have Times New Roman, Arial, Calibri, or Aptos installed, so these results are materially font-confounded.

| Comparison | Files | Share |
| --- | ---: | ---: |
| Exact page count | 25/88 | 28.4% |
| Within +/-1 page | 56/88 | 63.6% |
| More than +/-1 page | 32/88 | 36.4% |

Observed WordCraft-minus-stored-page deltas were 0, +1, +2, +3, +4, +5, and +31 pages. The result therefore does not establish filing-safe pagination.

### Strict DOCX-to-PDF conversion

| Measure | Result |
| --- | ---: |
| Strict PDF conversions accepted | 89/89 |
| Strict refusals or other conversion failures | 0 |
| Median conversion time | 38 ms/file |
| p95 conversion time | 105 ms/file |

Strict acceptance shows that the tested files did not trigger WordCraft's strict refusal checks. It does **not** establish Word-equivalent pagination or legal-form fidelity.

### Font substitution

Every conversion emitted at least one font-substitution warning:

| Requested font | Substitute reported by WordCraft | Files |
| --- | --- | ---: |
| Arial | Source Sans 3 | 88 |
| Times New Roman | Source Serif 4 | 42 |
| Calibri | DejaVu Sans | 3 |

Each warning says that the substitute measures differently and that lines and pages may not match Word. This is the principal limitation of this run; the substitutes are not evidence of metric compatibility.

### Visual sample

The 20 reviewed pages cover 16 documents. At document level, **13 were visually OK**, **3 had minor observations**, and **0 were visibly broken**. The sample retained readable text, court-caption structure, headings, ordinary tables, rules, signature lines, and form-like grids. The minor observations were unresolved/cached table-of-contents-style field results on two related contents-page renders and one dense layout requiring a page-by-page Word oracle before acceptance. Those observations were not attributed to WordCraft without a Word-rendered comparator.

### PDF properties spot check

All three checked PDFs contained embedded font-program markers and `ToUnicode` mappings with text-showing operators, supporting the limited conclusion that ordinary text was embedded/selectable in those samples. None contained `/AcroForm` or `/Widget` markers. This is consistent with a static PDF exporter, not an e-sign form-field producer.

## E-sign extension assessment

The current PDF path already has an annotation seam: `crates/pdf/src/export.rs` emits annotations, `crates/pdf/src/exporter/nav.rs` constructs link annotations, and `crates/pdf/src/exporter.rs` attaches their structure tags. This supports links today, but the spike found no PDF form widgets. A signing path would require an explicit, separately qualified implementation for signature fields/widgets, appearance, coordinate anchoring after pagination, signing-service integration, and verification. It should not be inferred from successful static-PDF conversion.

## Ranked gaps before reconsidering adoption

1. **Font and pagination control (blocking).** Ship licensed/approved metric-compatible fonts in the execution environment, then rerun against Word page images and page counts. Current substitutions affect all files.
2. **Word visual oracle (blocking).** Compare representative page images against Word output, with an agreed tolerance and manual review of captions, forms, tables, footers, and signature pages. Stored metadata is only a proxy.
3. **Renderer page-count invariant (blocking).** Diagnose the one case where layout exposed a page the renderer could not render; require `info`, layout, PDF export, and page rendering to agree.
4. **E-sign widgets and signature placement (blocking for this use case).** Add and qualify AcroForm/signature-field generation or retain a dedicated signing system after static conversion.
5. **Field-result qualification.** Test TOCs, references, bookmarks, cross-references, and update policies against legal filing templates; cached or unresolved field output is unacceptable in a final filing PDF.

## Recommendation

Do not replace Linchpin's production legal-document conversion or e-sign flow with WordCraft from this spike. The engine successfully processed the corpus and strict conversion was fast, but pagination divergence and universal non-metric font substitution make the output unsuitable for authoritative filing and execution documents.

It may be reconsidered for controlled, non-authoritative preview or draft conversion after a second spike that supplies approved fonts, uses Word-rendered page-image comparison, fixes the page-count/render mismatch, and separately proves the required e-sign workflow.

## Reproduction outline

All inputs and outputs below must stay in an approved private temporary directory; do not commit corpus files or generated artifacts.

```sh
# Build only in the official Rust 1.95 image; mount private corpus and temporary target/cache.
docker run --rm \
  -v "$PWD:/src:ro" -v "$CORPUS_DIR:/work/corpus:ro" \
  -v "$TARGET_DIR:/target" -v "$CARGO_DIR:/cargo" \
  -e CARGO_TARGET_DIR=/target -e CARGO_HOME=/cargo \
  rust:1.95-bookworm \
  /usr/local/rustup/toolchains/1.95.0-x86_64-unknown-linux-gnu/bin/cargo \
  build --release -p wordcraft-cli

# Run the corpus round-trip/render harness and strict PDF conversion from the private workspace.
xtask docx-corpus --dir /work/corpus --out /work/outputs/corpus.json \
  --all-pages --timeout 120 --cli /target/release/wordcraft-cli
wordcraft-cli convert --strict INPUT.docx OUTPUT.pdf
```

The commands are an outline, not a claim that they reproduce private corpus selection or the aggregation script. Reuse the same SHA-256 deduplication, producer-metadata filter, font inventory, and anonymisation rules before comparing results.
