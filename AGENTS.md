# Agent Guidelines (`gem2obs`)

Instructions for AI coding agents working in this repository.

## Project Context

`gem2obs` is a fast, parallel Rust CLI that converts Gemini chat export XML/HTML tags into native Obsidian Markdown.

Before making non-trivial changes, consult:

- [docs/dev/architecture.md](docs/dev/architecture.md) — module layout, parser invariants, and how to add new tag converters.
- [docs/dev/releasing.md](docs/dev/releasing.md) — CI checks, release pipeline, Homebrew tap automation, and installer details.

## Documentation Separation

- Keep [README.md](README.md) strictly **user-facing** (installation, CLI usage, supported conversions, safety guarantees, exit codes).
- Put contributor, maintainer, architecture, CI, and release documentation under `docs/dev/`.
- Do not add maintainer notes, secret setup steps, or internal test-fixture details to `README.md`.

## Core Invariants (Never Break These)

1. **Never touch code blocks or inline code:** Tags inside ` ``` ` / `~~~` fences or `` `...` `` spans must remain byte-for-byte unchanged.
2. **Preserve standard Markdown:** Never alter autolinks (`<https://...>`, `<http://...>`, `<mailto:...>`) or `<br>` tags.
3. **Preserve idempotency:** Transforming already-transformed output must report `changed == false` and `stats.total() == 0`.
4. **Preserve line endings:** Maintain `CRLF` vs `LF` endings as found in the input.
5. **Atomic writes only:** File modifications in `src/runner.rs` must go through a sibling temp file + `rename` so notes cannot be truncated.
6. **Zero data loss on malformed payloads:** Unparseable `<ProductComparisonTable>` JSON or unknown tags must degrade gracefully rather than dropping content.
7. **No personal data in tests or fixtures:** Use synthetic sample content only in `tests/fixtures/` and unit tests.
8. **Minimal dependencies:** Prefer the hand-written single-pass scanner in `src/tags.rs` and `src/transform.rs` over adding `regex` or heavy XML dependencies unless clearly justified.
9. **Cross-platform paths:** Handle both `/` and `\` separators and check both `HOME` and `USERPROFILE` when resolving paths or home directories.

## Verification Commands

A `pre-push` hook lives at `.githooks/pre-push` (enable locally with `git config core.hooksPath .githooks`). It runs the same checks as CI before pushing.

Run all relevant checks before finishing a change (and before committing):

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

When modifying `install.sh`:

```sh
sh -n install.sh
./install.sh --help
```

When modifying `.github/workflows/*.yml`:

```sh
ruby -ryaml -e 'Dir[".github/workflows/*.yml"].each { |f| YAML.load_file(f); puts "OK #{f}" }'
```

When modifying `src/tags.rs` or `src/transform.rs`, add or update synthetic test cases in `tests/integration_tests.rs` and/or `tests/fixtures/`.

## Atomic Commit Guidelines

Make commits **atomic** so every commit is easy to review, bisect, and revert:

- **One logical change per commit.** Do not bundle a bug fix, a new tag converter, a refactor, and a docs update into the same commit.
- **Keep every commit self-contained and passing.** Each commit should compile and pass tests on its own.
- **Separate mechanical edits.** If formatting-only or file-move changes are large, commit them separately from behavioral changes.
- **Commit without GPG signing:** Always pass `--no-gpg-sign` when committing from agent environments (`git commit --no-gpg-sign -m "..."`), since isolated agent profiles do not have access to the user's GPG keyring.
- **Review your diff before committing.** Use `git status` and `git diff` (or `git diff --staged`) to confirm no stray files, debug prints, or unrelated edits slipped in.
- **Use Conventional Commit prefixes** with concise imperative subjects:
  - `feat:` — new tag converter, CLI flag, or user-visible capability
  - `fix:` — bug fix in parsing, discovery, rendering, or file writes
  - `refactor:` — internal restructuring with no behavior change
  - `test:` — new or updated fixtures and tests
  - `docs:` — `README.md`, `docs/dev/`, `agent.md`
  - `ci:` — GitHub Actions workflows or build scripts
  - `chore:` — dependency bumps, formatting, repo housekeeping

Examples of clean atomic commits:

- `feat: convert <Callout> blocks to native Obsidian callouts`
- `fix: preserve trailing newline when collapsing blank lines`
- `test: add CRLF and malformed comparison table test cases`
- `docs: split developer docs into docs/dev/`
- `ci: add Homebrew formula update job to release workflow`

# Dependencies

When picking any dependency, make sure it's the latest. Always check online for the latest version of a package and use that version.

## Safety Notes

- Never run `gem2obs` in-place against a user's personal Obsidian vault without explicit permission; use `--dry-run` for verification.
- Never commit secrets, tokens (e.g. `HOMEBREW_TAP_GITHUB_TOKEN`), or compiled binaries under `target/`.
- Do not change `Cargo.toml`'s `version` unless explicitly preparing a release, and ensure release tags (`vX.Y.Z`) match `Cargo.toml`.
