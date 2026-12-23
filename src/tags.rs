use std::collections::BTreeMap;

use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Attrs {
    inner: BTreeMap<String, String>,
}

impl Attrs {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.inner
            .get(&key.to_ascii_lowercase())
            .map(String::as_str)
    }

    pub fn insert(&mut self, key: String, value: String) {
        self.inner.insert(key.to_ascii_lowercase(), value);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningTag<'a> {
    pub name: &'a str,
    pub attrs: Attrs,
    pub self_closing: bool,
    /// Byte offset immediately after the closing `>`.
    pub end: usize,
}

/// Parses an opening or self-closing XML/HTML tag starting at `input[start..]`,
/// where `input[start..]` must begin with `<`.
pub fn parse_opening_tag(input: &str, start: usize) -> Option<OpeningTag<'_>> {
    let bytes = input.as_bytes();
    if bytes.get(start) != Some(&b'<') {
        return None;
    }

    let mut i = start + 1;
    let first = *bytes.get(i)?;
    if !first.is_ascii_alphabetic() {
        return None;
    }

    let name_start = i;
    while i < bytes.len()
        && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'-')
    {
        i += 1;
    }
    let name = &input[name_start..i];

    // Next character after tag name must be whitespace, `/`, or `>`.
    let mut attrs = Attrs::default();
    let mut self_closing = false;

    loop {
        while i < bytes.len() && is_ws_byte_or_nbsp(input, i) {
            i += input[i..].chars().next().map_or(1, char::len_utf8);
        }

        let b = *bytes.get(i)?;
        if b == b'>' {
            i += 1;
            break;
        }
        if b == b'/' {
            if bytes.get(i + 1) == Some(&b'>') {
                self_closing = true;
                i += 2;
                break;
            }
            return None;
        }

        // Attribute name
        if !b.is_ascii_alphabetic() && b != b'_' && b != b':' {
            return None;
        }
        let attr_start = i;
        while i < bytes.len()
            && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'-' | b':'))
        {
            i += 1;
        }
        let attr_name = &input[attr_start..i];

        while i < bytes.len() && is_ws_byte_or_nbsp(input, i) {
            i += input[i..].chars().next().map_or(1, char::len_utf8);
        }

        if bytes.get(i) != Some(&b'=') {
            // Boolean attribute (e.g., allowfullscreen)
            attrs.insert(attr_name.to_owned(), String::new());
            continue;
        }
        i += 1; // skip '='

        while i < bytes.len() && is_ws_byte_or_nbsp(input, i) {
            i += input[i..].chars().next().map_or(1, char::len_utf8);
        }

        let quote = *bytes.get(i)?;
        let value = if quote == b'"' || quote == b'\'' {
            i += 1;
            let mut val = String::new();
            let mut closed = false;
            while i < bytes.len() {
                let ch = input[i..].chars().next()?;
                if ch == '\\' {
                    let next_idx = i + ch.len_utf8();
                    if let Some(escaped) = input.get(next_idx..).and_then(|s| s.chars().next())
                        && (escaped == quote as char || escaped == '\\')
                    {
                        val.push(escaped);
                        i = next_idx + escaped.len_utf8();
                        continue;
                    }
                }
                if ch == quote as char {
                    i += ch.len_utf8();
                    closed = true;
                    break;
                }
                val.push(ch);
                i += ch.len_utf8();
            }
            if !closed {
                return None;
            }
            unescape_html(&val)
        } else {
            // Unquoted attribute value
            let val_start = i;
            while i < bytes.len()
                && !is_ws_byte_or_nbsp(input, i)
                && bytes[i] != b'>'
                && !(bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'>'))
            {
                i += input[i..].chars().next().map_or(1, char::len_utf8);
            }
            unescape_html(&input[val_start..i])
        };

        attrs.insert(attr_name.to_owned(), value);
    }

    Some(OpeningTag {
        name,
        attrs,
        self_closing,
        end: i,
    })
}

