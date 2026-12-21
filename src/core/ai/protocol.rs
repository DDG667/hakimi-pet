use super::{AiReply, ChatMessage, ChatRole};
use crate::core::config::{url_matches_domain, AiProtocol};
use crate::core::mood::Mood;
use serde_json::{json, Value};
use std::str::FromStr;

fn bare_model_lower(model: &str) -> String {
    let lower = model.trim().to_ascii_lowercase();
    lower.rsplit('/').next().unwrap_or(&lower).to_string()
}

pub fn model_supports_temperature(model: &str) -> bool {
    let m = bare_model_lower(model);
    !(m == "o1"
        || m.starts_with("o1-")
        || m == "o3"
        || m.starts_with("o3-")
        || m.starts_with("o4-")
        || m == "gpt-5"
        || m.starts_with("gpt-5-")
        || m == "deepseek-reasoner"
        || m.starts_with("deepseek-r1")
        || m.starts_with("claude-haiku-5")
        || m.starts_with("claude-sonnet-5")
        || m.starts_with("claude-opus-5")
        || m.starts_with("claude-fable-")
        || m.starts_with("kimi-k3.1-pro")
        || m.starts_with("gemini-4-"))
}

pub fn model_uses_max_completion_tokens(model: &str) -> bool {
    let m = bare_model_lower(model);
    m == "o1"
        || m.starts_with("o1-")
        || m == "o3"
        || m.starts_with("o3-")
        || m.starts_with("o4-")
        || m == "gpt-5"
        || m.starts_with("gpt-5-")
}

fn split_url_query(url: &str) -> (&str, Option<&str>) {
    let no_frag = url.split('#').next().unwrap_or(url);
    match no_frag.split_once('?') {
        Some((path, query)) => (path.trim_end_matches('/'), Some(query)),
        None => (no_frag.trim_end_matches('/'), None),
    }
}

