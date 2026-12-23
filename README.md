# gem2obs

A fast, parallel CLI that converts Gemini chat export XML/HTML tags into clean, native **Obsidian Markdown**.

When you export Gemini conversations to Markdown (for example with AI Chat Exporter), custom interface tags like `<Callout>`, `<Steps>`, `<Sequence>`, and `<ElicitationsGroup>` do not render properly in Obsidian. `gem2obs` scans your files in parallel and rewrites only those tags while leaving the rest of your notes untouched.

## Installation

### Homebrew (macOS & Linux)

```sh
brew install TheMagicianDev/tap/gem2obs
```

### Install Script (macOS & Linux)

Downloads the prebuilt release binary for your OS and CPU architecture (`arm64` / `x86_64`), verifies its SHA-256 checksum, and installs `gem2obs` into `~/.local/bin`:

```sh
curl -fsSL https://raw.githubusercontent.com/TheMagicianDev/gem2obs/main/install.sh | sh
```

To install a specific version or choose a different directory:

```sh
curl -fsSL https://raw.githubusercontent.com/TheMagicianDev/gem2obs/main/install.sh | sh -s -- --version v0.1.0 --dir /usr/local/bin
```

### Windows Installer (PowerShell)

Downloads the prebuilt `.zip` archive for your architecture (`x86_64` / `ARM64`), verifies its SHA-256 checksum, installs `gem2obs.exe` into `%LOCALAPPDATA%\gem2obs\bin`, and adds it to your user `PATH`:

```powershell
irm https://raw.githubusercontent.com/TheMagicianDev/gem2obs/main/install.ps1 | iex
```

### Manual Download

1. Download the archive for your platform from the [Releases](https://github.com/TheMagicianDev/gem2obs/releases) page:
   - **macOS (Apple Silicon):** `gem2obs-<tag>-aarch64-apple-darwin.tar.gz`
   - **macOS (Intel):** `gem2obs-<tag>-x86_64-apple-darwin.tar.gz`
   - **Linux (x86_64):** `gem2obs-<tag>-x86_64-unknown-linux-gnu.tar.gz`
   - **Linux (ARM64):** `gem2obs-<tag>-aarch64-unknown-linux-gnu.tar.gz`
   - **Windows (x86_64):** `gem2obs-<tag>-x86_64-pc-windows-msvc.zip`
   - **Windows (ARM64):** `gem2obs-<tag>-aarch64-pc-windows-msvc.zip`
2. Verify the checksum and install the binary:

```sh
# macOS
shasum -a 256 -c SHA256SUMS.txt --ignore-missing
# Linux
sha256sum -c SHA256SUMS.txt --ignore-missing

tar -xzf gem2obs-<tag>-<target>.tar.gz
install -m 755 gem2obs-<tag>-<target>/gem2obs ~/.local/bin/gem2obs
```

```powershell
# Windows (PowerShell)
Get-FileHash .\gem2obs-<tag>-<target>.zip -Algorithm SHA256
# Compare with SHA256SUMS.txt, then extract gem2obs.exe to a folder on your PATH.
Expand-Archive .\gem2obs-<tag>-<target>.zip -DestinationPath .
```

### Build from Source

Requires Rust (stable):

```sh
cargo install --git https://github.com/TheMagicianDev/gem2obs
```

## Quick Start

Always preview changes first with `--dry-run --diff` if you are running against an existing vault:

```sh
# Preview changes on a single note
gem2obs --dry-run --diff "notes/my-gemini-note.md"

# Convert a single note in place
gem2obs "notes/my-gemini-note.md"

# Recursively convert a folder (processes .md files, skips hidden folders like .obsidian)
gem2obs "MyVault/+ Inbox"

# Convert files matching a glob pattern (quote globs so gem2obs expands them)
gem2obs "MyVault/**/*.md"

# Drop follow-up suggestion blocks instead of turning them into callouts
gem2obs --strip-elicitations "MyVault/**/*.md"

# Check mode: exit 1 if any file needs conversion (does not modify files)
gem2obs --check "MyVault/**/*.md"

# Print the converted output to stdout without modifying the file
gem2obs --stdout "notes/sample.md"
```

## Options

```text
-n, --dry-run              Preview what would change without writing files
-c, --check                Exit 1 if any file would be modified (does not write files)
-d, --diff                 Print a line-by-line diff preview for modified files
-o, --stdout               Write transformed output to stdout (single input file only)
    --strip-elicitations   Drop <ElicitationsGroup>/<Elicitations>/<FollowUp> blocks
-j, --jobs <N>             Number of worker threads (default: all logical CPUs)
    --ext <EXT>            Extensions to include when walking directories [default: md]
-q, --quiet                Only print changed files and errors
-h, --help                 Print help
-V, --version              Print version
```

## Supported Conversions

| Gemini Tag | Obsidian Output |
| :--- | :--- |
| `<Callout type="..." title="...">` | `> [!type] title` callout |
| `<Steps>` / `<Sequence>` + `<Step title="..." subtitle="...">` | Numbered Markdown list with bold titles, italicized subtitles, and indented bodies |
| `<ElicitationsGroup>` / `<Elicitations>` + `<Elicitation>` | `> [!question]` callout with bulleted follow-up prompts (or removed with `--strip-elicitations`) |
| `<FollowUp query="..."/>` | `> [!question] Follow-up` callout (or removed with `--strip-elicitations`) |
| `<Expansion term="X">definition</Expansion>` | `**X** *(definition)*` |
| `<EntityCard title="..." url="..."/>` | `**title**` or `[**title**](url)` |
| `<ProductComparisonTable title="...">JSON</ProductComparisonTable>` | `### title` + Markdown table (falls back to fenced JSON if malformed) |
| `<Image alt="..." caption="..." src="..."/>` | `![alt](src)` for real URLs/paths, or `> [!info] Image` for placeholder tags |
| `<Video query="..." source="youtube"/>` | `> [!example] Video (YouTube)` with clickable link or YouTube search URL |
| `<Carousel>...</Carousel>` | Unwraps and transforms inner media/review elements |
| `<UgcReview review_type="..." review_url="..."/>` | `> [!quote] Review` with unwrapped clickable link |
| `<iframe title="..." src="https://www.youtube.com/embed/...">` | `[title](https://www.youtube.com/watch?v=...)` |
| `{/* JSX comments */}` | Removed cleanly outside code blocks |

## Safety Guarantees

- **Code stays untouched:** Ignores everything inside fenced code blocks (```` ``` ```` and `~~~`) and inline code spans (`` `...` ``).
- **Standard Markdown preserved:** Keeps autolinks (`<https://...>`) and `<br>` tags in tables as-is.
- **Clean list parsing:** Normalizes non-breaking spaces (`\u{00a0}`) emitted by chat exporters.
- **Safe writes:** Writes to a sibling temporary file and atomically renames it into place so crashes never truncate notes.
- **Line endings preserved:** Keeps existing `LF` or `CRLF` endings unchanged.
- **Idempotent:** Running `gem2obs` twice on the same file makes zero changes the second time.
- **Fast on large vaults:** Uses a zero-allocation pre-scan to skip files without Gemini tags and processes matching files in parallel across all CPU cores.

## Exit Codes

| Code | Meaning |
| :--- | :--- |
| `0` | Success (or no files needed changes in `--check` mode) |
| `1` | One or more files would be modified (`--check` mode only) |
| `2` | Invalid arguments or file read/write errors |

## License

[MIT](LICENSE)