/// Finds the matching closing tag `</name>` starting at or after `from`,
/// respecting nested `<name ...>` / `</name>` tags (case-insensitive).
/// Returns `(body_end_offset, after_close_tag_offset)`.
pub fn find_closing_tag(input: &str, from: usize, tag_name: &str) -> Option<(usize, usize)> {
    let mut depth = 1usize;
    let mut i = from;
    let bytes = input.as_bytes();

    while i < bytes.len() {
        let rel = memchr_lt(&bytes[i..])?;
        let pos = i + rel;

        if bytes.get(pos + 1) == Some(&b'/') {
            let name_start = pos + 2;
            let mut j = name_start;
            while j < bytes.len()
                && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_' || bytes[j] == b'-')
            {
                j += 1;
            }
            let found = &input[name_start..j];
            if found.eq_ignore_ascii_case(tag_name) {
                while j < bytes.len() && is_ws_byte_or_nbsp(input, j) {
                    j += input[j..].chars().next().map_or(1, char::len_utf8);
                }
                if bytes.get(j) == Some(&b'>') {
                    depth -= 1;
                    if depth == 0 {
                        return Some((pos, j + 1));
                    }
                    i = j + 1;
                    continue;
                }
            }
        } else if let Some(open) = parse_opening_tag(input, pos) {
            if open.name.eq_ignore_ascii_case(tag_name) && !open.self_closing {
                depth += 1;
            }
            i = open.end;
            continue;
        }

        i = pos + 1;
    }

    None
}

#[inline]
fn memchr_lt(haystack: &[u8]) -> Option<usize> {
    haystack.iter().position(|&b| b == b'<')
}

#[inline]
fn is_ws_byte_or_nbsp(input: &str, idx: usize) -> bool {
    let Some(ch) = input.get(idx..).and_then(|s| s.chars().next()) else {
        return false;
    };
    ch.is_ascii_whitespace() || ch == '\u{00a0}'
}

pub fn normalize_nbsp(input: &str) -> String {
    if input.contains('\u{00a0}') {
        input.replace('\u{00a0}', " ")
    } else {
        input.to_owned()
    }
}

pub fn unescape_html(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        if let Some(semi) = after.find(';') {
            let entity = &after[1..semi];
            let decoded = match entity {
                "quot" => Some('"'),
                "apos" | "#39" => Some('\''),
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "nbsp" => Some(' '),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &after[1..];
    }
    out.push_str(rest);
    out
}

/// Removes common leading whitespace across all non-empty lines and trims outer blank lines.
pub fn dedent_lines(body: &str) -> Vec<String> {
    let normalized = normalize_nbsp(body);
    let mut lines: Vec<&str> = normalized.lines().collect();

    while lines.first().is_some_and(|l| l.trim().is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }

    if lines.is_empty() {
        return Vec::new();
    }

    let min_indent = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.bytes().take_while(|b| *b == b' ' || *b == b'\t').count())
        .min()
        .unwrap_or(0);

    lines
        .into_iter()
        .map(|l| {
            if l.trim().is_empty() {
                String::new()
            } else {
                l[min_indent.min(l.len())..].to_owned()
            }
        })
        .collect()
}

pub fn format_callout(kind: &str, title: Option<&str>, body: &str) -> String {
    let kind_clean = kind.trim().to_ascii_lowercase();
    let kind_final = if kind_clean.is_empty() {
        "note"
    } else {
        kind_clean.as_str()
    };
    let title_clean = title.map(str::trim).filter(|s| !s.is_empty());

    let mut out = String::new();
    if let Some(t) = title_clean {
        out.push_str(&format!("> [!{kind_final}] {t}"));
    } else {
        out.push_str(&format!("> [!{kind_final}]"));
    }

    let lines = dedent_lines(body);
    for line in lines {
        out.push('\n');
        if line.is_empty() {
            out.push('>');
        } else {
            out.push_str("> ");
            out.push_str(&line);
        }
    }
    out
}

pub fn convert_callout(attrs: &Attrs, body: &str) -> String {
    let kind = attrs.get("type").unwrap_or("note");
    let title = attrs.get("title");
    format_callout(kind, title, body)
}

