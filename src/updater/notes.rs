#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseRichText {
    pub text: String,
    pub spans: Vec<RichSpan>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RichSpan {
    pub range: std::ops::Range<usize>,
    pub kind: RichSpanKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RichSpanKind {
    Bold,
    Italic,
    Strikethrough,
    Code,
    Link(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalloutKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
    Quote,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReleaseEntry {
    Paragraph(ReleaseRichText),
    Bullet {
        depth: u8,
        content: ReleaseRichText,
    },
    Callout {
        kind: CalloutKind,
        paragraphs: Vec<ReleaseRichText>,
    },
    CodeBlock(String),
}


/// Parses inline GitHub Markdown (`**bold**`, `__bold__`, `*italic*`, `***bold italic***`,
/// `~~strike~~`, `` `code` ``, `[label](https://...)`, and backslash escapes) into plain text plus
/// UTF-8 byte ranges suitable for GPUI `StyledText` / `InteractiveText`.
pub fn parse_rich_text(input: &str) -> ReleaseRichText {
    let mut text = String::with_capacity(input.len());
    let mut spans = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;

    fn find_closing(s: &str, from: usize, delim: &str) -> Option<usize> {
        let rest = s.get(from..)?;
        let mut search = 0;
        while let Some(pos) = rest[search..].find(delim) {
            let abs = from + search + pos;
            if abs > from {
                return Some(abs);
            }
            search += pos + delim.len();
        }
        None
    }

    fn push_styled(
        out: &mut String,
        spans: &mut Vec<RichSpan>,
        inner: &str,
        kind: RichSpanKind,
        recurse: bool,
    ) {
        let start = out.len();
        if recurse {
            let nested = parse_rich_text(inner);
            out.push_str(&nested.text);
            for mut sp in nested.spans {
                sp.range.start += start;
                sp.range.end += start;
                spans.push(sp);
            }
        } else {
            out.push_str(inner);
        }
        let end = out.len();
        if end > start {
            spans.push(RichSpan {
                range: start..end,
                kind,
            });
        }
    }

    while i < bytes.len() {
        // Backslash escape for punctuation.
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            let ch = input[i + 1..].chars().next().unwrap();
            if ch.is_ascii_punctuation() {
                text.push(ch);
                i += 1 + ch.len_utf8();
                continue;
            }
        }

        // Inline code: `...`
        if bytes[i] == b'`'
            && let Some(end) = find_closing(input, i + 1, "`")
        {
            push_styled(&mut text, &mut spans, &input[i + 1..end], RichSpanKind::Code, false);
            i = end + 1;
            continue;
        }

        // Inline link: [label](https://...)
        if bytes[i] == b'['
            && let Some(mid) = input[i + 1..].find("](").map(|p| i + 1 + p)
            && let Some(end) = input[mid + 2..].find(')').map(|p| mid + 2 + p)
        {
            let label = &input[i + 1..mid];
            let url = input[mid + 2..end].trim();
            if !label.is_empty() && url.starts_with("https://") {
                push_styled(
                    &mut text,
                    &mut spans,
                    label,
                    RichSpanKind::Link(url.to_string()),
                    true,
                );
                i = end + 1;
                continue;
            }
        }

        // Bold + italic: ***...***
        if input[i..].starts_with("***")
            && let Some(end) = find_closing(input, i + 3, "***")
        {
            let start = text.len();
            push_styled(&mut text, &mut spans, &input[i + 3..end], RichSpanKind::Bold, true);
            let finish = text.len();
            if finish > start {
                spans.push(RichSpan {
                    range: start..finish,
                    kind: RichSpanKind::Italic,
                });
            }
            i = end + 3;
            continue;
        }

        // Bold: **...** or __...__
        if input[i..].starts_with("**")
            && let Some(end) = find_closing(input, i + 2, "**")
        {
            push_styled(&mut text, &mut spans, &input[i + 2..end], RichSpanKind::Bold, true);
            i = end + 2;
            continue;
        }
        if input[i..].starts_with("__")
            && let Some(end) = find_closing(input, i + 2, "__")
        {
            push_styled(&mut text, &mut spans, &input[i + 2..end], RichSpanKind::Bold, true);
            i = end + 2;
            continue;
        }

        // Strikethrough: ~~...~~
        if input[i..].starts_with("~~")
            && let Some(end) = find_closing(input, i + 2, "~~")
        {
            push_styled(
                &mut text,
                &mut spans,
                &input[i + 2..end],
                RichSpanKind::Strikethrough,
                true,
            );
            i = end + 2;
            continue;
        }

        // Italic: *...* or word-bounded _..._
        if bytes[i] == b'*'
            && !input[i..].starts_with("* ")
            && let Some(end) = find_closing(input, i + 1, "*")
            && !input[end - 1..end].eq(" ")
        {
            push_styled(&mut text, &mut spans, &input[i + 1..end], RichSpanKind::Italic, true);
            i = end + 1;
            continue;
        }
        if bytes[i] == b'_' {
            let prev_is_word = input[..i]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric);
            if !prev_is_word
                && let Some(end) = find_closing(input, i + 1, "_")
            {
                let next_is_word = input[end + 1..]
                    .chars()
                    .next()
                    .is_some_and(char::is_alphanumeric);
                if !next_is_word && !input[end - 1..end].eq(" ") {
                    push_styled(
                        &mut text,
                        &mut spans,
                        &input[i + 1..end],
                        RichSpanKind::Italic,
                        true,
                    );
                    i = end + 1;
                    continue;
                }
            }
        }

        let ch = input[i..].chars().next().unwrap();
        text.push(ch);
        i += ch.len_utf8();
    }

    ReleaseRichText { text, spans }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseCategory {
    NewFeatures,
    Improvements,
    BugFixes,
    MinorChanges,
}

impl ReleaseCategory {
    pub const ALL: [Self; 4] = [
        Self::NewFeatures,
        Self::Improvements,
        Self::BugFixes,
        Self::MinorChanges,
    ];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CategorizedReleaseNotes {
    /// Short intro description, GitHub callout alerts, and quotes appearing before the first heading.
    pub intro: Vec<ReleaseEntry>,
    /// Non-empty category sections ordered as New Features, Improvements, Bug Fixes, Minor Changes.
    pub sections: Vec<(ReleaseCategory, Vec<ReleaseEntry>)>,
    /// Links and metadata from a `### Source` heading, rendered separately from change categories.
    pub source: Vec<ReleaseEntry>,
}

fn is_source_heading(raw: &str) -> bool {
    let s = raw.to_ascii_lowercase();
    let trimmed = s.trim_start_matches(|c: char| !c.is_ascii_alphanumeric());
    trimmed == "source" || trimmed.starts_with("source ") || trimmed.starts_with("source:")
}

fn classify_heading(raw: &str) -> Option<ReleaseCategory> {
    let s = raw.to_ascii_lowercase();
    if s.contains("bug") || s.contains("fix") || s.contains("crash") || s.contains("hotfix") {
        Some(ReleaseCategory::BugFixes)
    } else if s.contains("feature")
        || s.contains("highlight")
        || s.contains("added")
        || s.contains("what's new")
        || s.contains("whats new")
    {
        Some(ReleaseCategory::NewFeatures)
    } else if s.contains("improv")
        || s.contains("enhance")
        || s.contains("perf")
        || s.contains("optim")
        || s.contains("speed")
        || s.contains("polish")
        || s.contains("changed")
    {
        Some(ReleaseCategory::Improvements)
    } else if s.contains("minor")
        || s.contains("other")
        || s.contains("misc")
        || s.contains("chore")
        || s.contains("doc")
        || s.contains("refactor")
        || s.contains("internal")
        || s.contains("maintenance")
        || s.contains("cleanup")
    {
        Some(ReleaseCategory::MinorChanges)
    } else {
        None
    }
}

fn classify_bullet(raw: &str) -> ReleaseCategory {
    let s = raw.trim_start().to_ascii_lowercase();
    if s.starts_with("fix") || s.starts_with("resolved") || s.starts_with("crash") {
        ReleaseCategory::BugFixes
    } else if s.starts_with("feat") || s.starts_with("add") || s.starts_with("new ") {
        ReleaseCategory::NewFeatures
    } else if s.starts_with("improv")
        || s.starts_with("perf")
        || s.starts_with("speed")
        || s.starts_with("optim")
        || s.starts_with("enhance")
    {
        ReleaseCategory::Improvements
    } else {
        ReleaseCategory::MinorChanges
    }
}

fn category_index(cat: ReleaseCategory) -> usize {
    match cat {
        ReleaseCategory::NewFeatures => 0,
        ReleaseCategory::Improvements => 1,
        ReleaseCategory::BugFixes => 2,
        ReleaseCategory::MinorChanges => 3,
    }
}

fn parse_callout_tag(first_line: &str) -> Option<CalloutKind> {
    match first_line.trim().to_ascii_uppercase().as_str() {
        "[!NOTE]" => Some(CalloutKind::Note),
        "[!TIP]" => Some(CalloutKind::Tip),
        "[!IMPORTANT]" => Some(CalloutKind::Important),
        "[!WARNING]" => Some(CalloutKind::Warning),
        "[!CAUTION]" => Some(CalloutKind::Caution),
        _ => None,
    }
}

fn parse_bullet_line(raw: &str) -> Option<(u8, &str)> {
    let mut spaces = 0usize;
    let mut byte_idx = 0usize;
    for ch in raw.chars() {
        match ch {
            ' ' => {
                spaces += 1;
                byte_idx += 1;
            }
            '\t' => {
                spaces += 2;
                byte_idx += 1;
            }
            _ => break,
        }
    }
    let after = &raw[byte_idx..];
    let rest = after
        .strip_prefix("- ")
        .or_else(|| after.strip_prefix("* "))
        .or_else(|| after.strip_prefix("• "))?;
    let depth = (spaces / 2).min(4) as u8;
    Some((depth, rest.trim()))
}

fn flush_para(buf: &mut Vec<String>, target: &mut Vec<ReleaseEntry>) {
    if !buf.is_empty() {
        let joined = buf.join(" ");
        buf.clear();
        target.push(ReleaseEntry::Paragraph(parse_rich_text(&joined)));
    }
}

fn flush_quote(buf: &mut Vec<String>, target: &mut Vec<ReleaseEntry>) {
    if buf.is_empty() {
        return;
    }
    let mut kind = CalloutKind::Quote;
    let mut start_idx = 0;
    if let Some(detected) = parse_callout_tag(&buf[0]) {
        kind = detected;
        start_idx = 1;
    }
    let mut paragraphs = Vec::new();
    let mut cur = Vec::new();
    for line in &buf[start_idx..] {
        if line.trim().is_empty() {
            if !cur.is_empty() {
                paragraphs.push(parse_rich_text(&cur.join(" ")));
                cur.clear();
            }
        } else {
            cur.push(line.trim());
        }
    }
    if !cur.is_empty() {
        paragraphs.push(parse_rich_text(&cur.join(" ")));
    }
    buf.clear();
    if !paragraphs.is_empty() {
        target.push(ReleaseEntry::Callout { kind, paragraphs });
    }
}

/// Parses GitHub Releases markdown (intro description, GitHub callout alerts, 4 category headings,
/// nested bullet lists, fenced code blocks, rich inline formatting, and a separate `Source` section).
pub fn categorize_release_notes(body: &str) -> CategorizedReleaseNotes {
    let mut intro = Vec::new();
    let mut buckets: [Vec<ReleaseEntry>; 4] = Default::default();
    let mut source = Vec::new();
    let mut seen_heading = false;
    let mut in_source = false;
    let mut current_heading: Option<ReleaseCategory> = None;
    let mut last_bullet_cat: Option<ReleaseCategory> = None;

    let mut para_buf: Vec<String> = Vec::new();
    let mut quote_buf: Vec<String> = Vec::new();
    let mut in_code_fence = false;
    let mut code_lines: Vec<String> = Vec::new();

    let push_entry = |entry: ReleaseEntry,
                      seen_heading: bool,
                      in_source: bool,
                      current_heading: Option<ReleaseCategory>,
                      last_bullet_cat: Option<ReleaseCategory>,
                      intro: &mut Vec<ReleaseEntry>,
                      buckets: &mut [Vec<ReleaseEntry>; 4],
                      source: &mut Vec<ReleaseEntry>| {
        if in_source {
            source.push(entry);
        } else if !seen_heading {
            intro.push(entry);
        } else {
            let cat = current_heading
                .or(last_bullet_cat)
                .unwrap_or(ReleaseCategory::MinorChanges);
            buckets[category_index(cat)].push(entry);
        }
    };

    for raw_line in body.lines() {
        let trimmed = raw_line.trim();

        // Fenced code blocks: ```lang ... ```
        if trimmed.starts_with("```") {
            if in_code_fence {
                in_code_fence = false;
                let code = code_lines.join("\n");
                code_lines.clear();
                if !code.trim().is_empty() {
                    push_entry(
                        ReleaseEntry::CodeBlock(code),
                        seen_heading,
                        in_source,
                        current_heading,
                        last_bullet_cat,
                        &mut intro,
                        &mut buckets,
                        &mut source,
                    );
                }
            } else {
                let dest = if in_source {
                    &mut source
                } else if !seen_heading {
                    &mut intro
                } else {
                    &mut buckets[category_index(
                        current_heading
                            .or(last_bullet_cat)
                            .unwrap_or(ReleaseCategory::MinorChanges),
                    )]
                };
                flush_para(&mut para_buf, dest);
                flush_quote(&mut quote_buf, dest);
                in_code_fence = true;
            }
            continue;
        }
        if in_code_fence {
            code_lines.push(raw_line.to_string());
            continue;
        }

        // Blockquotes & GitHub alerts: > [!NOTE], > text
        if let Some(after_gt) = trimmed.strip_prefix('>') {
            let dest = if in_source {
                &mut source
            } else if !seen_heading {
                &mut intro
            } else {
                &mut buckets[category_index(
                    current_heading
                        .or(last_bullet_cat)
                        .unwrap_or(ReleaseCategory::MinorChanges),
                )]
            };
            flush_para(&mut para_buf, dest);
            let q = after_gt.strip_prefix(' ').unwrap_or(after_gt);
            quote_buf.push(q.to_string());
            continue;
        } else if !quote_buf.is_empty() {
            let dest = if in_source {
                &mut source
            } else if !seen_heading {
                &mut intro
            } else {
                &mut buckets[category_index(
                    current_heading
                        .or(last_bullet_cat)
                        .unwrap_or(ReleaseCategory::MinorChanges),
                )]
            };
            flush_quote(&mut quote_buf, dest);
        }

        if trimmed.is_empty() || trimmed.starts_with("<!--") {
            let dest = if in_source {
                &mut source
            } else if !seen_heading {
                &mut intro
            } else {
                &mut buckets[category_index(
                    current_heading
                        .or(last_bullet_cat)
                        .unwrap_or(ReleaseCategory::MinorChanges),
                )]
            };
            flush_para(&mut para_buf, dest);
            continue;
        }

        if trimmed.len() >= 3
            && (trimmed.chars().all(|c| c == '-' || c == ' ')
                || trimmed.chars().all(|c| c == '*' || c == ' '))
        {
            let dest = if in_source {
                &mut source
            } else if !seen_heading {
                &mut intro
            } else {
                &mut buckets[category_index(
                    current_heading
                        .or(last_bullet_cat)
                        .unwrap_or(ReleaseCategory::MinorChanges),
                )]
            };
            flush_para(&mut para_buf, dest);
            continue;
        }

        // Heading (# ... ######)
        let after_hashes = trimmed.trim_start_matches('#');
        if after_hashes.len() < trimmed.len() && after_hashes.starts_with(' ') {
            let dest = if in_source {
                &mut source
            } else if !seen_heading {
                &mut intro
            } else {
                &mut buckets[category_index(
                    current_heading
                        .or(last_bullet_cat)
                        .unwrap_or(ReleaseCategory::MinorChanges),
                )]
            };
            flush_para(&mut para_buf, dest);
            let heading_text = after_hashes.trim();
            seen_heading = true;
            current_heading = classify_heading(heading_text);
            in_source = current_heading.is_none() && is_source_heading(heading_text);
            last_bullet_cat = None;
            continue;
        }

        // Bullet (including nested sub-bullets)
        if let Some((depth, item_text)) = parse_bullet_line(raw_line) {
            if !item_text.is_empty() {
                let dest = if in_source {
                    &mut source
                } else if !seen_heading {
                    &mut intro
                } else {
                    &mut buckets[category_index(
                        current_heading
                            .or(last_bullet_cat)
                            .unwrap_or(ReleaseCategory::MinorChanges),
                    )]
                };
                flush_para(&mut para_buf, dest);
                let content = parse_rich_text(item_text);
                if in_source {
                    source.push(ReleaseEntry::Bullet { depth, content });
                } else {
                    let cat = if depth > 0 {
                        last_bullet_cat
                            .or(current_heading)
                            .unwrap_or(ReleaseCategory::MinorChanges)
                    } else {
                        current_heading.unwrap_or_else(|| classify_bullet(&content.text))
                    };
                    last_bullet_cat = Some(cat);
                    buckets[category_index(cat)].push(ReleaseEntry::Bullet { depth, content });
                }
            }
            continue;
        }

        // Regular paragraph line (joins wrapped lines in a paragraph cleanly)
        para_buf.push(trimmed.to_string());
    }

    let final_dest = if in_source {
        &mut source
    } else if !seen_heading {
        &mut intro
    } else {
        &mut buckets[category_index(
            current_heading
                .or(last_bullet_cat)
                .unwrap_or(ReleaseCategory::MinorChanges),
        )]
    };
    flush_quote(&mut quote_buf, final_dest);
    flush_para(&mut para_buf, final_dest);

    let mut sections = Vec::new();
    for (idx, cat) in ReleaseCategory::ALL.into_iter().enumerate() {
        if !buckets[idx].is_empty() {
            sections.push((cat, std::mem::take(&mut buckets[idx])));
        }
    }

    CategorizedReleaseNotes {
        intro,
        sections,
        source,
    }
}

