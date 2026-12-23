use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use rayon::prelude::*;

use crate::transform::{TransformOptions, TransformStats, transform_markdown};

#[derive(Debug, Clone)]
pub struct RunOptions {
    pub transform: TransformOptions,
    pub dry_run: bool,
    pub check: bool,
    pub show_diff: bool,
    pub jobs: Option<usize>,
}

#[derive(Debug)]
pub struct FileOutcome {
    pub path: PathBuf,
    pub changed: bool,
    pub stats: TransformStats,
    pub diff: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Default)]
pub struct RunSummary {
    pub total_files: usize,
    pub changed_files: usize,
    pub unchanged_files: usize,
    pub error_files: usize,
    pub stats: TransformStats,
}

#[derive(Debug)]
pub struct RunReport {
    pub outcomes: Vec<FileOutcome>,
    pub summary: RunSummary,
}

pub fn run_on_files(files: &[PathBuf], opts: &RunOptions) -> Result<RunReport> {
    let process = || -> Vec<FileOutcome> {
        files
            .par_iter()
            .map(|path| process_one_file(path, opts))
            .collect()
    };

    let outcomes = if let Some(jobs) = opts.jobs {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(jobs.max(1))
            .build()
            .context("Failed to create rayon thread pool")?;
        pool.install(process)
    } else {
        process()
    };

    let mut summary = RunSummary {
        total_files: outcomes.len(),
        ..Default::default()
    };

    for outcome in &outcomes {
        if outcome.error.is_some() {
            summary.error_files += 1;
        } else if outcome.changed {
            summary.changed_files += 1;
            summary.stats.merge(&outcome.stats);
        } else {
            summary.unchanged_files += 1;
        }
    }

    Ok(RunReport { outcomes, summary })
}

fn process_one_file(path: &Path, opts: &RunOptions) -> FileOutcome {
    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) => {
            return FileOutcome {
                path: path.to_path_buf(),
                changed: false,
                stats: TransformStats::default(),
                diff: None,
                error: Some(format!("read failed: {e}")),
            };
        }
    };

    let result = transform_markdown(&content, &opts.transform);
    if !result.changed {
        return FileOutcome {
            path: path.to_path_buf(),
            changed: false,
            stats: result.stats,
            diff: None,
            error: None,
        };
    }

    let diff = if opts.show_diff {
        Some(render_simple_diff(path, &content, &result.content))
    } else {
        None
    };

    if !opts.dry_run
        && !opts.check
        && let Err(e) = atomic_write(path, result.content.as_bytes())
    {
        return FileOutcome {
            path: path.to_path_buf(),
            changed: true,
            stats: result.stats,
            diff,
            error: Some(format!("write failed: {e}")),
        };
    }

    FileOutcome {
        path: path.to_path_buf(),
        changed: true,
        stats: result.stats,
        diff,
        error: None,
    }
}

/// Writes atomically via a sibling temporary file + rename so crashes never truncate notes.
fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("gem2obs");
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id();
    let tmp_path = parent.join(format!(".{file_name}.{pid}.{nonce}.gem2obs.tmp"));

    let existing_perms = fs::metadata(path).ok().map(|m| m.permissions());

    let write_res = (|| -> Result<()> {
        let mut file = File::create(&tmp_path)
            .with_context(|| format!("failed to create temp file {}", tmp_path.display()))?;
        file.write_all(bytes)?;
        file.sync_all()?;
        if let Some(perms) = existing_perms {
            let _ = fs::set_permissions(&tmp_path, perms);
        }
        fs::rename(&tmp_path, path).with_context(|| {
            format!(
                "failed to rename {} -> {}",
                tmp_path.display(),
                path.display()
            )
        })?;
        Ok(())
    })();

    if write_res.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    write_res
}

fn render_simple_diff(path: &Path, before: &str, after: &str) -> String {
    let old_lines: Vec<&str> = before.lines().collect();
    let new_lines: Vec<&str> = after.lines().collect();

    let mut out = format!("--- {}\n+++ {}\n", path.display(), path.display());
    let max_len = old_lines.len().max(new_lines.len());
    let mut prefix = 0;
    while prefix < old_lines.len().min(new_lines.len()) && old_lines[prefix] == new_lines[prefix] {
        prefix += 1;
    }

    let mut old_suffix = old_lines.len();
    let mut new_suffix = new_lines.len();
    while old_suffix > prefix
        && new_suffix > prefix
        && old_lines[old_suffix - 1] == new_lines[new_suffix - 1]
    {
        old_suffix -= 1;
        new_suffix -= 1;
    }

    if prefix == max_len && old_lines.len() == new_lines.len() {
        return out;
    }

    out.push_str(&format!(
        "@@ -{},{} +{},{} @@\n",
        prefix + 1,
        old_suffix - prefix,
        prefix + 1,
        new_suffix - prefix
    ));
    for line in &old_lines[prefix..old_suffix] {
        out.push('-');
        out.push_str(line);
        out.push('\n');
    }
    for line in &new_lines[prefix..new_suffix] {
        out.push('+');
        out.push_str(line);
        out.push('\n');
    }
    out
}
