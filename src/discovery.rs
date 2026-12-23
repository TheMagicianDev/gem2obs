use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result};
use globset::{GlobBuilder, GlobSetBuilder};
use walkdir::WalkDir;

/// Expands CLI inputs (explicit file paths, directories, and glob patterns) into a
/// deduplicated, sorted list of concrete file paths.
pub fn discover_files(inputs: &[String], extensions: &[String]) -> Result<Vec<PathBuf>> {
    let ext_set: BTreeSet<String> = extensions
        .iter()
        .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|e| !e.is_empty())
        .collect();

    let mut files = BTreeSet::new();

    for input in inputs {
        let expanded = expand_tilde(input);
        let path = Path::new(&expanded);

        // Literal path takes precedence over glob interpretation (important when filenames
        // contain `[` or `]` or spaces, which are common in Obsidian vaults!).
        if path.exists() {
            if path.is_file() {
                files.insert(canonical_or_clean(path));
            } else if path.is_dir() {
                walk_directory(path, &ext_set, &mut files);
            }
            continue;
        }

        if has_glob_meta(&expanded) {
            expand_glob(&expanded, &mut files)?;
        } else {
            anyhow::bail!("Path does not exist: {input}");
        }
    }

    Ok(files.into_iter().collect())
}

fn has_glob_meta(s: &str) -> bool {
    s.contains('*') || s.contains('?') || s.contains('[') || s.contains('{')
}

fn expand_tilde(input: &str) -> String {
    if let Some(rest) = input.strip_prefix("~/")
        && let Ok(home) = std::env::var("HOME")
    {
        return format!("{home}/{rest}");
    }
    input.to_owned()
}

fn canonical_or_clean(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn walk_directory(dir: &Path, ext_set: &BTreeSet<String>, out: &mut BTreeSet<PathBuf>) {
    for entry in WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| !is_hidden_dir(e))
        .filter_map(Result::ok)
    {
        if entry.file_type().is_file() && matches_extension(entry.path(), ext_set) {
            out.insert(canonical_or_clean(entry.path()));
        }
    }
}

fn is_hidden_dir(entry: &walkdir::DirEntry) -> bool {
    entry.depth() > 0
        && entry.file_type().is_dir()
        && entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with('.'))
}

fn matches_extension(path: &Path, ext_set: &BTreeSet<String>) -> bool {
    if ext_set.is_empty() {
        return true;
    }
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ext_set.contains(&e.to_ascii_lowercase()))
}

fn expand_glob(pattern: &str, out: &mut BTreeSet<PathBuf>) -> Result<()> {
    let base_dir = static_prefix_dir(Path::new(pattern));
    let normalized_pattern = normalize_pattern_for_base(pattern, &base_dir);

    let glob = GlobBuilder::new(&normalized_pattern)
        .literal_separator(true)
        .build()
        .with_context(|| format!("Invalid glob pattern: {pattern}"))?;

    let mut builder = GlobSetBuilder::new();
    builder.add(glob);
    let globset = builder
        .build()
        .with_context(|| format!("Failed to compile glob pattern: {pattern}"))?;

    if !base_dir.exists() {
        return Ok(());
    }

    let max_depth = if normalized_pattern.contains("**") {
        usize::MAX
    } else {
        normalized_pattern.matches('/').count() + 1
    };

    for entry in WalkDir::new(&base_dir)
        .max_depth(max_depth)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry.path().strip_prefix(&base_dir).unwrap_or(entry.path());
        if globset.is_match(rel) || globset.is_match(entry.path()) {
            out.insert(canonical_or_clean(entry.path()));
        }
    }

    Ok(())
}

/// Finds the longest leading directory path before any glob metacharacter.
fn static_prefix_dir(path: &Path) -> PathBuf {
    let mut prefix = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(p) => prefix.push(p.as_os_str()),
            Component::RootDir => prefix.push(comp.as_os_str()),
            Component::CurDir => prefix.push("."),
            Component::ParentDir => prefix.push(".."),
            Component::Normal(s) => {
                if s.to_str().is_some_and(has_glob_meta) {
                    break;
                }
                prefix.push(s);
            }
        }
    }
    if prefix.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        prefix
    }
}

fn normalize_pattern_for_base(pattern: &str, base: &Path) -> String {
    let base_str = base.to_string_lossy();
    if base_str == "." {
        return pattern.strip_prefix("./").unwrap_or(pattern).to_owned();
    }
    let trimmed_base = base_str.trim_end_matches('/');
    if let Some(rest) = pattern.strip_prefix(trimmed_base) {
        let rest = rest.trim_start_matches('/');
        if !rest.is_empty() {
            return rest.to_owned();
        }
    }
    pattern.to_owned()
}