pub fn convert_steps(body: &str) -> String {
    let mut items: Vec<(Option<String>, Option<String>, String)> = Vec::new();
    let mut i = 0;

    while i < body.len() {
        let Some(rel) = memchr_lt(&body.as_bytes()[i..]) else {
            break;
        };
        let pos = i + rel;
        if let Some(open) = parse_opening_tag(body, pos) {
            if open.name.eq_ignore_ascii_case("Step") {
                let title = open.attrs.get("title").map(str::to_owned);
                let subtitle = open.attrs.get("subtitle").map(str::to_owned);
                if open.self_closing {
                    items.push((title, subtitle, String::new()));
                    i = open.end;
                    continue;
                }
                if let Some((body_end, after_close)) = find_closing_tag(body, open.end, open.name) {
                    items.push((title, subtitle, body[open.end..body_end].to_owned()));
                    i = after_close;
                    continue;
                }
            }
            i = open.end;
            continue;
        }
        i = pos + 1;
    }

    if items.is_empty() {
        return dedent_lines(body).join("\n");
    }

    let mut rendered = Vec::with_capacity(items.len());
    for (idx, (title, subtitle, step_body)) in items.into_iter().enumerate() {
        let num = idx + 1;
        let prefix = format!("{num}. ");
        let indent = " ".repeat(prefix.len());

        let header = match (
            title.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            subtitle.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        ) {
            (Some(t), Some(sub)) => format!("{prefix}**{t}** — *{}*", format_subtitle(sub)),
            (Some(t), None) => format!("{prefix}**{t}**"),
            (None, Some(sub)) => format!("{prefix}*{}*", format_subtitle(sub)),
            (None, None) => prefix.trim_end().to_owned(),
        };

        let mut block = header;
        let body_lines = dedent_lines(&step_body);
        for line in body_lines {
            block.push('\n');
            if !line.is_empty() {
                block.push_str(&indent);
                block.push_str(&line);
            }
        }
        rendered.push(block);
    }

    rendered.join("\n\n")
}

fn format_subtitle(sub: &str) -> String {
    if (sub.starts_with('/') || sub.contains('/')) && !sub.contains(' ') && !sub.starts_with('`') {
        format!("`{sub}`")
    } else {
        sub.to_owned()
    }
}

pub fn convert_elicitations(attrs: &Attrs, body: &str, strip: bool) -> String {
    if strip {
        return String::new();
    }

    let mut entries: Vec<(Option<String>, Option<String>)> = Vec::new();
    let mut i = 0;

    while i < body.len() {
        let Some(rel) = memchr_lt(&body.as_bytes()[i..]) else {
            break;
        };
        let pos = i + rel;
        if let Some(open) = parse_opening_tag(body, pos) {
            if open.name.eq_ignore_ascii_case("Elicitation") {
                let label = open.attrs.get("label").map(str::to_owned);
                let query = open.attrs.get("query").map(str::to_owned);
                if open.self_closing {
                    entries.push((label, query));
                    i = open.end;
                    continue;
                }
                if let Some((body_end, after_close)) = find_closing_tag(body, open.end, open.name) {
                    let inner = body[open.end..body_end].trim();
                    let final_query = query.or_else(|| {
                        if inner.is_empty() {
                            None
                        } else {
                            Some(inner.to_owned())
                        }
                    });
                    entries.push((label, final_query));
                    i = after_close;
                    continue;
                }
                entries.push((label, query));
                i = open.end;
                continue;
            }
            i = open.end;
            continue;
        }
        i = pos + 1;
    }

    let message = attrs
        .get("message")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Follow-up suggestions:");

    if entries.is_empty() {
        let fallback = dedent_lines(body).join("\n");
        if fallback.is_empty() {
            return String::new();
        }
        return format_callout("question", Some(message), &fallback);
    }

    let bullets: Vec<String> = entries
        .into_iter()
        .filter_map(|(label, query)| {
            let l = label.as_deref().map(str::trim).filter(|s| !s.is_empty());
            let q = query.as_deref().map(str::trim).filter(|s| !s.is_empty());
            match (l, q) {
                (Some(l), Some(q)) => Some(format!("- **{l}:** {q}")),
                (Some(l), None) => Some(format!("- **{l}**")),
                (None, Some(q)) => Some(format!("- {q}")),
                (None, None) => None,
            }
        })
        .collect();

    if bullets.is_empty() {
        return String::new();
    }

    format_callout("question", Some(message), &bullets.join("\n"))
}

pub fn convert_followup(attrs: &Attrs, body: &str, strip: bool) -> String {
    if strip {
        return String::new();
    }
    let query = attrs
        .get("query")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            let trimmed = body.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            }
        });

    match query {
        Some(q) => format_callout("question", Some("Follow-up"), &q),
        None => String::new(),
    }
}

pub fn convert_expansion(attrs: &Attrs, body: &str) -> String {
    let term = attrs.get("term").map(str::trim).filter(|s| !s.is_empty());
    let def = body.trim();
    match (term, def.is_empty()) {
        (Some(t), false) => format!("**{t}** *({def})*"),
        (Some(t), true) => format!("**{t}**"),
        (None, false) => format!("*({def})*"),
        (None, true) => String::new(),
    }
}

