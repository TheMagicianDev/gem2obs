use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::tags::{
    convert_callout, convert_elicitations, convert_entity_card, convert_expansion,
    convert_followup, convert_iframe, convert_image, convert_product_comparison_table,
    convert_steps, convert_ugc_review, convert_video, find_closing_tag, parse_opening_tag,
};

#[derive(Debug, Clone, Default)]
pub struct TransformOptions {
    pub strip_elicitations: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TransformStats {
    pub replacements: BTreeMap<String, usize>,
}

impl TransformStats {
    pub fn record(&mut self, tag: &str) {
        *self.replacements.entry(tag.to_owned()).or_insert(0) += 1;
    }

    pub fn merge(&mut self, other: &TransformStats) {
        for (k, v) in &other.replacements {
            *self.replacements.entry(k.clone()).or_insert(0) += v;
        }
    }

    pub fn total(&self) -> usize {
        self.replacements.values().sum()
    }
}

#[derive(Debug, Clone)]
pub struct TransformResult<'a> {
    pub content: Cow<'a, str>,
    pub stats: TransformStats,
    pub changed: bool,
}

/// Transforms Gemini custom XML/HTML tags in `input` into native Obsidian Markdown.
/// Preserves fenced code blocks, inline code spans, standard Markdown autolinks, and
/// original line endings (`\n` vs `\r\n`).
pub fn transform_markdown<'a>(input: &'a str, opts: &TransformOptions) -> TransformResult<'a> {
    // Fast path: skip allocation entirely if no potential markers exist.
    if !input.contains('<') && !input.contains("{/*") {
        return TransformResult {
            content: Cow::Borrowed(input),
            stats: TransformStats::default(),
            changed: false,
        };
    }

    let is_crlf = input.contains("\r\n");
    let normalized: Cow<'a, str> = if is_crlf {
        Cow::Owned(input.replace("\r\n", "\n"))
    } else {
        Cow::Borrowed(input)
    };

    let mut stats = TransformStats::default();
    let transformed = transform_document(&normalized, opts, &mut stats);

    if stats.total() == 0 {
        return TransformResult {
            content: Cow::Borrowed(input),
            stats,
            changed: false,
        };
    }

    let cleaned = collapse_excess_blanks(&transformed);
    let final_output = if is_crlf {
        cleaned.replace('\n', "\r\n")
    } else {
        cleaned
    };

    let changed = final_output != input;
    TransformResult {
        content: Cow::Owned(final_output),
        stats,
        changed,
    }
}

fn transform_document(input: &str, opts: &TransformOptions, stats: &mut TransformStats) -> String {
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    let bytes = input.as_bytes();
    let mut at_line_start = true;
    let mut active_fence: Option<(u8, usize)> = None;

    while i < bytes.len() {
        // Check for fenced code block start/end at the beginning of a line.
        if at_line_start {
            let line_end = input[i..].find('\n').map_or(bytes.len(), |off| i + off + 1);
            let line = &input[i..line_end];

            if let Some((fence_char, fence_len)) = active_fence {
                out.push_str(line);
                if is_closing_fence(line, fence_char, fence_len) {
                    active_fence = None;
                }
                i = line_end;
                at_line_start = true;
                continue;
            } else if let Some((fc, fl)) = detect_opening_fence(line) {
                active_fence = Some((fc, fl));
                out.push_str(line);
                i = line_end;
                at_line_start = true;
                continue;
            }
        }

        // Preserve inline code spans verbatim (single or multi-backtick).
        if bytes[i] == b'`' {
            let run_len = bytes[i..].iter().take_while(|&&b| b == b'`').count();
            let search_from = i + run_len;
            if let Some(close_end) = find_closing_backticks(bytes, search_from, run_len) {
                let slice = &input[i..close_end];
                at_line_start = slice.ends_with('\n');
                out.push_str(slice);
                i = close_end;
                continue;
            }
            out.push_str(&input[i..i + run_len]);
            at_line_start = false;
            i += run_len;
            continue;
        }

        // JSX comments: {/* ... */}
        if bytes[i] == b'{'
            && bytes.get(i + 1) == Some(&b'/')
            && bytes.get(i + 2) == Some(&b'*')
            && let Some(rel_end) = input[i + 3..].find("*/}")
        {
            let comment_end = i + 3 + rel_end + 3;
            stats.record("JsxComment");

            // If this comment occupies the entire line (only whitespace before/after), swallow the line.
            if only_ws_before_on_line(&out) && only_ws_until_newline(input, comment_end) {
                trim_trailing_ws_on_current_line(&mut out);
                let mut next = comment_end;
                while next < bytes.len() && (bytes[next] == b' ' || bytes[next] == b'\t') {
                    next += 1;
                }
                if bytes.get(next) == Some(&b'\n') {
                    next += 1;
                    at_line_start = true;
                } else {
                    at_line_start = false;
                }
                i = next;
                continue;
            }

            i = comment_end;
            at_line_start = false;
            continue;
        }

        // Potential Gemini XML/HTML tag
        if bytes[i] == b'<'
            && let Some((replacement, next_pos)) = try_transform_tag(input, i, opts, stats)
        {
            if replacement.is_empty()
                && only_ws_before_on_line(&out)
                && only_ws_until_newline(input, next_pos)
            {
                // Swallow the empty line left by a stripped block tag.
                trim_trailing_ws_on_current_line(&mut out);
                let mut next = next_pos;
                while next < bytes.len() && (bytes[next] == b' ' || bytes[next] == b'\t') {
                    next += 1;
                }
                if bytes.get(next) == Some(&b'\n') {
                    next += 1;
                    at_line_start = true;
                }
                i = next;
                continue;
            }

            if !replacement.is_empty() {
                at_line_start = replacement.ends_with('\n');
                out.push_str(&replacement);
            } else {
                at_line_start = out.is_empty() || out.ends_with('\n');
            }
            i = next_pos;
            continue;
        }

        // Copy character verbatim
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        at_line_start = ch == '\n';
        i += ch.len_utf8();
    }

    out
}

