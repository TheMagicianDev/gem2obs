use std::fs;
use std::process::Command;

use gem2obs::discovery::discover_files;
use gem2obs::runner::RunOptions;
use gem2obs::{TransformOptions, run_on_files, transform_markdown};
use tempfile::TempDir;

const SAMPLE_INPUT: &str = include_str!("fixtures/gemini_full_sample.md");
const SAMPLE_EXPECTED: &str = include_str!("fixtures/gemini_full_expected.md");

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_gem2obs"))
}

#[test]
fn golden_fixture_matches_expected_output() {
    let result = transform_markdown(SAMPLE_INPUT, &TransformOptions::default());
    assert!(result.changed, "fixture should be modified");
    assert_eq!(result.content.as_ref(), SAMPLE_EXPECTED);
    assert!(result.stats.total() >= 15);
}

#[test]
fn transformation_is_idempotent() {
    let first = transform_markdown(SAMPLE_INPUT, &TransformOptions::default());
    let second = transform_markdown(&first.content, &TransformOptions::default());
    assert!(!second.changed, "second pass must make no changes");
    assert_eq!(second.stats.total(), 0);
    assert_eq!(second.content.as_ref(), first.content.as_ref());
}

#[test]
fn strip_elicitations_drops_followup_blocks() {
    let opts = TransformOptions {
        strip_elicitations: true,
    };
    let result = transform_markdown(SAMPLE_INPUT, &opts);
    assert!(result.changed);
    assert!(!result.content.contains("[!question]"));
    assert!(!result.content.contains("Water hardness chart"));
    assert!(!result.content.contains("silicone group head gasket?"));
    assert!(result.content.contains("> [!warning] Avoid Boiling Water"));
}

#[test]
fn preserves_code_blocks_inline_code_and_plain_markdown() {
    let input = "\
Check `<Callout type=\"warning\">` and ``<Steps>`` here.

```html
<Callout title=\"No\" type=\"tip\">Leave me</Callout>
```

~~~~md
<Elicitations message=\"No\">
  <Elicitation label=\"X\" query=\"Y\"/>
</Elicitations>
~~~~

Link: <https://example.com> and line<br>break.
";
    let result = transform_markdown(input, &TransformOptions::default());
    assert!(!result.changed);
    assert_eq!(result.content.as_ref(), input);
}

#[test]
fn preserves_crlf_line_endings() {
    let input =
        "Hello\r\n\r\n<Callout title=\"Heads Up\" type=\"note\">\r\n  Body text.\r\n</Callout>\r\n";
    let result = transform_markdown(input, &TransformOptions::default());
    assert!(result.changed);
    assert_eq!(
        result.content.as_ref(),
        "Hello\r\n\r\n> [!note] Heads Up\r\n> Body text.\r\n"
    );
}

#[test]
fn handles_malformed_comparison_table_json_without_data_loss() {
    let input = "<ProductComparisonTable title=\"Broken Table\">\nnot valid json\n</ProductComparisonTable>\n";
    let result = transform_markdown(input, &TransformOptions::default());
    assert!(result.changed);
    assert!(result.content.contains("> [!info] Broken Table"));
    assert!(result.content.contains("not valid json"));
}

#[test]
fn handles_html_entities_and_attribute_order_variants() {
    let input = "<Callout type='tip' title=\"Use &quot;care&quot; &amp; patience\">\n  Always verify.\n</Callout>\n";
    let result = transform_markdown(input, &TransformOptions::default());
    assert!(result.changed);
    assert_eq!(
        result.content.as_ref(),
        "> [!tip] Use \"care\" & patience\n> Always verify.\n"
    );
}

