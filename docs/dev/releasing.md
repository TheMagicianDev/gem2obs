# Development, CI & Releasing

Maintainer guide for building, testing, releasing, and automating Homebrew updates for `gem2obs`.

## Local Development

### Prerequisites

- Rust stable toolchain (with `rustfmt` and `clippy`)
- `sh` and `curl` (for testing `install.sh`)
- `ruby` (for validating workflow YAML and `Formula/gem2obs.rb`)

### Enable Local Git Hooks

Enable the version-controlled `pre-push` hook so formatting, `clippy`, and tests run automatically before every push (matching CI):

```sh
git config core.hooksPath .githooks
```

To bypass the hook in an emergency: `git push --no-verify`.

### Common Commands

```sh
# Format
cargo fmt --all
cargo fmt --all -- --check

# Lint (matches CI)
cargo clippy --locked --all-targets -- -D warnings

# Test
cargo test --locked

# Optimized release build (outputs target/release/gem2obs)
cargo build --release --locked

# Validate installer script
sh -n install.sh
./install.sh --help

# Validate GitHub Actions workflow YAML
ruby -ryaml -e 'Dir[".github/workflows/*.yml"].each { |f| YAML.load_file(f); puts "OK #{f}" }'
```

### Release Profile

`Cargo.toml` enables `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, and `strip = "symbols"` for fast runtime performance and small release binaries.

## Continuous Integration

[`.github/workflows/ci.yml`](../../.github/workflows/ci.yml) runs on every push to `main` and every pull request:

- **`lint`** (`ubuntu-latest`): `cargo fmt --all -- --check` and `cargo clippy --locked --all-targets -- -D warnings`.
- **`test`** (`ubuntu-latest`, `windows-latest`): `cargo test --locked`.

## Release Pipeline

[`.github/workflows/release.yml`](../../.github/workflows/release.yml) runs on `v*` tag pushes and supports manual `workflow_dispatch` runs (with a `tag` input).

### Jobs

1. **`verify`** — Confirms the tag version (`vX.Y.Z` without `v`) matches `version` in `Cargo.toml`, and runs `cargo test --locked`.
2. **`build`** — Builds release binaries and packages archives (containing the binary, `README.md`, and `LICENSE`) for:
   - `aarch64-apple-darwin` (`.tar.gz`, on `macos-latest`)
   - `x86_64-apple-darwin` (`.tar.gz`, cross-compiled on `macos-latest`)
   - `x86_64-unknown-linux-gnu` (`.tar.gz`, on `ubuntu-latest`)
   - `aarch64-unknown-linux-gnu` (`.tar.gz`, cross-compiled on `ubuntu-latest` with `gcc-aarch64-linux-gnu`)
   - `x86_64-pc-windows-msvc` (`.zip`, on `windows-latest`)
   - `aarch64-pc-windows-msvc` (`.zip`, cross-compiled on `windows-latest`)
3. **`release`** — Downloads all build artifacts, generates `SHA256SUMS.txt` covering all `.tar.gz` and `.zip` archives, and publishes/updates the GitHub Release via `softprops/action-gh-release@v3` with auto-generated release notes.
4. **`update-homebrew`** — Uses the `HOMEBREW_TAP_GITHUB_TOKEN` secret to check out `TheMagicianDev/homebrew-tap`, updates `version`, all 4 platform `url`s, and all 4 `sha256` values in `Formula/gem2obs.rb` from `SHA256SUMS.txt`, checks syntax with `ruby -c`, commits `gem2obs <tag>`, and pushes to `main`.

### One-Time Setup

1. Ensure the GitHub repository exists (`TheMagicianDev/gem2obs`).
2. Create a fine-grained GitHub PAT with **Contents: Read and write** access to `TheMagicianDev/homebrew-tap`.
3. Store that token as a repository secret on `TheMagicianDev/gem2obs` named:
   ```text
   HOMEBREW_TAP_GITHUB_TOKEN
   ```
   (Same secret name used by `TheMagicianDev/agyp`.)

### Cutting a Release

1. Bump `version` in `Cargo.toml` and update `Cargo.lock` (e.g., via `cargo check` or `cargo test`).
2. Commit the version bump cleanly (e.g., `chore: bump version to 0.2.0`).
3. Ensure CI is green on `main`.
4. Tag and push:
   ```sh
   git tag v0.2.0
   git push origin v0.2.0
   ```

To re-run the release workflow manually for an existing tag, trigger **Actions → Release → Run workflow** and pass the tag (e.g., `v0.2.0`).

## Installer Script Environment Variables

`install.sh` (macOS/Linux) and `install.ps1` (Windows) support these environment variables (useful for testing forks or CI):

| Variable | Default | Purpose |
| :--- | :--- | :--- |
| `GEM2OBS_REPO` | `TheMagicianDev/gem2obs` | GitHub `owner/repo` to fetch releases from |
| `GEM2OBS_VERSION` | *(latest release)* | Pin a specific release tag (`--version` / `-Version`) |
| `GEM2OBS_INSTALL_DIR` | `$HOME/.local/bin` / `%LOCALAPPDATA%\gem2obs\bin` | Destination directory (`--dir` / `-InstallDir`) |

## Troubleshooting

- **`Tag version (...) does not match Cargo.toml version (...)`:** Make sure the pushed tag (minus `v`) matches `package.version` in `Cargo.toml`.
- **`Missing HOMEBREW_TAP_GITHUB_TOKEN repository secret`:** Add the secret under **Settings → Secrets and variables → Actions** in `TheMagicianDev/gem2obs`, then re-run the failed job.
- **`url/sha256 block not found` in `update-homebrew`:** Verify `Formula/gem2obs.rb` in `TheMagicianDev/homebrew-tap` still has the expected `url` and `sha256` line pair for each of the 4 target triples.