fn percent_encode_path_segment(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn format_url_with_query(path: &str, query: Option<&str>) -> String {
    let base = path.trim_end_matches('/');
    match query {
        Some(q) if !q.is_empty() => format!("{base}?{q}"),
        _ => base.to_string(),
    }
}

fn join_url_path(path: &str, suffix: &str, query: Option<&str>) -> String {
    let base = path.trim_end_matches('/');
    let suf = suffix.trim_start_matches('/');
    match query {
        Some(q) if !q.is_empty() => format!("{base}/{suf}?{q}"),
        _ => format!("{base}/{suf}"),
    }
}

pub(super) fn opencode_base_for_protocol(base_url: &str, proto: AiProtocol) -> Option<String> {
    let trimmed = base_url.trim().trim_end_matches('/');
    let lower = trimmed.to_ascii_lowercase();
    if !url_matches_domain(trimmed, "opencode.ai") {
        return None;
    }
    if lower.contains("chat/completions")
        || lower.ends_with("/responses")
        || lower.ends_with("/messages")
        || lower.contains(":generatecontent")
    {
        return None;
    }
    let is_go = lower.contains("opencode.ai/zen/go") || lower.contains("opencode.ai/inference/go");
    let root = if is_go {
        "https://opencode.ai/inference/go"
    } else {
        "https://opencode.ai/inference"
    };
    match proto {
        AiProtocol::OpenAi | AiProtocol::OpenAiResponses => Some(format!("{root}/openai/v1")),
        AiProtocol::Anthropic => Some(format!("{root}/anthropic/v1")),
        AiProtocol::Gemini => Some(format!("{root}/google/v1beta")),
        AiProtocol::Ollama => None,
    }
}

pub fn normalize_model_for_endpoint(base_url: &str, model: &str) -> String {
    let trimmed = model.trim();
    if url_matches_domain(base_url, "opencode.ai") {
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("opencode-go/") {
            return trimmed["opencode-go/".len()..].to_string();
        }
        if lower.starts_with("opencode/") {
            return trimmed["opencode/".len()..].to_string();
        }
    }
    trimmed.to_string()
}

pub fn chat_completions_url(base_url: &str) -> String {
    let trimmed = base_url.trim();
    let (path, query) = split_url_query(trimmed);
    if let Some(oc_base) = opencode_base_for_protocol(base_url, AiProtocol::OpenAi) {
        return join_url_path(&oc_base, "chat/completions", query);
    }
    if path.contains("chat/completions") {
        format_url_with_query(path, query)
    } else if path.is_empty() {
        "https://api.openai.com/v1/chat/completions".to_string()
    } else {
        join_url_path(path, "chat/completions", query)
    }
}

pub fn openai_responses_url(base_url: &str) -> String {
    let trimmed = base_url.trim();
    let (path, query) = split_url_query(trimmed);
    if let Some(oc_base) = opencode_base_for_protocol(base_url, AiProtocol::OpenAiResponses) {
        return join_url_path(&oc_base, "responses", query);
    }
    if path.ends_with("/responses") {
        format_url_with_query(path, query)
    } else if path.is_empty() {
        "https://api.openai.com/v1/responses".to_string()
    } else {
        join_url_path(path, "responses", query)
    }
}

pub fn anthropic_messages_url(base_url: &str) -> String {
    let trimmed = base_url.trim();
    let (path, query) = split_url_query(trimmed);
    if let Some(oc_base) = opencode_base_for_protocol(base_url, AiProtocol::Anthropic) {
        return join_url_path(&oc_base, "messages", query);
    }
    if path.ends_with("/messages") {
        format_url_with_query(path, query)
    } else if path.is_empty() {
        "https://api.anthropic.com/v1/messages".to_string()
    } else if path.ends_with("/v1") {
        join_url_path(path, "messages", query)
    } else {
        join_url_path(path, "v1/messages", query)
    }
}

pub fn gemini_generate_url(base_url: &str, model: &str) -> String {
    let trimmed = base_url.trim();
    let (path, query) = split_url_query(trimmed);
    if path.contains(":generateContent") {
        return format_url_with_query(path, query);
    }
    let m = normalize_model_for_endpoint(base_url, model);
    let m = m.trim_start_matches("models/");
    let encoded_m = percent_encode_path_segment(m);
    if let Some(oc_base) = opencode_base_for_protocol(base_url, AiProtocol::Gemini) {
        return join_url_path(
            &oc_base,
            &format!("models/{encoded_m}:generateContent"),
            query,
        );
    }
    if path.is_empty() {
        format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{encoded_m}:generateContent"
        )
    } else if path.ends_with("/v1beta") || path.ends_with("/v1") {
        join_url_path(path, &format!("models/{encoded_m}:generateContent"), query)
    } else {
        join_url_path(
            path,
            &format!("v1beta/models/{encoded_m}:generateContent"),
            query,
        )
    }
}

pub fn ollama_chat_url(base_url: &str) -> String {
    let trimmed = base_url.trim();
    let (path, query) = split_url_query(trimmed);
    if path.ends_with("/api/chat") {
        return format_url_with_query(path, query);
    }
    let root = path
        .strip_suffix("/v1")
        .unwrap_or(path)
        .trim_end_matches('/');
    if root.is_empty() {
        "http://127.0.0.1:11434/api/chat".to_string()
    } else {
        join_url_path(root, "api/chat", query)
    }
}

pub fn build_openai_messages(system: &str, history: &[ChatMessage], user: &str) -> Vec<Value> {
    let mut msgs = Vec::with_capacity(history.len() + 2);
    msgs.push(json!({ "role": "system", "content": system }));
    for h in history {
        let role = match h.role {
            ChatRole::User => "user",
            ChatRole::Assistant => "assistant",
        };
        msgs.push(json!({ "role": role, "content": h.content }));
    }
    msgs.push(json!({ "role": "user", "content": user }));
    msgs
}