fn try_transform_tag(
    input: &str,
    pos: usize,
    opts: &TransformOptions,
    stats: &mut TransformStats,
) -> Option<(String, usize)> {
    let open = parse_opening_tag(input, pos)?;
    let lower = open.name.to_ascii_lowercase();

    match lower.as_str() {
        "callout" => {
            if open.self_closing {
                stats.record("Callout");
                return Some((convert_callout(&open.attrs, ""), open.end));
            }
            let (body_end, after_close) = find_closing_tag(input, open.end, open.name)?;
            stats.record("Callout");
            Some((
                convert_callout(&open.attrs, &input[open.end..body_end]),
                after_close,
            ))
        }
        "steps" | "sequence" => {
            if open.self_closing {
                return None;
            }
            let (body_end, after_close) = find_closing_tag(input, open.end, open.name)?;
            let label = if lower == "steps" {
                "Steps"
            } else {
                "Sequence"
            };
            stats.record(label);
            Some((convert_steps(&input[open.end..body_end]), after_close))
        }
        "step" => {
            // Standalone <Step> outside <Steps>/<Sequence>
            if open.self_closing {
                return None;
            }
            let (body_end, after_close) = find_closing_tag(input, open.end, open.name)?;
            let _ = body_end;
            stats.record("Step");
            Some((convert_steps(&input[pos..after_close]), after_close))
        }
        "elicitationsgroup" | "elicitations" => {
            if open.self_closing {
                return None;
            }
            let (body_end, after_close) = find_closing_tag(input, open.end, open.name)?;
            let label = if lower == "elicitationsgroup" {
                "ElicitationsGroup"
            } else {
                "Elicitations"
            };
            stats.record(label);
            Some((
                convert_elicitations(
                    &open.attrs,
                    &input[open.end..body_end],
                    opts.strip_elicitations,
                ),
                after_close,
            ))
        }
        "followup" => {
            if open.self_closing {
                stats.record("FollowUp");
                return Some((
                    convert_followup(&open.attrs, "", opts.strip_elicitations),
                    open.end,
                ));
            }
            let (body_end, after_close) = find_closing_tag(input, open.end, open.name)?;
            stats.record("FollowUp");
            Some((
                convert_followup(
                    &open.attrs,
                    &input[open.end..body_end],
                    opts.strip_elicitations,
                ),
                after_close,
            ))
        }
        "expansion" => {
            if open.self_closing {
                stats.record("Expansion");
                return Some((convert_expansion(&open.attrs, ""), open.end));
            }
            let (body_end, after_close) = find_closing_tag(input, open.end, open.name)?;
            stats.record("Expansion");
            Some((
                convert_expansion(&open.attrs, &input[open.end..body_end]),
                after_close,
            ))
        }
        "entitycard" => {
            if open.self_closing {
                stats.record("EntityCard");
                return Some((convert_entity_card(&open.attrs), open.end));
            }
            if let Some((_body_end, after_close)) = find_closing_tag(input, open.end, open.name) {
                stats.record("EntityCard");
                return Some((convert_entity_card(&open.attrs), after_close));
            }
            None
        }
        "productcomparisontable" => {
            if open.self_closing {
                return None;
            }
            let (body_end, after_close) = find_closing_tag(input, open.end, open.name)?;
            stats.record("ProductComparisonTable");
            Some((
                convert_product_comparison_table(&open.attrs, &input[open.end..body_end]),
                after_close,
            ))
        }
        "carousel" => {
            if open.self_closing {
                return None;
            }
            let (body_end, after_close) = find_closing_tag(input, open.end, open.name)?;
            stats.record("Carousel");
            let inner_transformed = transform_document(&input[open.end..body_end], opts, stats);
            let cleaned = inner_transformed.trim().to_owned();
            Some((cleaned, after_close))
        }
        "image" => {
            if open.self_closing {
                stats.record("Image");
                return Some((convert_image(&open.attrs), open.end));
            }
            if let Some((_body_end, after_close)) = find_closing_tag(input, open.end, open.name) {
                stats.record("Image");
                return Some((convert_image(&open.attrs), after_close));
            }
            None
        }
        "video" => {
            if open.self_closing {
                stats.record("Video");
                return Some((convert_video(&open.attrs), open.end));
            }
            if let Some((_body_end, after_close)) = find_closing_tag(input, open.end, open.name) {
                stats.record("Video");
                return Some((convert_video(&open.attrs), after_close));
            }
            None
        }
        "ugcreview" => {
            if open.self_closing {
                stats.record("UgcReview");
                return Some((convert_ugc_review(&open.attrs), open.end));
            }
            if let Some((_body_end, after_close)) = find_closing_tag(input, open.end, open.name) {
                stats.record("UgcReview");
                return Some((convert_ugc_review(&open.attrs), after_close));
            }
            None
        }
        "iframe" => {
            if open.self_closing {
                stats.record("iframe");
                return Some((convert_iframe(&open.attrs), open.end));
            }
            if let Some((_body_end, after_close)) = find_closing_tag(input, open.end, open.name) {
                stats.record("iframe");
                return Some((convert_iframe(&open.attrs), after_close));
            }
            None
        }
        _ => None,
    }
}

