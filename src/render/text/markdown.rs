#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MdSpanKind {
    Normal,
    Bold,
    Italic,
    BoldItalic,
    Code,
    Link,
    Strike,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct MdSpan {
    pub(super) text: String,
    pub(super) kind: MdSpanKind,
}

fn push_md_span(out: &mut Vec<MdSpan>, text: &str, kind: MdSpanKind) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut() {
        if last.kind == kind {
            last.text.push_str(text);
            return;
        }
    }
    out.push(MdSpan {
        text: text.to_string(),
        kind,
    });
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric()
}

pub(super) fn parse_inline_markdown(input: &str) -> Vec<MdSpan> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut i = 0usize;
    let bytes = input.as_bytes();

    while i < bytes.len() {
        let rest = &input[i..];

        // Backslash escape
        if rest.starts_with('\\') && rest.len() > 1 {
            if let Some(next_ch) = rest[1..].chars().next() {
                if matches!(next_ch, '\\' | '*' | '_' | '`' | '~' | '[' | ']' | '#') {
                    buf.push(next_ch);
                    i += 1 + next_ch.len_utf8();
                    continue;
                }
            }
        }

        // Inline code `...`
        if let Some(after) = rest.strip_prefix('`') {
            if let Some(end) = after.find('`') {
                push_md_span(&mut out, &buf, MdSpanKind::Normal);
                buf.clear();
                let code = &after[..end];
                push_md_span(&mut out, code, MdSpanKind::Code);
                i += end + 2;
                continue;
            }
        }

        // Link [label](url)
        if let Some(after) = rest.strip_prefix('[') {
            if let Some(mid) = after.find("](") {
                let after_mid = &after[mid + 2..];
                if let Some(end) = after_mid.find(')') {
                    let label = &after[..mid];
                    let url = &after_mid[..end];
                    if !label.is_empty() && !url.contains('\n') {
                        push_md_span(&mut out, &buf, MdSpanKind::Normal);
                        buf.clear();
                        push_md_span(&mut out, label, MdSpanKind::Link);
                        i += 1 + mid + 2 + end + 1;
                        continue;
                    }
                }
            }
        }

        // ***bold italic***
        if let Some(after) = rest.strip_prefix("***") {
            if let Some(end) = after.find("***") {
                if end > 0 {
                    push_md_span(&mut out, &buf, MdSpanKind::Normal);
                    buf.clear();
                    push_md_span(&mut out, &after[..end], MdSpanKind::BoldItalic);
                    i += end + 6;
                    continue;
                }
            }
        }

        // **bold** or __bold__ (guard __ against snake_case identifiers like foo__bar__baz)
        let mut matched_bold = false;
        for delim in ["**", "__"] {
            if let Some(after) = rest.strip_prefix(delim) {
                if delim == "__" {
                    let prev_word = input[..i]
                        .chars()
                        .next_back()
                        .is_some_and(|c| c.is_alphanumeric() || c == '_');
                    if prev_word {
                        continue;
                    }
                }
                if let Some(end) = after.find(delim) {
                    let inner = &after[..end];
                    let next_ok = if delim == "__" {
                        after[end + 2..]
                            .chars()
                            .next()
                            .is_none_or(|c| !c.is_alphanumeric() && c != '_')
                    } else {
                        true
                    };
                    if !inner.is_empty() && !inner.starts_with(' ') && next_ok {
                        push_md_span(&mut out, &buf, MdSpanKind::Normal);
                        buf.clear();
                        push_md_span(&mut out, inner, MdSpanKind::Bold);
                        i += end + 4;
                        matched_bold = true;
                        break;
                    }
                }
            }
        }
        if matched_bold {
            continue;
        }

        // ~~strike~~
        if let Some(after) = rest.strip_prefix("~~") {
            if let Some(end) = after.find("~~") {
                if end > 0 {
                    push_md_span(&mut out, &buf, MdSpanKind::Normal);
                    buf.clear();
                    push_md_span(&mut out, &after[..end], MdSpanKind::Strike);
                    i += end + 4;
                    continue;
                }
            }
        }

        // *italic*
        if let Some(after) = rest.strip_prefix('*') {
            if !after.starts_with(' ') {
                if let Some(end) = after.find('*') {
                    let inner = &after[..end];
                    if !inner.is_empty() && !inner.starts_with(' ') && !inner.ends_with(' ') {
                        push_md_span(&mut out, &buf, MdSpanKind::Normal);
                        buf.clear();
                        push_md_span(&mut out, inner, MdSpanKind::Italic);
                        i += end + 2;
                        continue;
                    }
                }
            }
        }

        // _italic_ (guarded against snake_case identifiers like foo_bar_baz)
        if let Some(after) = rest.strip_prefix('_') {
            let prev_is_word = input[..i].chars().next_back().is_some_and(is_word_char);
            if !prev_is_word {
                if let Some(end) = after.find('_') {
                    let inner = &after[..end];
                    let next_idx = i + end + 2;
                    let next_is_word = input[next_idx..].chars().next().is_some_and(is_word_char);
                    if !inner.is_empty()
                        && !inner.starts_with(' ')
                        && !inner.ends_with(' ')
                        && !next_is_word
                    {
                        push_md_span(&mut out, &buf, MdSpanKind::Normal);
                        buf.clear();
                        push_md_span(&mut out, inner, MdSpanKind::Italic);
                        i = next_idx;
                        continue;
                    }
                }
            }
        }

        let ch = rest.chars().next().unwrap();
        buf.push(ch);
        i += ch.len_utf8();
    }

    push_md_span(&mut out, &buf, MdSpanKind::Normal);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum DialogBlock {
    TurnDivider(String),
    Heading {
        level: u8,
        text: String,
    },
    CodeBlock {
        lang: Option<String>,
        code: String,
    },
    Blockquote(String),
    HorizontalRule,
    Bullet {
        marker: String,
        indent: u8,
        text: String,
    },
    Paragraph(String),
}