pub fn convert_entity_card(attrs: &Attrs) -> String {
    let title = attrs
        .get("title")
        .or_else(|| attrs.get("name"))
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let url = attrs
        .get("url")
        .map(unwrap_markdown_url)
        .filter(|s| !s.is_empty());

    match (title, url) {
        (Some(t), Some(u)) => format!("[**{t}**]({u})"),
        (Some(t), None) => format!("**{t}**"),
        (None, Some(u)) => format!("<{u}>"),
        (None, None) => String::new(),
    }
}

pub fn convert_product_comparison_table(attrs: &Attrs, body: &str) -> String {
    let title = attrs.get("title").map(str::trim).filter(|s| !s.is_empty());
    let trimmed = normalize_nbsp(body).trim().to_owned();

    let parsed: Result<Value, _> = serde_json::from_str(&trimmed);
    let table_md = match parsed {
        Ok(Value::Array(rows)) if !rows.is_empty() && rows.iter().all(Value::is_object) => {
            build_markdown_table(&rows)
        }
        _ => None,
    };

    match (title, table_md) {
        (Some(t), Some(tbl)) => format!("### {t}\n\n{tbl}"),
        (None, Some(tbl)) => tbl,
        (Some(t), None) => {
            if trimmed.is_empty() {
                format!("### {t}")
            } else {
                format_callout("info", Some(t), &format!("```json\n{trimmed}\n```"))
            }
        }
        (None, None) => {
            if trimmed.is_empty() {
                String::new()
            } else {
                format!("```json\n{trimmed}\n```")
            }
        }
    }
}

fn build_markdown_table(rows: &[Value]) -> Option<String> {
    const NAME_KEYS: &[&str] = &["display_name", "name", "title"];
    const SKIP_KEYS: &[&str] = &["product_id", "id", "entity_id"];

    let mut all_keys: Vec<String> = Vec::new();
    for row in rows {
        if let Some(obj) = row.as_object() {
            for k in obj.keys() {
                if !all_keys.contains(k) {
                    all_keys.push(k.clone());
                }
            }
        }
    }

    let mut columns: Vec<String> = Vec::new();
    // Primary name column first
    for &nk in NAME_KEYS {
        if let Some(found) = all_keys.iter().find(|k| k.eq_ignore_ascii_case(nk)) {
            columns.push(found.clone());
            break;
        }
    }
    for k in &all_keys {
        if columns.contains(k) {
            continue;
        }
        if SKIP_KEYS.iter().any(|s| k.eq_ignore_ascii_case(s)) {
            continue;
        }
        columns.push(k.clone());
    }
    if columns.is_empty() {
        columns = all_keys;
    }
    if columns.is_empty() {
        return None;
    }

    let header_labels: Vec<String> = columns.iter().map(|k| prettify_column_name(k)).collect();
    let sep: Vec<&str> = columns.iter().map(|_| "---").collect();

    let mut lines = Vec::with_capacity(rows.len() + 2);
    lines.push(format!("| {} |", header_labels.join(" | ")));
    lines.push(format!("| {} |", sep.join(" | ")));

    for row in rows {
        let obj = row.as_object()?;
        let cells: Vec<String> = columns
            .iter()
            .map(|col| match obj.get(col) {
                Some(v) => escape_table_cell(&json_value_to_string(v)),
                None => String::new(),
            })
            .collect();
        lines.push(format!("| {} |", cells.join(" | ")));
    }

    Some(lines.join("\n"))
}

fn prettify_column_name(key: &str) -> String {
    match key.to_ascii_lowercase().as_str() {
        "display_name" | "name" => "Item".to_owned(),
        "title" => "Title".to_owned(),
        _ => escape_table_cell(key),
    }
}

fn json_value_to_string(val: &Value) -> String {
    match val {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        Value::Array(arr) => arr
            .iter()
            .map(json_value_to_string)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        Value::Object(_) => val.to_string(),
    }
}

fn escape_table_cell(cell: &str) -> String {
    cell.trim()
        .replace('|', "\\|")
        .replace("\r\n", "<br>")
        .replace('\n', "<br>")
}