#[test]
fn parallel_glob_processing_updates_all_matching_files() {
    let dir = TempDir::new().unwrap();
    let nested = dir.path().join("sub").join("deep");
    let hidden = dir.path().join(".obsidian");
    fs::create_dir_all(&nested).unwrap();
    fs::create_dir_all(&hidden).unwrap();

    // Create 40 files with Gemini tags and 10 clean files.
    for i in 0..40 {
        let target_dir = if i % 2 == 0 { dir.path() } else { &nested };
        fs::write(target_dir.join(format!("note_{i:02}.md")), SAMPLE_INPUT).unwrap();
    }
    for i in 0..10 {
        fs::write(
            dir.path().join(format!("clean_{i:02}.md")),
            "# Clean Note\n\nNo tags.\n",
        )
        .unwrap();
    }
    // Hidden directory file should be skipped when walking directory.
    fs::write(hidden.join("internal.md"), SAMPLE_INPUT).unwrap();
    // Non-markdown file should not match `**/*.md`.
    fs::write(dir.path().join("ignore.txt"), SAMPLE_INPUT).unwrap();

    let glob_pattern = format!("{}/**/*.md", dir.path().display());
    let files = discover_files(&[glob_pattern], &["md".to_owned()]).unwrap();
    assert_eq!(files.len(), 51, "glob finds 40 + 10 + hidden if matched");

    // Directory walk skips hidden directories.
    let dir_files = discover_files(
        &[dir.path().to_string_lossy().into_owned()],
        &["md".to_owned()],
    )
    .unwrap();
    assert_eq!(dir_files.len(), 50);

    let report = run_on_files(
        &dir_files,
        &RunOptions {
            transform: TransformOptions::default(),
            dry_run: false,
            check: false,
            show_diff: false,
            jobs: Some(4),
        },
    )
    .unwrap();

    assert_eq!(report.summary.total_files, 50);
    assert_eq!(report.summary.changed_files, 40);
    assert_eq!(report.summary.unchanged_files, 10);
    assert_eq!(report.summary.error_files, 0);

    // Verify outputs and ensure no leftover temp files.
    assert_eq!(
        fs::read_to_string(dir.path().join("note_00.md")).unwrap(),
        SAMPLE_EXPECTED
    );
    assert_eq!(
        fs::read_to_string(nested.join("note_01.md")).unwrap(),
        SAMPLE_EXPECTED
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("ignore.txt")).unwrap(),
        SAMPLE_INPUT
    );
    assert_eq!(
        fs::read_to_string(hidden.join("internal.md")).unwrap(),
        SAMPLE_INPUT
    );
    for entry in fs::read_dir(dir.path()).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        assert!(
            !name.ends_with(".gem2obs.tmp"),
            "leftover temp file: {name}"
        );
    }
}

#[test]
fn cli_supports_literal_special_chars_check_dry_run_and_stdout() {
    let dir = TempDir::new().unwrap();
    let tricky = dir.path().join("Note [draft] + copy.md");
    fs::write(&tricky, SAMPLE_INPUT).unwrap();

    // --stdout does not modify the file and matches expected output.
    let out = bin().args(["--stdout"]).arg(&tricky).output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).unwrap(), SAMPLE_EXPECTED);
    assert_eq!(fs::read_to_string(&tricky).unwrap(), SAMPLE_INPUT);

    // --check returns exit code 1 when changes are needed, without writing.
    let check_dirty = bin()
        .args(["--check", "--diff"])
        .arg(&tricky)
        .output()
        .unwrap();
    assert_eq!(check_dirty.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&check_dirty.stdout).contains("would update"));
    assert_eq!(fs::read_to_string(&tricky).unwrap(), SAMPLE_INPUT);

    // --dry-run does not modify the file.
    let dry = bin().args(["--dry-run"]).arg(&tricky).output().unwrap();
    assert!(dry.status.success());
    assert_eq!(fs::read_to_string(&tricky).unwrap(), SAMPLE_INPUT);

    // Normal run updates the file in place.
    let run = bin().arg(&tricky).output().unwrap();
    assert!(run.status.success());
    assert_eq!(fs::read_to_string(&tricky).unwrap(), SAMPLE_EXPECTED);

    // Second --check exits 0 cleanly.
    let check_clean = bin().args(["--check", "-q"]).arg(&tricky).output().unwrap();
    assert_eq!(check_clean.status.code(), Some(0));
}