fn detect_opening_fence(line: &str) -> Option<(u8, usize)> {
    let trimmed_leading = strip_up_to_3_spaces(line);
    let bytes = trimmed_leading.as_bytes();
    let &ch = bytes.first()?;
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let len = bytes.iter().take_while(|&&b| b == ch).count();
    if len < 3 {
        return None;
    }
    // Backtick fence info string cannot contain backticks.
    if ch == b'`' && bytes[len..].contains(&b'`') {
        return None;
    }
    Some((ch, len))
}

fn is_closing_fence(line: &str, fence_char: u8, fence_len: usize) -> bool {
    let trimmed_leading = strip_up_to_3_spaces(line);
    let bytes = trimmed_leading.as_bytes();
    let len = bytes.iter().take_while(|&&b| b == fence_char).count();
    len >= fence_len && trimmed_leading[len..].trim().is_empty()
}

fn strip_up_to_3_spaces(line: &str) -> &str {
    let mut s = line;
    for _ in 0..3 {
        if let Some(rest) = s.strip_prefix(' ') {
            s = rest;
        } else {
            break;
        }
    }
    s
}

fn find_closing_backticks(bytes: &[u8], from: usize, run_len: usize) -> Option<usize> {
    let mut i = from;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let found_len = bytes[i..].iter().take_while(|&&b| b == b'`').count();
            if found_len == run_len {
                return Some(i + found_len);
            }
            i += found_len;
        } else {
            i += 1;
        }
    }
    None
}

fn only_ws_before_on_line(out: &str) -> bool {
    let last_nl = out.rfind('\n').map_or(0, |i| i + 1);
    out[last_nl..].bytes().all(|b| b == b' ' || b == b'\t')
}

fn only_ws_until_newline(input: &str, from: usize) -> bool {
    for b in input.as_bytes()[from..].iter() {
        if *b == b'\n' {
            return true;
        }
        if *b != b' ' && *b != b'\t' {
            return false;
        }
    }
    true
}

fn trim_trailing_ws_on_current_line(out: &mut String) {
    while out.ends_with(' ') || out.ends_with('\t') {
        out.pop();
    }
}

fn collapse_excess_blanks(input: &str) -> String {
    let ends_with_nl = input.ends_with('\n');
    let body = if ends_with_nl {
        &input[..input.len() - 1]
    } else {
        input
    };

    let mut out = String::with_capacity(input.len());
    let mut consecutive_blanks = 0usize;

    for line in body.split('\n') {
        if line.is_empty() {
            consecutive_blanks += 1;
            if consecutive_blanks <= 1 {
                out.push('\n');
            }
        } else {
            consecutive_blanks = 0;
            out.push_str(line);
            out.push('\n');
        }
    }

    if !ends_with_nl && out.ends_with('\n') {
        out.pop();
    }
    while out.starts_with("\n\n") {
        out.remove(0);
    }
    out
}
