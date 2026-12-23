# gem2obs

A fast, parallel Rust CLI that converts Gemini chat export XML/HTML tags into native **Obsidian Markdown**.

## Supported Conversions

| Gemini Tag                                                          | Obsidian Output                                                                                    |
| :------------------------------------------------------------------ | :------------------------------------------------------------------------------------------------- |
| `<Callout type="..." title="...">`                                  | `> [!type] title` callout                                                                          |
| `<Steps>` / `<Sequence>` + `<Step title="..." subtitle="...">`      | Numbered Markdown list with bold titles, italicized subtitles, and indented bodies                 |
| `<ElicitationsGroup>` / `<Elicitations>` + `<Elicitation>`          | `> [!question]` callout with bulleted follow-up prompts (or dropped with `--strip-elicitations`)   |
| `<FollowUp query="..."/>`                                           | `> [!question] Follow-up` callout (or dropped with `--strip-elicitations`)                         |
| `<Expansion term="X">def</Expansion>`                               | `**X** *(def)*`                                                                                    |
| `<EntityCard title="..." url="..."/>`                               | `**title**` or `[**title**](url)`                                                                  |
| `<ProductComparisonTable title="...">JSON</ProductComparisonTable>` | `### title` + Markdown table (falls back to fenced JSON if invalid)                                |
| `<Image alt="..." caption="..." src="..."/>`                        | `![alt](src)` for real URLs/paths, or `> [!info] Image` for placeholder tags (`image_agent_tag_*`) |
| `<Video query="..." source="youtube"/>`                             | `> [!example] Video (YouTube)` with clickable link or YouTube search URL                           |
| `<Carousel>...</Carousel>`                                          | Unwraps and transforms inner media/review elements                                                 |
| `<UgcReview review_type="..." review_url="..."/>`                   | `> [!quote] Review` with unwrapped clickable link                                                  |
| `<iframe title="..." src="https://www.youtube.com/embed/...">`      | `[title](https://www.youtube.com/watch?v=...)`                                                     |
| `{/* JSX comments */}`                                              | Removed cleanly outside code blocks                                                                |

## Safety Guarantees

- Leaves **fenced code blocks** (` ``` ` and `~~~`) and **inline code spans** (`` `...` ``) completely untouched.
- Preserves standard Markdown autolinks (`<https://...>`) and `<br>` tags in tables.
- Normalizes non-breaking spaces (`\u{00a0}`) emitted by chat exporters so Markdown lists parse properly.
- Skips files without potential tags via a fast zero-allocation pre-scan.
- Writes atomically via sibling temp file + rename so crashes never truncate notes.
- Preserves CRLF (`\r\n`) vs LF (`\n`) line endings.
- Completely **idempotent** (running twice causes zero changes).

## Installation

### Homebrew (macOS & Linux)

```sh
brew install TheMagicianDev/tap/gem2obs
```

### Quick Install Script (macOS & Linux)

Downloads the prebuilt release artifact matching your OS and architecture (`arm64` / `x86_64`), verifies its SHA-256 checksum, and installs `gem2obs` into `~/.local/bin`:

```sh
curl -fsSL https://raw.githubusercontent.com/TheMagicianDev/gem2obs/main/install.sh | sh
```

Install a specific version or custom directory:

```sh
curl -fsSL https://raw.githubusercontent.com/TheMagicianDev/gem2obs/main/install.sh | sh -s -- --version v0.1.0 --dir /usr/local/bin
```

If you fork or host this repository under a different GitHub owner, set `GEM2OBS_REPO="owner/repo"`.

### Manual Download from GitHub Releases

1. Download the archive for your platform from the [Releases](https://github.com/TheMagicianDev/gem2obs/releases) page:
   - macOS Apple Silicon: `gem2obs-<tag>-aarch64-apple-darwin.tar.gz`
   - macOS Intel: `gem2obs-<tag>-x86_64-apple-darwin.tar.gz`
   - Linux x86_64: `gem2obs-<tag>-x86_64-unknown-linux-gnu.tar.gz`
   - Linux ARM64: `gem2obs-<tag>-aarch64-unknown-linux-gnu.tar.gz`
2. Verify the checksum and extract:

```sh
# macOS
shasum -a 256 -c SHA256SUMS.txt --ignore-missing
# Linux
sha256sum -c SHA256SUMS.txt --ignore-missing

tar -xzf gem2obs-<tag>-<target>.tar.gz
install -m 755 gem2obs-<tag>-<target>/gem2obs ~/.local/bin/gem2obs
```

### Build from Source

```bash
cargo build --release
# Optional: install into ~/.cargo/bin
cargo install --path .
```

The optimized binary is written to `target/release/gem2obs`.

## Releasing

Releases are built and published automatically by [`.github/workflows/release.yml`](.github/workflows/release.yml) when you push a `v*` tag matching `version` in `Cargo.toml`:

```sh
# Ensure Cargo.toml version matches the tag (e.g. version = "0.1.0")
git tag v0.1.0
git push origin v0.1.0
```

This runs the test suite, builds release archives for macOS (`arm64` / `x86_64`) and Linux (`x86_64` / `arm64`), generates `SHA256SUMS.txt`, publishes a GitHub Release with auto-generated release notes, and updates [`Formula/gem2obs.rb`](https://github.com/TheMagicianDev/homebrew-tap/blob/main/Formula/gem2obs.rb) in `TheMagicianDev/homebrew-tap` (requires the `HOMEBREW_TAP_GITHUB_TOKEN` repository secret).

## Usage

```bash
# Single file (in-place)
gem2obs "notes/my-gemini-note.md"

# Preview changes with diff without modifying files
gem2obs --dry-run --diff "notes/*.md"

# Recursively process a glob in parallel (quote globs so gem2obs expands them)
gem2obs "vault/**/*.md"

# Process a directory (walks *.md recursively, skips hidden directories like .obsidian)
gem2obs "vault/+ Inbox"

# Drop follow-up elicitation blocks instead of converting them to callouts
gem2obs --strip-elicitations "vault/**/*.md"

# CI / pre-commit check mode (exit 1 if any file would change)
gem2obs --check "vault/**/*.md"

# Write transformed output to stdout (single file only)
gem2obs --stdout "notes/sample.md"
```

### Options

```text
-n, --dry-run              Preview what would change without writing files
-c, --check                Exit 1 if any file would be modified (does not write files)
-d, --diff                 Print a line-by-line diff preview for modified files
-o, --stdout               Write transformed output to stdout (single input file only)
    --strip-elicitations   Drop <ElicitationsGroup>/<Elicitations>/<FollowUp> blocks
-j, --jobs <N>             Number of worker threads (default: all logical CPUs)
    --ext <EXT>            Extensions to include when walking directories [default: md]
-q, --quiet                Only print changed files and errors
```

## Tests

```bash
cargo test
```

Integration tests use a synthetic sample fixture (`tests/fixtures/gemini_full_sample.md`) covering every supported tag, code-block preservation, CRLF preservation, idempotency, glob expansion, directory walking, parallel processing, and CLI flags.