pub fn build_responses_input(history: &[ChatMessage], user: &str) -> Value {
    if history.is_empty() {
        return Value::String(user.to_string());
    }
    let mut items = Vec::with_capacity(history.len() + 1);
    for h in history {
        let role = match h.role {
            ChatRole::User => "user",
            ChatRole::Assistant => "assistant",
        };
        items.push(json!({ "role": role, "content": h.content }));
    }
    items.push(json!({ "role": "user", "content": user }));
    Value::Array(items)
}

pub fn build_anthropic_messages(history: &[ChatMessage], user: &str) -> Vec<Value> {
    let mut merged: Vec<(&'static str, String)> = Vec::with_capacity(history.len() + 1);
    for h in history {
        let content = h.content.trim();
        if content.is_empty() {
            continue;
        }
        let role = match h.role {
            ChatRole::User => "user",
            ChatRole::Assistant => {
                if merged.is_empty() {
                    continue;
                }
                "assistant"
            }
        };
        if let Some((last_role, last_content)) = merged.last_mut() {
            if *last_role == role {
                last_content.push_str("\n\n");
                last_content.push_str(content);
                continue;
            }
        }
        merged.push((role, content.to_string()));
    }
    if let Some((last_role, last_content)) = merged.last_mut() {
        if *last_role == "user" {
            last_content.push_str("\n\n");
            last_content.push_str(user);
            return merged
                .into_iter()
                .map(|(role, content)| json!({ "role": role, "content": content }))
                .collect();
        }
    }
    merged.push(("user", user.to_string()));
    merged
        .into_iter()
        .map(|(role, content)| json!({ "role": role, "content": content }))
        .collect()
}

pub fn build_gemini_contents(history: &[ChatMessage], user: &str) -> Vec<Value> {
    let mut merged: Vec<(&'static str, String)> = Vec::with_capacity(history.len() + 1);
    for h in history {
        let content = h.content.trim();
        if content.is_empty() {
            continue;
        }
        let role = match h.role {
            ChatRole::User => "user",
            ChatRole::Assistant => {
                if merged.is_empty() {
                    continue;
                }
                "model"
            }
        };
        if let Some((last_role, last_content)) = merged.last_mut() {
            if *last_role == role {
                last_content.push_str("\n\n");
                last_content.push_str(content);
                continue;
            }
        }
        merged.push((role, content.to_string()));
    }
    if let Some((last_role, last_content)) = merged.last_mut() {
        if *last_role == "user" {
            last_content.push_str("\n\n");
            last_content.push_str(user);
            return merged
                .into_iter()
                .map(|(role, content)| {
                    json!({
                        "role": role,
                        "parts": [{ "text": content }]
                    })
                })
                .collect();
        }
    }
    merged.push(("user", user.to_string()));
    merged
        .into_iter()
        .map(|(role, content)| {
            json!({
                "role": role,
                "parts": [{ "text": content }]
            })
        })
        .collect()
}

fn strip_think_blocks(raw: &str) -> String {
    let mut current = raw.to_string();
    loop {
        let lower = current.to_ascii_lowercase();
        let Some(start) = lower.find("<think>") else {
            break;
        };
        if !current.is_char_boundary(start) {
            break;
        }
        let after_open = start + "<think>".len();
        if let Some(rel_end) = lower[after_open..].find("</think>") {
            let end = after_open + rel_end + "</think>".len();
            if current.is_char_boundary(end) {
                current = format!("{}{}", &current[..start], &current[end..]);
                continue;
            }
        }
        current.truncate(start);
        break;
    }
    current.trim().to_string()
}

fn strip_code_fence(s: &str) -> &str {
    let trimmed = s.trim();
    if !trimmed.starts_with("```") {
        return trimmed;
    }
    let after_first_line = match trimmed.find('\n') {
        Some(idx) => &trimmed[idx + 1..],
        None => return trimmed,
    };
    let body = after_first_line.trim();
    if let Some(stripped) = body.strip_suffix("```") {
        stripped.trim()
    } else {
        body
    }
}

pub(super) fn sanitize_bubble(raw: &str, max_chars: usize) -> String {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim();
    let count = trimmed.chars().count();
    if count <= max_chars {
        trimmed.to_string()
    } else {
        let mut out: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

pub(super) fn pick_first_str(val: &Value, keys: &[&str]) -> Option<String> {
    for &k in keys {
        if let Some(s) = val.get(k).and_then(|v| v.as_str()) {
            let t = s.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    None
}

fn token_looks_like_windows_path(tok: &str) -> bool {
    let b = tok.as_bytes();
    let drive = b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\';
    let unc = b.len() >= 3 && b[0] == b'\\' && b[1] == b'\\';
    drive || unc
}

pub(super) fn normalize_detail_text(raw: String) -> String {
    let s = raw.replace("\r\n", "\n").replace('\r', "\n");
    if !s.contains('\n') && s.contains("\\n") {
        let mut out = String::with_capacity(s.len());
        let bytes = s.as_bytes();
        let mut i = 0usize;
        let mut tok_start = 0usize;
        let mut in_win_path = false;
        while i < bytes.len() {
            if bytes[i].is_ascii_whitespace() {
                let ch = s[i..].chars().next().unwrap_or(' ');
                out.push(ch);
                i += ch.len_utf8();
                tok_start = i;
                in_win_path = false;
                continue;
            }
            if i == tok_start {
                let tok_end = s[i..].find(char::is_whitespace).map_or(s.len(), |d| i + d);
                in_win_path = token_looks_like_windows_path(&s[i..tok_end]);
            }
            if !in_win_path && i + 1 < bytes.len() && bytes[i] == b'\\' {
                let prev_is_bs = i > 0 && bytes[i - 1] == b'\\';
                let next = bytes[i + 1];
                if !prev_is_bs && next == b'n' {
                    out.push('\n');
                    i += 2;
                    continue;
                }
                if !prev_is_bs && next == b't' {
                    out.push_str("  ");
                    i += 2;
                    continue;
                }
            }
            let ch = s[i..].chars().next().unwrap_or('\0');
            out.push(ch);
            i += ch.len_utf8();
        }
        return out.trim().to_string();
    }
    s.trim().to_string()
}

pub fn parse_ai_reply(raw: &str, default_mood: Mood) -> AiReply {
    let no_think = strip_think_blocks(raw);
    let cleaned = strip_code_fence(&no_think);

    let parsed_json = serde_json::from_str::<Value>(cleaned).ok().or_else(|| {
        let start = cleaned.find('{')?;
        let end = cleaned.rfind('}')?;
        if start < end {
            serde_json::from_str::<Value>(&cleaned[start..=end]).ok()
        } else {
            None
        }
    });

    if let Some(val) = parsed_json {
        let mood = val
            .get("mood")
            .and_then(|v| v.as_str())
            .and_then(|s| Mood::from_str(s.trim()).ok())
            .unwrap_or(default_mood);
        let raw_bubble = pick_first_str(&val, &["bubble", "text", "reply", "message"]);
        let detail = pick_first_str(&val, &["detail", "answer", "explanation"])
            .map(normalize_detail_text)
            .filter(|s| !s.is_empty());
        let bubble = if let Some(bubble_src) = raw_bubble.as_deref().or(detail.as_deref()) {
            sanitize_bubble(bubble_src, 84)
        } else {
            "...".to_string()
        };
        return AiReply {
            mood,
            bubble: if bubble.is_empty() {
                "...".to_string()
            } else {
                bubble
            },
            detail,
        };
    }

    let plain = normalize_detail_text(no_think);
    let bubble = sanitize_bubble(&plain, 80);
    AiReply {
        mood: default_mood,
        bubble: if bubble.is_empty() {
            "...".to_string()
        } else {
            bubble
        },
        detail: if plain.is_empty() { None } else { Some(plain) },
    }
}