fn parse_ordered_marker(trimmed: &str) -> Option<(String, &str)> {
    let mut digits_end = 0usize;
    for (i, ch) in trimmed.char_indices() {
        if ch.is_ascii_digit() {
            digits_end = i + 1;
        } else {
            break;
        }
    }
    if digits_end == 0 || digits_end > 3 {
        return None;
    }
    let rest = &trimmed[digits_end..];
    if let Some(after) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
        let marker = format!("{}.", &trimmed[..digits_end]);
        return Some((marker, after.trim()));
    }
    None
}

fn is_horizontal_rule(trimmed: &str) -> bool {
    let mut count = 0usize;
    let mut kind: Option<char> = None;
    for ch in trimmed.chars() {
        if ch == ' ' {
            continue;
        }
        if !matches!(ch, '-' | '*' | '_') {
            return false;
        }
        match kind {
            None => kind = Some(ch),
            Some(k) if k != ch => return false,
            _ => {}
        }
        count += 1;
    }
    count >= 3
}

fn is_standalone_section_label(trimmed: &str) -> Option<String> {
    if trimmed.len() > 48 || trimmed.chars().count() > 22 {
        return None;
    }
    if trimmed.starts_with('【') && trimmed.ends_with('】') && trimmed.chars().count() >= 3 {
        let inner = trimmed
            .trim_start_matches('【')
            .trim_end_matches('】')
            .trim();
        if !inner.is_empty() {
            return Some(inner.to_string());
        }
    }
    let bare = trimmed
        .strip_suffix('：')
        .or_else(|| trimmed.strip_suffix(':'))?
        .trim();
    if bare.is_empty() {
        return None;
    }
    let lower = bare.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "root cause"
            | "cause"
            | "reason"
            | "fix"
            | "fix steps"
            | "solution"
            | "steps"
            | "verify"
            | "verification"
            | "note"
            | "notes"
            | "summary"
            | "原因"
            | "根本原因"
            | "问题"
            | "問題"
            | "修复"
            | "修復"
            | "修复步骤"
            | "修復步驟"
            | "解决方案"
            | "解決方案"
            | "验证"
            | "驗證"
            | "建议"
            | "建議"
            | "说明"
            | "說明"
            | "修正手順"
            | "確認"
            | "注意点"
            | "注意"
    ) {
        Some(bare.to_string())
    } else {
        None
    }
}