pub fn convert_image(attrs: &Attrs) -> String {
    let alt = attrs.get("alt").map(str::trim).unwrap_or("");
    let caption = attrs.get("caption").map(str::trim).unwrap_or("");
    let src = attrs.get("src").map(str::trim).unwrap_or("");

    let is_real_src = !src.is_empty()
        && !src.starts_with("image_agent_tag_")
        && (src.starts_with("http://")
            || src.starts_with("https://")
            || src.starts_with("./")
            || src.starts_with("../")
            || src.starts_with('/')
            || has_image_extension(src));

    if is_real_src {
        let mut out = format!("![{alt}]({src})");
        if !caption.is_empty() && caption != alt {
            out.push_str(&format!("\n*{caption}*"));
        }
        out
    } else {
        let desc = if !caption.is_empty() {
            caption
        } else if !alt.is_empty() {
            alt
        } else {
            "Image placeholder"
        };
        format_callout("info", Some("Image"), &format!("*{desc}*"))
    }
}

fn has_image_extension(path: &str) -> bool {
    let clean = path.split('?').next().unwrap_or(path).to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".webp", ".gif", ".svg", ".avif"]
        .iter()
        .any(|ext| clean.ends_with(ext))
}

pub fn convert_video(attrs: &Attrs) -> String {
    let query = attrs.get("query").map(str::trim).filter(|s| !s.is_empty());
    let title = attrs.get("title").map(str::trim).filter(|s| !s.is_empty());
    let source = attrs.get("source").map(str::trim).filter(|s| !s.is_empty());
    let url = attrs
        .get("url")
        .or_else(|| attrs.get("src"))
        .map(unwrap_markdown_url)
        .filter(|s| !s.is_empty());

    let heading = match source {
        Some(s) if s.eq_ignore_ascii_case("youtube") => "Video (YouTube)",
        Some(_) => "Video",
        None => "Video",
    };

    if let Some(u) = url {
        let label = title.or(query).unwrap_or(u.as_str());
        return format_callout("example", Some(heading), &format!("[{label}]({u})"));
    }

    if let (Some(q), Some(s)) = (query, source)
        && s.eq_ignore_ascii_case("youtube")
    {
        let encoded = encode_query_component(q);
        return format_callout(
            "example",
            Some(heading),
            &format!(
                "[Search YouTube: {q}](https://www.youtube.com/results?search_query={encoded})"
            ),
        );
    }

    let body = title.or(query).unwrap_or("Video placeholder");
    format_callout("example", Some(heading), body)
}

pub fn convert_iframe(attrs: &Attrs) -> String {
    let title = attrs.get("title").map(str::trim).filter(|s| !s.is_empty());
    let src = attrs
        .get("src")
        .map(unwrap_markdown_url)
        .filter(|s| !s.is_empty());

    let Some(src) = src else {
        return String::new();
    };

    if let Some(video_id) = extract_youtube_embed_id(&src) {
        let label = title.unwrap_or("YouTube Video");
        return format!("[{label}](https://www.youtube.com/watch?v={video_id})");
    }

    let label = title.unwrap_or("Embedded content");
    format!("[{label}]({src})")
}

pub fn convert_ugc_review(attrs: &Attrs) -> String {
    let review_type = attrs
        .get("review_type")
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let url = attrs
        .get("review_url")
        .or_else(|| attrs.get("url"))
        .map(unwrap_markdown_url)
        .filter(|s| !s.is_empty());

    match (review_type, url) {
        (Some(rt), Some(u)) => {
            format_callout("quote", Some("Review"), &format!("[View {rt} review]({u})"))
        }
        (None, Some(u)) => format_callout("quote", Some("Review"), &format!("[View review]({u})")),
        (Some(rt), None) => format_callout("quote", Some("Review"), &format!("{rt} review")),
        (None, None) => String::new(),
    }
}

/// Unwraps Gemini's occasional markdown-link-in-attribute format:
/// `[https://example.com](https://example.com)` -> `https://example.com`.
pub fn unwrap_markdown_url(raw: &str) -> String {
    let s = raw.trim();
    if let Some(rest) = s.strip_prefix('[')
        && let Some(mid) = rest.find("](")
        && let Some(url) = rest[mid + 2..].strip_suffix(')')
    {
        return url.trim().to_owned();
    }
    s.to_owned()
}

fn extract_youtube_embed_id(url: &str) -> Option<&str> {
    let after = url
        .split("youtube.com/embed/")
        .nth(1)
        .or_else(|| url.split("youtube-nocookie.com/embed/").nth(1))?;
    let id = after.split(['?', '&', '#', '/']).next()?;
    if id.is_empty() { None } else { Some(id) }
}

fn encode_query_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
