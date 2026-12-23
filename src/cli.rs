use clap::Parser;

#[derive(Debug, Clone, Parser)]
#[command(
    name = "gem2obs",
    version,
    about = "Convert Gemini exported XML/HTML tags into native Obsidian Markdown in parallel"
)]
pub struct Cli {
    /// Files, directories, or glob patterns to process (quote globs to prevent shell expansion)
    #[arg(required = true)]
    pub inputs: Vec<String>,

    /// Preview what would change without writing files
    #[arg(short = 'n', long)]
    pub dry_run: bool,

    /// Exit with status code 1 if any file would be modified (does not write files)
    #[arg(short = 'c', long)]
    pub check: bool,

    /// Print a line-by-line diff preview for modified files
    #[arg(short = 'd', long)]
    pub diff: bool,

    /// Write transformed output to stdout instead of modifying the file (single input file only)
    #[arg(short = 'o', long)]
    pub stdout: bool,

    /// Drop <ElicitationsGroup>/<Elicitations>/<FollowUp> blocks instead of converting to callouts
    #[arg(long)]
    pub strip_elicitations: bool,

    /// Number of worker threads for parallel processing (default: all logical CPUs)
    #[arg(short = 'j', long)]
    pub jobs: Option<usize>,

    /// File extension(s) to include when walking directories (comma-separated)
    #[arg(long, default_value = "md", value_delimiter = ',')]
    pub ext: Vec<String>,

    /// Only print changed files and errors
    #[arg(short = 'q', long)]
    pub quiet: bool,
}
