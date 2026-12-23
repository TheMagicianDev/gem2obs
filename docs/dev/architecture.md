# Architecture & Contributor Guide

This document explains how `gem2obs` is structured and how to extend it safely.

## Repository Layout

```text
gem2obs/
├── Cargo.toml                  # Crate metadata, dependencies, release profile
├── Cargo.lock                  # Locked dependency versions (always committed)
├── README.md                   # User-facing documentation
├── agent.md                    # Instructions for AI agents (including commit rules)
├── install.sh                  # Cross-platform POSIX installer fetching GitHub Releases
├── .github/workflows/
│   ├── ci.yml                  # fmt, clippy, and test checks on push/PR
│   └── release.yml             # Cross-platform release builds + Homebrew tap update
├── docs/dev/
│   ├── architecture.md         # This file
│   └── releasing.md            # Build, test, release, and tap automation guide
├── src/
│   ├── main.rs                 # CLI entry point, stdout/reporting, exit codes
│   ├── lib.rs                  # Public library exports used by main.rs and tests
│   ├── cli.rs                  # clap argument & flag definitions
│   ├── discovery.rs            # Literal path, directory walk, tilde & glob expansion
│   ├── runner.rs               # rayon parallel runner, atomic writes, diff rendering
│   ├── transform.rs            # Single-pass code-aware scanner & tag dispatcher
│   └── tags.rs                 # Attribute parser, helpers, and Obsidian converters
└── tests/
    ├── integration_tests.rs    # End-to-end, unit, parallelism, and CLI flag tests
    └── fixtures/
        ├── gemini_full_sample.md    # Synthetic Gemini export covering all supported tags
        └── gemini_full_expected.md  # Golden Obsidian Markdown output
```

## Processing Pipeline

1. **Discovery (`src/discovery.rs`)**
   - Expands `~/` prefixes.
   - Treats existing literal paths as highest priority before glob parsing (critical for Obsidian filenames containing `[`, `]`, or spaces).
   - Walks directories recursively while skipping hidden subdirectories (e.g. `.obsidian`, `.git`) and filtering by `--ext`.
   - Expands glob patterns using `globset` with `literal_separator(true)` starting from the longest static prefix directory.
   - Deduplicates and sorts all matched paths into a `BTreeSet<PathBuf>`.

2. **Parallel Execution (`src/runner.rs`)**
   - Processes files in parallel via `rayon` (`--jobs` optionally configures a dedicated thread pool).
   - Reads each file as UTF-8 and calls `transform_markdown`.
   - Skips writing when `changed == false`.
   - Writes modified files atomically via a sibling temp file + `sync_all` + permission preservation + `rename`, removing the temp file on failure.
   - Aggregates per-tag counts into `RunSummary`.

3. **Transformation (`src/transform.rs`)**
   - Fast zero-allocation pre-scan: returns `Cow::Borrowed(input)` immediately if neither `<` nor `{/*` appears in the file.
   - Normalizes `CRLF` to `LF` internally and restores `CRLF` on output if the input contained `CRLF`.
   - Tracks fenced code blocks (```` ``` ```` and `~~~`, length >= 3, up to 3 leading spaces per CommonMark) and inline code spans (matching exact backtick run lengths) to pass them through verbatim.
   - Strips JSX comments `{/* ... */}` and swallows empty lines left behind by line-only comments or stripped blocks.
   - Calls `try_transform_tag` for known Gemini tags (case-insensitive). Unknown tags pass through verbatim.
   - Collapses 2+ consecutive blank lines down to a single blank line without adding spurious trailing newlines.

4. **Tag Parsing & Converters (`src/tags.rs`)**
   - `parse_opening_tag`: Parses tag name, self-closing flag, and attributes (single-quoted, double-quoted, unquoted, boolean, escaped quotes, `\u{00a0}` whitespace, HTML entity decoding).
   - `find_closing_tag`: Matches `</name>` respecting nested tags of the same name.
   - `dedent_lines`: Converts `\u{00a0}` to ASCII spaces, trims outer blank lines, and strips common leading indentation.
   - Individual `convert_*` functions render clean Obsidian Markdown (callouts, numbered lists, Markdown tables via `serde_json`, links, etc.).

## Design Decisions

- **No `regex` dependency:** A direct byte/char scanner avoids backtracking, keeps compile times and binary size small (`~1.7M` stripped release build), and cleanly handles multi-line attributes containing brackets/parens (such as Gemini's `review_url="[https://...](https://...)"`).
- **Pre-scan fast path:** Most notes in a large Obsidian vault do not contain Gemini tags; skipping them immediately keeps full-vault runs fast.
- **No external XML parser:** Gemini exports mix Markdown, HTML, JSX comments, and non-strict XML fragments (`<br>`, unescaped Markdown syntax inside bodies). A targeted tag scanner handles only known Gemini components without corrupting surrounding Markdown.

## Adding a New Gemini Tag Converter

1. Add a `convert_<tag>(...) -> String` function in `src/tags.rs`.
2. Wire the lowercase tag name into `try_transform_tag` in `src/transform.rs`, recording it in `stats.record("<TagName>")`.
3. Add a synthetic example to `tests/fixtures/gemini_full_sample.md` and its expected output to `tests/fixtures/gemini_full_expected.md` (and edge-case tests in `tests/integration_tests.rs` if applicable).
4. Add a row to the Supported Conversions table in `README.md`.
5. Run:
   ```sh
   cargo fmt --all -- --check
   cargo clippy --locked --all-targets -- -D warnings
   cargo test --locked
   ```
6. Verify idempotency (running the converter twice produces `changed == false`).

## Test Suite Notes

All test data is synthetic (no personal notes or vault content). `tests/integration_tests.rs` covers:
- Golden fixture exact match (`gemini_full_sample.md` → `gemini_full_expected.md`)
- Transformation idempotency
- `--strip-elicitations`
- Fenced code blocks (backticks, 4-backtick fences, tildes), inline code spans, autolinks, and `<br>`
- `CRLF` line-ending preservation
- Malformed `<ProductComparisonTable>` JSON fallback
- HTML entity decoding and attribute ordering variations
- Parallel glob/directory discovery and atomic writes (40 dirty + 10 clean + hidden dir + non-`.md` files)
- CLI flags (`--stdout`, `--check`, `--dry-run`, `--diff`, `-q`) and filenames with `[ ]` and spaces
