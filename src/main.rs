use std::fs;
use std::io::{self, Write};
use std::process::ExitCode;

use anyhow::{Result, bail};
use clap::Parser;

use gem2obs::cli::Cli;
use gem2obs::discovery::discover_files;
use gem2obs::runner::{RunOptions, run_on_files};
use gem2obs::{TransformOptions, transform_markdown};

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    let files = discover_files(&cli.inputs, &cli.ext)?;

    if files.is_empty() {
        if !cli.quiet {
            eprintln!("No matching files found.");
        }
        return Ok(ExitCode::SUCCESS);
    }

    let transform_opts = TransformOptions {
        strip_elicitations: cli.strip_elicitations,
    };

    if cli.stdout {
        if files.len() != 1 {
            bail!(
                "--stdout requires exactly one input file (matched {})",
                files.len()
            );
        }
        let content = fs::read_to_string(&files[0])?;
        let result = transform_markdown(&content, &transform_opts);
        let mut stdout = io::stdout().lock();
        stdout.write_all(result.content.as_bytes())?;
        return Ok(ExitCode::SUCCESS);
    }

    let run_opts = RunOptions {
        transform: transform_opts,
        dry_run: cli.dry_run,
        check: cli.check,
        show_diff: cli.diff,
        jobs: cli.jobs,
    };

    let report = run_on_files(&files, &run_opts)?;

    let action = if cli.dry_run || cli.check {
        "would update"
    } else {
        "updated"
    };

    for outcome in &report.outcomes {
        if let Some(err) = &outcome.error {
            eprintln!("ERR  {} ({err})", outcome.path.display());
            continue;
        }
        if outcome.changed {
            let breakdown = outcome
                .stats
                .replacements
                .iter()
                .map(|(k, v)| format!("{k}:{v}"))
                .collect::<Vec<_>>()
                .join(", ");
            println!("{action:12} {} [{}]", outcome.path.display(), breakdown);
            if let Some(diff) = &outcome.diff {
                print!("{diff}");
            }
        }
    }

    if !cli.quiet {
        let s = &report.summary;
        eprintln!(
            "Done: {} scanned, {} {}, {} unchanged, {} errors ({} tags converted)",
            s.total_files,
            s.changed_files,
            action,
            s.unchanged_files,
            s.error_files,
            s.stats.total()
        );
    }

    if report.summary.error_files > 0 {
        return Ok(ExitCode::from(2));
    }
    if cli.check && report.summary.changed_files > 0 {
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
}