pub(super) fn parse_markdown_blocks(text: &str) -> Vec<DialogBlock> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.lines().collect();
    let mut blocks = Vec::new();
    let mut i = 0usize;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // Fenced code block ```lang ... ```
        if let Some(after_fence) = trimmed.strip_prefix("```") {
            let lang_str = after_fence.split_whitespace().next().unwrap_or("");
            let lang = if lang_str.is_empty() {
                None
            } else {
                Some(lang_str.to_string())
            };
            i += 1;
            let mut code_lines = Vec::new();
            while i < lines.len() {
                if lines[i].trim().starts_with("```") {
                    i += 1;
                    break;
                }
                code_lines.push(lines[i]);
                i += 1;
            }
            let code = code_lines.join("\n").trim_end().to_string();
            if !code.is_empty() {
                blocks.push(DialogBlock::CodeBlock { lang, code });
            }
            continue;
        }

        // Horizontal rule
        if is_horizontal_rule(trimmed) {
            blocks.push(DialogBlock::HorizontalRule);
            i += 1;
            continue;
        }

        // Markdown heading (# .. ####)
        let hash_count = trimmed.bytes().take_while(|&b| b == b'#').count();
        if (1..=4).contains(&hash_count) && trimmed.as_bytes().get(hash_count) == Some(&b' ') {
            let h_text = trimmed[hash_count + 1..].trim().to_string();
            if !h_text.is_empty() {
                blocks.push(DialogBlock::Heading {
                    level: hash_count as u8,
                    text: h_text,
                });
            }
            i += 1;
            continue;
        }

        // Standalone section label (e.g. "原因：" or "【修复】")
        if let Some(label) = is_standalone_section_label(trimmed) {
            blocks.push(DialogBlock::Heading {
                level: 2,
                text: label,
            });
            i += 1;
            continue;
        }

        // Blockquote (> ...)
        if trimmed.starts_with('>') {
            let mut q_lines = Vec::new();
            while i < lines.len() {
                let qt = lines[i].trim();
                if let Some(rest) = qt.strip_prefix('>') {
                    let body = rest.trim();
                    if !body.is_empty() {
                        q_lines.push(body);
                    }
                    i += 1;
                } else {
                    break;
                }
            }
            if !q_lines.is_empty() {
                blocks.push(DialogBlock::Blockquote(q_lines.join(" ")));
            }
            continue;
        }

        // Unordered bullet (- , * , + , • )
        let leading_spaces = line.chars().take_while(|c| *c == ' ' || *c == '\t').count();
        let indent = if leading_spaces >= 2 { 1 } else { 0 };
        if let Some(body) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("+ "))
            .or_else(|| trimmed.strip_prefix("• "))
        {
            blocks.push(DialogBlock::Bullet {
                marker: "•".to_string(),
                indent,
                text: body.trim().to_string(),
            });
            i += 1;
            continue;
        }

        // Ordered list (1. , 2) )
        if let Some((marker, body)) = parse_ordered_marker(trimmed) {
            blocks.push(DialogBlock::Bullet {
                marker,
                indent,
                text: body.to_string(),
            });
            i += 1;
            continue;
        }

        // Paragraph: collect consecutive plain lines
        let mut p_lines = vec![trimmed];
        i += 1;
        while i < lines.len() {
            let next_raw = lines[i];
            let nt = next_raw.trim();
            let hc = nt.bytes().take_while(|&b| b == b'#').count();
            if nt.is_empty()
                || nt.starts_with("```")
                || nt.starts_with('>')
                || is_horizontal_rule(nt)
                || is_standalone_section_label(nt).is_some()
                || ((1..=4).contains(&hc) && nt.as_bytes().get(hc) == Some(&b' '))
                || nt.starts_with("- ")
                || nt.starts_with("* ")
                || nt.starts_with("+ ")
                || nt.starts_with("• ")
                || parse_ordered_marker(nt).is_some()
            {
                break;
            }
            p_lines.push(nt);
            i += 1;
        }
        blocks.push(DialogBlock::Paragraph(p_lines.join(" ")));
    }

    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn double_underscore_guards_snake_case_identifiers() {
        let spans = parse_inline_markdown("call foo__bar__baz and __bold__ now");
        assert!(spans
            .iter()
            .any(|s| s.kind == MdSpanKind::Bold && s.text == "bold"));
        assert!(!spans
            .iter()
            .any(|s| s.kind == MdSpanKind::Bold && s.text == "bar"));
    }
}
