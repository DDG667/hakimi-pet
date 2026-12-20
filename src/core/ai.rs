use crate::core::config::{AiConfig, AiProtocol, ai_memory_path};
use crate::core::i18n::Language;
use crate::core::mood::Mood;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::str::FromStr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const ALL_MOOD_LIST: &str = "wink, stare, angry, sweat, sparkle, sleepy, peace, shock, paw, drag, laugh, music, think, shy, cry, yawn, love, coffee";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChatRole {
    User,
    Assistant,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub content: String,
    #[serde(default)]
    pub ts: u64,
}

pub const AMBIENT_CONTEXT_CHAR_BUDGET: usize = 2_400;
pub const CHAT_CONTEXT_CHAR_BUDGET: usize = 12_000;
pub const AMBIENT_SUMMARY_MAX_CHARS: usize = 480;
pub const CHAT_SUMMARY_MAX_CHARS: usize = 960;

pub fn scope_context_limits(scope: &str) -> (usize, usize) {
    if scope == "ambient" {
        (AMBIENT_CONTEXT_CHAR_BUDGET, AMBIENT_SUMMARY_MAX_CHARS)
    } else {
        (CHAT_CONTEXT_CHAR_BUDGET, CHAT_SUMMARY_MAX_CHARS)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AiMemoryStore {
    pub session_id: String,
    pub summary: String,
    pub updated_at: u64,
    pub messages: Vec<ChatMessage>,
}

pub fn generate_opencode_session_id() -> String {
    format!("ses_{:016x}{:016x}", fastrand::u64(..), fastrand::u64(..))
}

pub fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn clip_text_chars(raw: &str, max_chars: usize) -> String {
    let trimmed = raw.trim();
    if max_chars == 0 || trimmed.chars().count() <= max_chars {
        trimmed.to_string()
    } else {
        let mut out: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
pub fn normalize_history(
    messages: &[ChatMessage],
    max_turns: usize,
    ttl_mins: u64,
    now_secs: u64,
) -> Vec<ChatMessage> {
    if max_turns == 0 {
        return Vec::new();
    }
    let ttl_secs = ttl_mins.saturating_mul(60);
    let mut paired: Vec<ChatMessage> = Vec::new();
    let mut pending_user: Option<ChatMessage> = None;

    for msg in messages {
        if ttl_secs > 0 && msg.ts > 0 && now_secs.saturating_sub(msg.ts) > ttl_secs {
            continue;
        }
        let content = msg.content.trim();
        if content.is_empty() {
            continue;
        }
        let cleaned = ChatMessage {
            role: msg.role,
            content: content.to_string(),
            ts: msg.ts,
        };
        match msg.role {
            ChatRole::User => {
                pending_user = Some(cleaned);
            }
            ChatRole::Assistant => {
                if let Some(u) = pending_user.take() {
                    paired.push(u);
                    paired.push(cleaned);
                }
            }
        }
    }

    let keep_msgs = max_turns.saturating_mul(2);
    if paired.len() > keep_msgs {
        paired.drain(..paired.len() - keep_msgs);
    }
    paired
}

#[cfg(test)]
pub fn count_valid_turns(
    messages: &[ChatMessage],
    max_turns: usize,
    ttl_mins: u64,
    now_secs: u64,
) -> usize {
    if max_turns == 0 {
        return 0;
    }
    let ttl_secs = ttl_mins.saturating_mul(60);
    let mut pairs = 0usize;
    let mut has_pending_user = false;
    for msg in messages {
        if ttl_secs > 0 && msg.ts > 0 && now_secs.saturating_sub(msg.ts) > ttl_secs {
            continue;
        }
        if msg.content.trim().is_empty() {
            continue;
        }
        match msg.role {
            ChatRole::User => has_pending_user = true,
            ChatRole::Assistant if has_pending_user => {
                has_pending_user = false;
                pairs += 1;
            }
            ChatRole::Assistant => {}
        }
    }
    pairs.min(max_turns)
}

pub fn model_supports_temperature(model: &str) -> bool {
    let mut m = model.trim().to_ascii_lowercase();
    if let Some(rest) = m.strip_prefix("opencode-go/") {
        m = rest.to_string();
    } else if let Some(rest) = m.strip_prefix("opencode/") {
        m = rest.to_string();
    }
    !(m == "o1"
        || m.starts_with("o1-")
        || m == "o3"
        || m.starts_with("o3-")
        || m.starts_with("o4-")
        || m == "deepseek-reasoner"
        || m.starts_with("deepseek-r1")
        || m.starts_with("claude-haiku-5")
        || m.starts_with("claude-sonnet-5")
        || m.starts_with("claude-opus-5")
        || m.starts_with("claude-fable-")
        || m.starts_with("kimi-k3.1-pro")
        || m.starts_with("gemini-4-"))
}

pub fn extract_readable_memory_line(content: &str, max_chars: usize) -> String {
    let trimmed = content.trim();
    let candidate = if trimmed.starts_with('{') {
        serde_json::from_str::<Value>(trimmed)
            .ok()
            .and_then(|val| pick_first_str(&val, &["bubble", "text", "detail", "reply", "message"]))
            .unwrap_or_else(|| trimmed.to_string())
    } else {
        trimmed.to_string()
    };
    let collapsed = candidate.split_whitespace().collect::<Vec<_>>().join(" ");
    clip_text_chars(&collapsed, max_chars)
}

pub fn fold_turns_into_summary(
    summary: &mut String,
    evicted: &[ChatMessage],
    max_summary_chars: usize,
) {
    if max_summary_chars == 0 || evicted.is_empty() {
        return;
    }
    let mut lines: Vec<String> = summary
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();

    for pair in evicted.as_chunks::<2>().0 {
        let u = extract_readable_memory_line(&pair[0].content, 72);
        let a = extract_readable_memory_line(&pair[1].content, 96);
        if u.is_empty() && a.is_empty() {
            continue;
        }
        lines.push(format!("- U: {u} => A: {a}"));
    }

    while lines.len() > 1 {
        let total = lines.iter().map(|l| l.chars().count() + 1).sum::<usize>();
        if total <= max_summary_chars {
            break;
        }
        lines.remove(0);
    }

    let joined = lines.join("\n");
    *summary = clip_text_chars(&joined, max_summary_chars);
}

fn pair_valid_messages(messages: &[ChatMessage]) -> Vec<(ChatMessage, ChatMessage)> {
    let mut pairs = Vec::new();
    let mut pending_user: Option<ChatMessage> = None;
    for msg in messages {
        let content = msg.content.trim();
        if content.is_empty() {
            continue;
        }
        let cleaned = ChatMessage {
            role: msg.role,
            content: content.to_string(),
            ts: msg.ts,
        };
        match msg.role {
            ChatRole::User => pending_user = Some(cleaned),
            ChatRole::Assistant => {
                if let Some(u) = pending_user.take() {
                    pairs.push((u, cleaned));
                }
            }
        }
    }
    pairs
}

pub fn compact_memory_store(
    store: &mut AiMemoryStore,
    max_turns: usize,
    ttl_mins: u64,
    now_secs: u64,
    max_chars: usize,
    max_summary_chars: usize,
) {
    if max_turns == 0 {
        store.messages.clear();
        store.summary.clear();
        store.updated_at = 0;
        store.session_id = generate_opencode_session_id();
        return;
    }

    let last_active = store
        .updated_at
        .max(store.messages.iter().map(|m| m.ts).max().unwrap_or(0));
    let ttl_secs = ttl_mins.saturating_mul(60);
    if ttl_secs > 0 && last_active > 0 && now_secs.saturating_sub(last_active) > ttl_secs {
        store.messages.clear();
        store.summary.clear();
        store.updated_at = 0;
        store.session_id = generate_opencode_session_id();
        return;
    }

    let pairs = pair_valid_messages(&store.messages);
    let mut kept_count = 0usize;
    let mut kept_chars = 0usize;
    for (u, a) in pairs.iter().rev() {
        let pair_chars = u.content.chars().count() + a.content.chars().count();
        if kept_count == 0
            || (kept_count < max_turns && (max_chars == 0 || kept_chars + pair_chars <= max_chars))
        {
            kept_count += 1;
            kept_chars += pair_chars;
        } else {
            break;
        }
    }

    let split_idx = pairs.len().saturating_sub(kept_count);
    let mut evicted = Vec::with_capacity(split_idx * 2);
    let mut kept = Vec::with_capacity(kept_count * 2);
    for (idx, (u, a)) in pairs.into_iter().enumerate() {
        if idx < split_idx {
            evicted.push(u);
            evicted.push(a);
        } else {
            kept.push(u);
            kept.push(a);
        }
    }

    if !evicted.is_empty() && max_summary_chars > 0 {
        fold_turns_into_summary(&mut store.summary, &evicted, max_summary_chars);
    } else if store.summary.chars().count() > max_summary_chars {
        store.summary = clip_text_chars(&store.summary, max_summary_chars);
    }

    store.messages = kept;
    if last_active > 0 {
        store.updated_at = last_active;
    }
    if store.session_id.trim().is_empty()
        || (store.messages.is_empty() && store.summary.trim().is_empty())
    {
        store.session_id = generate_opencode_session_id();
    }
}

pub fn dedup_consecutive_ambient_pokes(messages: &mut Vec<ChatMessage>) {
    let mut pairs = pair_valid_messages(messages);
    let mut trailing_pokes = 0usize;
    for (u, _) in pairs.iter().rev() {
        if u.content.starts_with("[poke") {
            trailing_pokes += 1;
        } else {
            break;
        }
    }
    if trailing_pokes >= 2 {
        let remove_idx = pairs.len() - trailing_pokes;
        pairs.remove(remove_idx);
        let mut rebuilt = Vec::with_capacity(pairs.len() * 2);
        for (u, a) in pairs {
            rebuilt.push(u);
            rebuilt.push(a);
        }
        *messages = rebuilt;
    }
}

pub fn should_carry_chat_context(
    store: &AiMemoryStore,
    cwd: &str,
    command: &str,
    now_secs: u64,
) -> bool {
    if store.messages.is_empty() {
        return false;
    }
    let last_active = store
        .updated_at
        .max(store.messages.iter().map(|m| m.ts).max().unwrap_or(0));
    if last_active > 0 && now_secs.saturating_sub(last_active) > 15 * 60 {
        return false;
    }
    let norm_cwd = cwd.trim().trim_end_matches('/');
    let primary_cmd = command
        .split_whitespace()
        .find(|tok| !matches!(*tok, "sudo" | "env" | "command" | "exec" | "time"))
        .unwrap_or("")
        .trim();

    let tail_start = store.messages.len().saturating_sub(4);
    for msg in &store.messages[tail_start..] {
        if !norm_cwd.is_empty() && norm_cwd != "." && msg.content.contains(norm_cwd) {
            return true;
        }
        if primary_cmd.len() >= 2
            && msg
                .content
                .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
                .any(|tok| tok.eq_ignore_ascii_case(primary_cmd))
        {
            return true;
        }
    }
    false
}

pub fn format_ambient_user_memory(trigger: &AiTrigger) -> String {
    match trigger {
        AiTrigger::Poke {
            streak,
            media_playing: true,
            track: Some(t),
            ..
        } => format!("[poke x{streak}, listening: {t}]"),
        AiTrigger::Poke {
            streak,
            media_playing: true,
            track: None,
            ..
        } => format!("[poke x{streak}, listening]"),
        AiTrigger::Poke { streak, .. } => format!("[poke x{streak}]"),
        AiTrigger::MediaChanged { track } => format!("[media] {track}"),
        AiTrigger::GpuHot { temp_c } => format!("[gpu_hot] {temp_c}°C"),
        AiTrigger::RamHigh { ram_pct } => format!("[ram_high] {ram_pct}%"),
        AiTrigger::PomodoroDone { mins } => format!("[pomodoro_done] {mins}m"),
        AiTrigger::LateNight { hour, min } => format!("[late_night] {hour:02}:{min:02}"),
        AiTrigger::ConnectionTest => "[connection_test]".to_string(),
        AiTrigger::DiagnoseBubble { command, .. } => format!("[diagnose] {command}"),
        AiTrigger::DiagnoseFollowUp { prompt } => clip_text_chars(prompt, 120),
    }
}

fn compose_system_with_summary(base_system: &str, summary: Option<&str>) -> String {
    match summary.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => format!("{base_system}\n\n[Earlier Context Summary]\n{s}"),
        None => base_system.to_string(),
    }
}

pub fn load_memory_store(scope: &str, max_turns: usize, ttl_mins: u64) -> AiMemoryStore {
    let path = ai_memory_path(scope);
    let now = unix_now_secs();
    let (max_chars, max_summary_chars) = scope_context_limits(scope);
    let mut store = fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<AiMemoryStore>(&raw).ok())
        .unwrap_or_default();
    compact_memory_store(
        &mut store,
        max_turns,
        ttl_mins,
        now,
        max_chars,
        max_summary_chars,
    );
    store
}

pub fn save_memory_store(scope: &str, store: &AiMemoryStore) {
    let path = ai_memory_path(scope);
    let Some(dir) = path.parent() else {
        return;
    };
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let tmp_path = dir.join(format!(
        ".hakimi-ai-{scope}.{}.{:08x}.tmp",
        std::process::id(),
        fastrand::u32(..)
    ));
    let Ok(json) = serde_json::to_string(store) else {
        return;
    };
    if let Ok(mut file) = fs::File::create(&tmp_path) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = file.set_permissions(fs::Permissions::from_mode(0o600));
        }
        if file.write_all(json.as_bytes()).is_ok() && file.sync_all().is_ok() {
            let _ = fs::rename(&tmp_path, &path);
        } else {
            let _ = fs::remove_file(&tmp_path);
        }
    }
}

pub fn append_memory_turn(
    scope: &str,
    user_text: &str,
    assistant_text: &str,
    max_turns: usize,
    ttl_mins: u64,
    max_user_chars: usize,
    max_asst_chars: usize,
) -> AiMemoryStore {
    let mut store = load_memory_store(scope, max_turns, ttl_mins);
    if max_turns == 0 {
        return store;
    }
    let now = unix_now_secs();
    let (max_chars, max_summary_chars) = scope_context_limits(scope);
    store.messages.push(ChatMessage {
        role: ChatRole::User,
        content: clip_text_chars(user_text, max_user_chars),
        ts: now,
    });
    store.messages.push(ChatMessage {
        role: ChatRole::Assistant,
        content: clip_text_chars(assistant_text, max_asst_chars),
        ts: now,
    });
    store.updated_at = now;
    compact_memory_store(
        &mut store,
        max_turns,
        ttl_mins,
        now,
        max_chars,
        max_summary_chars,
    );
    save_memory_store(scope, &store);
    store
}

pub fn clear_memory(scope: &str) {
    let path = ai_memory_path(scope);
    let _ = fs::remove_file(path);
}

pub fn clear_all_memory() {
    clear_memory("ambient");
    clear_memory("chat");
}

pub fn format_ambient_reply_memory(reply: &AiReply) -> String {
    json!({
        "mood": reply.mood.as_str(),
        "text": reply.bubble,
    })
    .to_string()
}

pub fn format_chat_reply_memory(reply: &AiReply, max_detail_chars: usize) -> String {
    let mut obj = json!({
        "mood": reply.mood.as_str(),
        "bubble": reply.bubble,
    });
    if let Some(detail) = reply.detail.as_deref() {
        if let Some(map) = obj.as_object_mut() {
            map.insert(
                "detail".to_string(),
                Value::String(clip_text_chars(detail, max_detail_chars)),
            );
        }
    }
    obj.to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiReply {
    pub mood: Mood,
    pub bubble: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone)]
pub enum AiTrigger {
    Poke {
        streak: u32,
        daily_pokes: u32,
        hw_summary: String,
        media_playing: bool,
        track: Option<String>,
    },
    MediaChanged {
        track: String,
    },
    GpuHot {
        temp_c: i32,
    },
    RamHigh {
        ram_pct: u8,
    },
    PomodoroDone {
        mins: u64,
    },
    LateNight {
        hour: u32,
        min: u32,
    },
    ConnectionTest,
    DiagnoseBubble {
        command: String,
        exit_code: i32,
        cwd: String,
        local_hint: Option<String>,
    },
    DiagnoseFollowUp {
        prompt: String,
    },
}

#[derive(Debug, Clone)]
pub struct AiRequest {
    pub id: u64,
    pub lang: Language,
    pub trigger: AiTrigger,
    pub fallback_text: String,
    pub fallback_mood: Mood,
    pub duration_secs: u64,
    pub showed_thinking: bool,
    pub config: AiConfig,
    pub history: Vec<ChatMessage>,
    pub summary: String,
    pub session_id: String,
}

#[derive(Debug, Clone)]
pub struct AiResult {
    pub id: u64,
    pub reply: Result<AiReply, String>,
    pub fallback_text: String,
    pub fallback_mood: Mood,
    pub duration_secs: u64,
    pub showed_thinking: bool,
    pub is_test: bool,
    pub is_diagnose_bubble: bool,
    pub is_dialog_followup: bool,
    pub user_prompt: String,
    pub session_id: String,
}

pub struct DiagnoseInput<'a> {
    pub command: &'a str,
    pub exit_code: i32,
    pub cwd: &'a str,
    pub stderr_snippet: Option<&'a str>,
    pub user_note: Option<&'a str>,
}

fn opencode_base_for_protocol(base_url: &str, proto: AiProtocol) -> Option<String> {
    let trimmed = base_url.trim().trim_end_matches('/');
    let lower = trimmed.to_ascii_lowercase();
    if !lower.contains("opencode.ai/") {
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
    if base_url.to_ascii_lowercase().contains("opencode.ai") {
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
    if let Some(oc_base) = opencode_base_for_protocol(base_url, AiProtocol::OpenAi) {
        return format!("{oc_base}/chat/completions");
    }
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.contains("chat/completions") {
        trimmed.to_string()
    } else if trimmed.is_empty() {
        "https://api.openai.com/v1/chat/completions".to_string()
    } else {
        format!("{trimmed}/chat/completions")
    }
}

pub fn openai_responses_url(base_url: &str) -> String {
    if let Some(oc_base) = opencode_base_for_protocol(base_url, AiProtocol::OpenAiResponses) {
        return format!("{oc_base}/responses");
    }
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.ends_with("/responses") {
        trimmed.to_string()
    } else if trimmed.is_empty() {
        "https://api.openai.com/v1/responses".to_string()
    } else {
        format!("{trimmed}/responses")
    }
}

pub fn anthropic_messages_url(base_url: &str) -> String {
    if let Some(oc_base) = opencode_base_for_protocol(base_url, AiProtocol::Anthropic) {
        return format!("{oc_base}/messages");
    }
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.ends_with("/messages") {
        trimmed.to_string()
    } else if trimmed.is_empty() {
        "https://api.anthropic.com/v1/messages".to_string()
    } else if trimmed.ends_with("/v1") {
        format!("{trimmed}/messages")
    } else {
        format!("{trimmed}/v1/messages")
    }
}

pub fn gemini_generate_url(base_url: &str, model: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.contains(":generateContent") {
        return trimmed.to_string();
    }
    let m = normalize_model_for_endpoint(base_url, model);
    let m = m.trim_start_matches("models/");
    if let Some(oc_base) = opencode_base_for_protocol(base_url, AiProtocol::Gemini) {
        return format!("{oc_base}/models/{m}:generateContent");
    }
    if trimmed.is_empty() {
        format!("https://generativelanguage.googleapis.com/v1beta/models/{m}:generateContent")
    } else if trimmed.ends_with("/v1beta") || trimmed.ends_with("/v1") {
        format!("{trimmed}/models/{m}:generateContent")
    } else {
        format!("{trimmed}/v1beta/models/{m}:generateContent")
    }
}

pub fn ollama_chat_url(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.ends_with("/api/chat") {
        return trimmed.to_string();
    }
    let root = trimmed.strip_suffix("/v1").unwrap_or(trimmed).trim_end_matches('/');
    if root.is_empty() {
        "http://127.0.0.1:11434/api/chat".to_string()
    } else {
        format!("{root}/api/chat")
    }
}

fn lang_instruction(lang: Language) -> &'static str {
    match lang {
        Language::ZhCn => "Simplified Chinese (简体中文)",
        Language::ZhTw => "Traditional Chinese (繁體中文)",
        Language::En => "English",
        Language::Ja => "Japanese (日本語)",
    }
}

fn persona_block(cfg: &AiConfig, lang: Language) -> String {
    let custom = cfg.persona.trim();
    if !custom.is_empty() {
        return format!("Persona: {custom}");
    }
    match lang {
        Language::ZhCn => "Persona: 你是“哈基米”，住在用户桌面上的紫发猫耳少女桌宠。性格灵动、有一点点傲娇但很关心主人，说话自然俏皮，经常带“喵~”。".to_string(),
        Language::ZhTw => "Persona: 妳是「哈基米」，住在用戶桌面上的紫髮貓耳少女桌寵。性格靈動、帶一點點傲嬌但很關心主人，說話自然俏皮，常帶「喵~」。".to_string(),
        Language::En => "Persona: You are Hakimi, a lively purple-haired catgirl desktop pet. Slightly tsundere yet caring, playful and natural, often ending with 'nya~'.".to_string(),
        Language::Ja => "Persona: あなたはデスクトップに住む紫髪の猫耳少女「ハキミ」。ちょっとツンデレだけど優しくてお茶目、語尾はよく「にゃ〜」。".to_string(),
    }
}

fn build_ambient_prompts(cfg: &AiConfig, lang: Language, trigger: &AiTrigger) -> (String, String, Mood) {
    let persona = persona_block(cfg, lang);
    let system = format!(
        "{persona}\n\
Reply ONLY in {lang_name}.\n\
Output STRICT valid JSON with NO markdown fences and NO extra text:\n\
{{\"mood\":\"<one of: {ALL_MOOD_LIST}>\",\"text\":\"<one short lively line, <=34 CJK chars or <=80 English chars>\"}}\n\
Do not wrap the response in explanations.",
        lang_name = lang_instruction(lang)
    );

    let (raw_user, default_mood) = match trigger {
        AiTrigger::Poke {
            streak,
            daily_pokes,
            hw_summary,
            media_playing,
            track,
        } => {
            let track_info = track.as_deref().unwrap_or("unknown");
            if *media_playing {
                let streak_note = if *streak >= 4 {
                    "The user is tapping repeatedly to the beat — tease them playfully like a rhythm game or DJ session and pick a lively mood."
                } else {
                    "React specifically to the music/video listening vibe (head-bobbing, headphones, chorus, track title if known) instead of coding or hardware stats."
                };
                (
                    format!(
                        "Event: The user just poked/clicked you while media/audio is playing.\n\
Poke streak: {streak}, today's total pokes: {daily_pokes}.\n\
Now playing track: {track_info}.\n\
React in character. {streak_note}"
                    ),
                    Mood::Music,
                )
            } else {
                let streak_note = if *streak >= 5 {
                    "Since the user is spam-poking, vary your tone playfully (tease their mouse clicks, bargain for fish treats, pretend to surrender or counter-attack, or act smug/sleepy) and pick an expressive mood rather than repeating `angry`."
                } else {
                    "Acknowledge hardware lightly if interesting, don't recite raw stats robotically."
                };
                (
                    format!(
                        "Event: The user just poked/clicked you.\n\
Poke streak: {streak}, today's total pokes: {daily_pokes}.\n\
Hardware status: {hw_summary}.\n\
Now playing track: none.\n\
React in character. {streak_note}"
                    ),
                    Mood::Wink,
                )
            }
        }
        AiTrigger::MediaChanged { track } => (
            format!(
                "Event: The user started playing or switched music/video to: \"{track}\".\n\
Give a short playful remark about the track title/artist/vibe."
            ),
            Mood::Music,
        ),
        AiTrigger::GpuHot { temp_c } => (
            format!(
                "Event: GPU temperature spiked to {temp_c}°C.\n\
Warn the user playfully to check load/cooling."
            ),
            Mood::Angry,
        ),
        AiTrigger::RamHigh { ram_pct } => (
            format!(
                "Event: System memory usage reached {ram_pct}%.\n\
Tease or warn the user about heavy apps / browser tabs."
            ),
            Mood::Sweat,
        ),
        AiTrigger::PomodoroDone { mins } => (
            format!(
                "Event: The user finished a {mins}-minute Pomodoro focus session.\n\
Congratulate them warmly and tell them to take a short break."
            ),
            Mood::Sparkle,
        ),
        AiTrigger::LateNight { hour, min } => (
            format!(
                "Event: Local time is {hour:02}:{min:02} late at night and the user is still awake at the computer.\n\
Gently nudge them to rest."
            ),
            Mood::Yawn,
        ),
        AiTrigger::ConnectionTest
        | AiTrigger::DiagnoseBubble { .. }
        | AiTrigger::DiagnoseFollowUp { .. } => (
            "Event: The user just clicked the API Connection Test button and your connection succeeded!\n\
Give a cheerful, short 1-sentence greeting confirming you are online and ready.".to_string(),
            Mood::Sparkle,
        ),
    };

    let (hour, min) = crate::core::config::local_hour_minute();
    let day_part = match hour {
        0..=5 => "late-night",
        6..=11 => "morning",
        12..=17 => "afternoon",
        _ => "evening",
    };
    let user = if matches!(trigger, AiTrigger::ConnectionTest) {
        raw_user
    } else {
        format!("[Time: {hour:02}:{min:02} ({day_part})]\n{raw_user}")
    };

    (system, user, default_mood)
}

fn format_ureq_err(err: ureq::Error) -> String {
    match err {
        ureq::Error::Status(code, r) => {
            let body = r.into_string().unwrap_or_default();
            let detail = serde_json::from_str::<Value>(&body)
                .ok()
                .and_then(|v| {
                    v.get("error")
                        .and_then(|e| e.get("message").or(Some(e)))
                        .or_else(|| v.get("message"))
                        .and_then(|m| m.as_str())
                        .map(str::to_string)
                })
                .unwrap_or_else(|| sanitize_bubble(&body, 120));
            if detail.is_empty() {
                format!("HTTP {code}")
            } else {
                format!("HTTP {code}: {detail}")
            }
        }
        ureq::Error::Transport(t) => format!("request failed: {t}"),
    }
}

fn build_agent(cfg: &AiConfig) -> ureq::Agent {
    let mut builder = ureq::AgentBuilder::new().timeout(Duration::from_millis(cfg.timeout_ms));
    if !cfg.is_loopback_endpoint() {
        builder = builder.try_proxy_from_env(true);
    }
    builder.build()
}

fn apply_common_headers(
    mut req: ureq::Request,
    url_lower: &str,
    session_id: Option<&str>,
) -> ureq::Request {
    req = req.set("User-Agent", concat!("hakimi-pet/", env!("CARGO_PKG_VERSION")));
    if url_lower.contains("opencode.ai") {
        let sid = session_id
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(generate_opencode_session_id);
        let rid = format!("req_{:016x}", fastrand::u64(..));
        req = req
            .set("x-opencode-session", &sid)
            .set("x-opencode-request", &rid);
    }
    if url_lower.contains("openrouter.ai") {
        req = req
            .set("HTTP-Referer", "https://github.com/DDG667/hakimi-pet")
            .set("X-Title", "hakimi-pet");
    }
    req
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

fn call_llm(
    cfg: &AiConfig,
    system: &str,
    history: &[ChatMessage],
    user: &str,
    session_id: Option<&str>,
    temperature: f32,
    max_tokens: u32,
) -> Result<String, String> {
    if cfg.base_url.trim().is_empty() {
        return Err("AI base_url is empty".to_string());
    }
    if cfg.model.trim().is_empty() {
        return Err("AI model is empty".to_string());
    }
    let proto = cfg.resolved_protocol();
    let api_key = cfg.resolved_api_key();
    if api_key.is_none() && !cfg.is_loopback_endpoint() {
        return Err("AI API key is not configured (set HAKIMI_AI_API_KEY or [ai].api_key)".to_string());
    }

    let agent = build_agent(cfg);
    match proto {
        AiProtocol::OpenAi => call_openai_chat(
            &agent,
            cfg,
            api_key.as_deref(),
            system,
            history,
            user,
            session_id,
            temperature,
            max_tokens,
        ),
        AiProtocol::OpenAiResponses => call_openai_responses(
            &agent,
            cfg,
            api_key.as_deref(),
            system,
            history,
            user,
            session_id,
            temperature,
            max_tokens,
        ),
        AiProtocol::Anthropic => call_anthropic_messages(
            &agent,
            cfg,
            api_key.as_deref(),
            system,
            history,
            user,
            session_id,
            temperature,
            max_tokens,
        ),
        AiProtocol::Gemini => call_gemini_generate(
            &agent,
            cfg,
            api_key.as_deref(),
            system,
            history,
            user,
            session_id,
            temperature,
            max_tokens,
        ),
        AiProtocol::Ollama => call_ollama_chat(
            &agent,
            cfg,
            api_key.as_deref(),
            system,
            history,
            user,
            temperature,
            max_tokens,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn call_openai_chat(
    agent: &ureq::Agent,
    cfg: &AiConfig,
    api_key: Option<&str>,
    system: &str,
    history: &[ChatMessage],
    user: &str,
    session_id: Option<&str>,
    temperature: f32,
    max_tokens: u32,
) -> Result<String, String> {
    let url = chat_completions_url(&cfg.base_url);
    let url_lower = url.to_ascii_lowercase();
    let model = normalize_model_for_endpoint(&cfg.base_url, &cfg.model);
    let mut payload = json!({
        "model": model,
        "messages": build_openai_messages(system, history, user),
        "max_tokens": max_tokens,
    });
    if model_supports_temperature(&model) {
        if let Some(map) = payload.as_object_mut() {
            map.insert("temperature".to_string(), json!(temperature));
        }
    }

    let mut req = agent
        .post(&url)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json");
    if let Some(key) = api_key {
        if url_lower.contains("openai.azure.com") {
            req = req.set("api-key", key);
        } else {
            req = req.set("Authorization", &format!("Bearer {key}"));
        }
    }
    req = apply_common_headers(req, &url_lower, session_id);

    let resp = req.send_json(payload).map_err(format_ureq_err)?;
    let body: Value = resp
        .into_json()
        .map_err(|e| format!("invalid JSON response: {e}"))?;

    let msg = body
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c0| c0.get("message"))
        .ok_or_else(|| "missing choices[0].message in response".to_string())?;

    if let Some(s) = msg.get("content").and_then(|v| v.as_str()) {
        if !s.trim().is_empty() {
            return Ok(s.to_string());
        }
    }
    if let Some(parts) = msg.get("content").and_then(|v| v.as_array()) {
        let joined: String = parts
            .iter()
            .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
            .collect::<Vec<_>>()
            .join("\n");
        if !joined.trim().is_empty() {
            return Ok(joined);
        }
    }
    if let Some(reasoning) = msg.get("reasoning_content").and_then(|v| v.as_str()) {
        if !reasoning.trim().is_empty() {
            return Ok(reasoning.to_string());
        }
    }
    Err("empty assistant message content".to_string())
}

#[allow(clippy::too_many_arguments)]
fn call_openai_responses(
    agent: &ureq::Agent,
    cfg: &AiConfig,
    api_key: Option<&str>,
    system: &str,
    history: &[ChatMessage],
    user: &str,
    session_id: Option<&str>,
    temperature: f32,
    max_tokens: u32,
) -> Result<String, String> {
    let url = openai_responses_url(&cfg.base_url);
    let url_lower = url.to_ascii_lowercase();
    let model = normalize_model_for_endpoint(&cfg.base_url, &cfg.model);
    let mut payload = json!({
        "model": model,
        "instructions": system,
        "input": build_responses_input(history, user),
        "max_output_tokens": max_tokens,
    });
    if model_supports_temperature(&model) {
        if let Some(map) = payload.as_object_mut() {
            map.insert("temperature".to_string(), json!(temperature));
        }
    }
    let mut req = agent
        .post(&url)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json");
    if let Some(key) = api_key {
        req = req.set("Authorization", &format!("Bearer {key}"));
    }
    req = apply_common_headers(req, &url_lower, session_id);
    let resp = req.send_json(payload).map_err(format_ureq_err)?;
    let body: Value = resp
        .into_json()
        .map_err(|e| format!("invalid JSON response: {e}"))?;

    if let Some(s) = body.get("output_text").and_then(|v| v.as_str()) {
        if !s.trim().is_empty() {
            return Ok(s.to_string());
        }
    }
    if let Some(outputs) = body.get("output").and_then(|v| v.as_array()) {
        let mut parts = Vec::new();
        for item in outputs {
            if let Some(contents) = item.get("content").and_then(|v| v.as_array()) {
                for c in contents {
                    if let Some(t) = c.get("text").and_then(|v| v.as_str()) {
                        if !t.trim().is_empty() {
                            parts.push(t);
                        }
                    }
                }
            }
        }
        if !parts.is_empty() {
            return Ok(parts.join("\n"));
        }
    }
    Err("empty responses output".to_string())
}

#[allow(clippy::too_many_arguments)]
fn call_anthropic_messages(
    agent: &ureq::Agent,
    cfg: &AiConfig,
    api_key: Option<&str>,
    system: &str,
    history: &[ChatMessage],
    user: &str,
    session_id: Option<&str>,
    temperature: f32,
    max_tokens: u32,
) -> Result<String, String> {
    let url = anthropic_messages_url(&cfg.base_url);
    let url_lower = url.to_ascii_lowercase();
    let model = normalize_model_for_endpoint(&cfg.base_url, &cfg.model);
    let mut payload = json!({
        "model": model,
        "max_tokens": max_tokens,
        "system": system,
        "messages": build_anthropic_messages(history, user),
    });
    if model_supports_temperature(&model) {
        if let Some(map) = payload.as_object_mut() {
            map.insert("temperature".to_string(), json!(temperature));
        }
    }
    let mut req = agent
        .post(&url)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json")
        .set("anthropic-version", "2023-06-01");
    if let Some(key) = api_key {
        req = req.set("x-api-key", key);
    }
    req = apply_common_headers(req, &url_lower, session_id);
    let resp = req.send_json(payload).map_err(format_ureq_err)?;
    let body: Value = resp
        .into_json()
        .map_err(|e| format!("invalid JSON response: {e}"))?;

    if let Some(blocks) = body.get("content").and_then(|v| v.as_array()) {
        let joined: String = blocks
            .iter()
            .filter(|b| b.get("type").and_then(|t| t.as_str()) == Some("text"))
            .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
            .collect::<Vec<_>>()
            .join("\n");
        if !joined.trim().is_empty() {
            return Ok(joined);
        }
    }
    Err("empty Anthropic message content".to_string())
}

#[allow(clippy::too_many_arguments)]
fn call_gemini_generate(
    agent: &ureq::Agent,
    cfg: &AiConfig,
    api_key: Option<&str>,
    system: &str,
    history: &[ChatMessage],
    user: &str,
    session_id: Option<&str>,
    temperature: f32,
    max_tokens: u32,
) -> Result<String, String> {
    let url = gemini_generate_url(&cfg.base_url, &cfg.model);
    let url_lower = url.to_ascii_lowercase();
    let model = normalize_model_for_endpoint(&cfg.base_url, &cfg.model);
    let mut gen_cfg = json!({ "maxOutputTokens": max_tokens });
    if model_supports_temperature(&model) {
        if let Some(map) = gen_cfg.as_object_mut() {
            map.insert("temperature".to_string(), json!(temperature));
        }
    }
    let payload = json!({
        "systemInstruction": {
            "parts": [{ "text": system }]
        },
        "contents": build_gemini_contents(history, user),
        "generationConfig": gen_cfg,
    });
    let mut req = agent
        .post(&url)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json");
    if let Some(key) = api_key {
        req = req.set("x-goog-api-key", key);
    }
    req = apply_common_headers(req, &url_lower, session_id);
    let resp = req.send_json(payload).map_err(format_ureq_err)?;
    let body: Value = resp
        .into_json()
        .map_err(|e| format!("invalid JSON response: {e}"))?;

    if let Some(parts) = body
        .get("candidates")
        .and_then(|c| c.get(0))
        .and_then(|c0| c0.get("content"))
        .and_then(|ct| ct.get("parts"))
        .and_then(|p| p.as_array())
    {
        let joined: String = parts
            .iter()
            .filter(|p| p.get("thought").and_then(|v| v.as_bool()) != Some(true))
            .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
            .collect::<Vec<_>>()
            .join("\n");
        if !joined.trim().is_empty() {
            return Ok(joined);
        }
    }
    Err("empty Gemini candidate content".to_string())
}

#[allow(clippy::too_many_arguments)]
fn call_ollama_chat(
    agent: &ureq::Agent,
    cfg: &AiConfig,
    api_key: Option<&str>,
    system: &str,
    history: &[ChatMessage],
    user: &str,
    temperature: f32,
    max_tokens: u32,
) -> Result<String, String> {
    let url = ollama_chat_url(&cfg.base_url);
    let payload = json!({
        "model": cfg.model.trim(),
        "stream": false,
        "messages": build_openai_messages(system, history, user),
        "options": {
            "temperature": temperature,
            "num_predict": max_tokens,
        }
    });
    let mut req = agent
        .post(&url)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json");
    if let Some(key) = api_key {
        req = req.set("Authorization", &format!("Bearer {key}"));
    }
    let resp = req.send_json(payload).map_err(format_ureq_err)?;
    let body: Value = resp
        .into_json()
        .map_err(|e| format!("invalid JSON response: {e}"))?;

    if let Some(s) = body
        .get("message")
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
    {
        if !s.trim().is_empty() {
            return Ok(s.to_string());
        }
    }
    Err("empty Ollama message content".to_string())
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

fn sanitize_bubble(raw: &str, max_chars: usize) -> String {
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

fn pick_first_str(val: &Value, keys: &[&str]) -> Option<String> {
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

fn normalize_detail_text(raw: String) -> String {
    let mut s = raw.replace("\r\n", "\n").replace('\r', "\n");
    if !s.contains('\n') && s.contains("\\n") {
        s = s.replace("\\n", "\n").replace("\\t", "  ");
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
        let bubble_src = raw_bubble
            .as_deref()
            .or(detail.as_deref())
            .unwrap_or(cleaned);
        let bubble = sanitize_bubble(bubble_src, 84);
        if !bubble.is_empty() {
            return AiReply {
                mood,
                bubble,
                detail,
            };
        }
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
        detail: if plain.is_empty() {
            None
        } else {
            Some(plain)
        },
    }
}

pub fn execute_ambient_request(req: AiRequest) -> AiResult {
    if let AiTrigger::DiagnoseBubble {
        command,
        exit_code,
        cwd,
        local_hint,
    } = req.trigger
    {
        let now = unix_now_secs();
        let store = if req.config.memory_turns > 0 {
            load_memory_store("chat", req.config.memory_turns, req.config.memory_ttl_mins)
        } else {
            AiMemoryStore::default()
        };
        let carry =
            req.config.memory_turns > 0 && should_carry_chat_context(&store, &cwd, &command, now);
        let history: &[ChatMessage] = if carry { &store.messages } else { &[] };
        let summary = if carry {
            Some(store.summary.as_str())
        } else {
            None
        };
        let sid = if carry && !store.session_id.trim().is_empty() {
            store.session_id.clone()
        } else {
            generate_opencode_session_id()
        };
        let diag_input = DiagnoseInput {
            command: &command,
            exit_code,
            cwd: &cwd,
            stderr_snippet: local_hint.as_deref(),
            user_note: None,
        };
        let user_prompt = build_diagnose_user_prompt(&diag_input);
        let reply = diagnose(
            &req.config,
            req.lang,
            &diag_input,
            history,
            summary,
            Some(sid.as_str()),
        );
        if req.config.memory_turns > 0 {
            if let Ok(ref r) = reply {
                let ts = unix_now_secs();
                if carry {
                    append_memory_turn(
                        "chat",
                        &user_prompt,
                        &format_chat_reply_memory(r, 2000),
                        req.config.memory_turns,
                        req.config.memory_ttl_mins,
                        1600,
                        2200,
                    );
                } else {
                    let (max_chars, max_summary_chars) = scope_context_limits("chat");
                    let mut fresh = AiMemoryStore {
                        session_id: sid.clone(),
                        summary: String::new(),
                        updated_at: ts,
                        messages: vec![
                            ChatMessage {
                                role: ChatRole::User,
                                content: clip_text_chars(&user_prompt, 1600),
                                ts,
                            },
                            ChatMessage {
                                role: ChatRole::Assistant,
                                content: clip_text_chars(&format_chat_reply_memory(r, 2000), 2200),
                                ts,
                            },
                        ],
                    };
                    compact_memory_store(
                        &mut fresh,
                        req.config.memory_turns,
                        req.config.memory_ttl_mins,
                        ts,
                        max_chars,
                        max_summary_chars,
                    );
                    save_memory_store("chat", &fresh);
                }
            }
        }
        return AiResult {
            id: req.id,
            reply,
            fallback_text: req.fallback_text,
            fallback_mood: req.fallback_mood,
            duration_secs: req.duration_secs,
            showed_thinking: req.showed_thinking,
            is_test: false,
            is_diagnose_bubble: true,
            is_dialog_followup: false,
            user_prompt,
            session_id: sid,
        };
    }

    if let AiTrigger::DiagnoseFollowUp { prompt } = req.trigger {
        let store = if req.history.is_empty() && req.config.memory_turns > 0 {
            Some(load_memory_store(
                "chat",
                req.config.memory_turns,
                req.config.memory_ttl_mins,
            ))
        } else {
            None
        };
        let history: &[ChatMessage] = if !req.history.is_empty() {
            &req.history
        } else if let Some(ref s) = store {
            &s.messages
        } else {
            &[]
        };
        let summary_str = if !req.summary.trim().is_empty() {
            Some(req.summary.as_str())
        } else {
            store
                .as_ref()
                .map(|s| s.summary.as_str())
                .filter(|s| !s.trim().is_empty())
        };
        let sid = if !req.session_id.trim().is_empty() {
            req.session_id.clone()
        } else if let Some(ref s) = store {
            s.session_id.clone()
        } else {
            generate_opencode_session_id()
        };
        let reply = diagnose_follow_up(
            &req.config,
            req.lang,
            &prompt,
            history,
            summary_str,
            Some(sid.as_str()),
        );
        if req.config.memory_turns > 0 {
            if let Ok(ref r) = reply {
                append_memory_turn(
                    "chat",
                    &prompt,
                    &format_chat_reply_memory(r, 2000),
                    req.config.memory_turns,
                    req.config.memory_ttl_mins,
                    1600,
                    2200,
                );
            }
        }
        return AiResult {
            id: req.id,
            reply,
            fallback_text: req.fallback_text,
            fallback_mood: req.fallback_mood,
            duration_secs: req.duration_secs,
            showed_thinking: req.showed_thinking,
            is_test: false,
            is_diagnose_bubble: true,
            is_dialog_followup: true,
            user_prompt: prompt,
            session_id: sid,
        };
    }

    let is_test = matches!(req.trigger, AiTrigger::ConnectionTest);
    let compact_user_mem = format_ambient_user_memory(&req.trigger);
    let (base_system, user, default_mood) =
        build_ambient_prompts(&req.config, req.lang, &req.trigger);
    let system = compose_system_with_summary(
        &base_system,
        if is_test {
            None
        } else {
            Some(req.summary.as_str())
        },
    );
    let history: &[ChatMessage] = if is_test { &[] } else { &req.history };
    let max_tokens = if is_test { 256 } else { 320 };
    let reply = call_llm(
        &req.config,
        &system,
        history,
        &user,
        Some(req.session_id.as_str()),
        0.85,
        max_tokens,
    )
    .map(|raw| parse_ai_reply(&raw, default_mood));
    AiResult {
        id: req.id,
        reply,
        fallback_text: req.fallback_text,
        fallback_mood: req.fallback_mood,
        duration_secs: req.duration_secs,
        showed_thinking: req.showed_thinking,
        is_test,
        is_diagnose_bubble: false,
        is_dialog_followup: false,
        user_prompt: compact_user_mem,
        session_id: req.session_id,
    }
}

pub fn test_connection(cfg: &AiConfig, lang: Language) -> Result<AiReply, String> {
    let (system, user, default_mood) =
        build_ambient_prompts(cfg, lang, &AiTrigger::ConnectionTest);
    let sid = generate_opencode_session_id();
    let raw = call_llm(cfg, &system, &[], &user, Some(&sid), 0.7, 256)?;
    Ok(parse_ai_reply(&raw, default_mood))
}

pub fn build_ask_user_prompt(prompt: &str, context: Option<&str>) -> String {
    match context.map(str::trim).filter(|s| !s.is_empty()) {
        Some(ctx) => format!("Question:\n{prompt}\n\nStdin / Context:\n{ctx}"),
        None => prompt.to_string(),
    }
}

pub fn ask(
    cfg: &AiConfig,
    lang: Language,
    prompt: &str,
    context: Option<&str>,
    history: &[ChatMessage],
    summary: Option<&str>,
    session_id: Option<&str>,
) -> Result<AiReply, String> {
    let persona = persona_block(cfg, lang);
    let base_system = format!(
        "{persona}\n\
Reply ONLY in {lang_name}.\n\
Output STRICT valid JSON with NO markdown fences and NO extra text:\n\
{{\"mood\":\"<one of: {ALL_MOOD_LIST}>\",\"bubble\":\"<one concise summary <=40 CJK chars or <=85 English chars>\",\"detail\":\"<clear, accurate answer for terminal display>\"}}\n\
Keep 'detail' practical and concise.",
        lang_name = lang_instruction(lang)
    );
    let system = compose_system_with_summary(&base_system, summary);
    let user = build_ask_user_prompt(prompt, context);
    let raw = call_llm(cfg, &system, history, &user, session_id, 0.5, 900)?;
    Ok(parse_ai_reply(&raw, Mood::Think))
}

pub fn build_diagnose_user_prompt(input: &DiagnoseInput<'_>) -> String {
    let cmd = if input.command.trim().is_empty() {
        "(none)"
    } else {
        input.command.trim()
    };
    let mut user = format!(
        "Failed command: {cmd}\nExit code: {}\nWorking directory: {}",
        input.exit_code, input.cwd
    );
    if let Some(err) = input.stderr_snippet.map(str::trim).filter(|s| !s.is_empty()) {
        user.push_str("\n\nError / Log output:\n");
        user.push_str(err);
    }
    if let Some(note) = input.user_note.map(str::trim).filter(|s| !s.is_empty()) {
        user.push_str("\n\nUser note:\n");
        user.push_str(note);
    }
    user
}

fn diagnose_system_prompt(cfg: &AiConfig, lang: Language) -> String {
    let persona = persona_block(cfg, lang);
    let sections = match lang {
        Language::ZhCn => "## 原因\n## 修复步骤\n## 验证",
        Language::ZhTw => "## 原因\n## 修復步驟\n## 驗證",
        Language::En => "## Root Cause\n## Fix Steps\n## Verify",
        Language::Ja => "## 原因\n## 修正手順\n## 確認",
    };
    format!(
        "{persona}\n\
You are also an expert Linux/Wayland/Windows/DevOps shell troubleshooter.\n\
Reply ONLY in {lang_name}.\n\
Output STRICT valid JSON with NO outer markdown fences and NO extra text:\n\
{{\"mood\":\"<one of: {ALL_MOOD_LIST}>\",\"bubble\":\"<one punchy summary <=42 CJK chars or <=90 English chars>\",\"detail\":\"<well-structured Markdown answer>\"}}\n\
Format `detail` cleanly using Markdown:\n\
- Use short section headings:\n{sections}\n\
- Use concise `- ` bullet points with **bold** key terms and inline `code`.\n\
- Put exact runnable shell commands inside fenced ```bash code blocks.\n\
- Avoid long walls of text or repetitive preamble.",
        lang_name = lang_instruction(lang)
    )
}

pub fn diagnose(
    cfg: &AiConfig,
    lang: Language,
    input: &DiagnoseInput<'_>,
    history: &[ChatMessage],
    summary: Option<&str>,
    session_id: Option<&str>,
) -> Result<AiReply, String> {
    let system = compose_system_with_summary(&diagnose_system_prompt(cfg, lang), summary);
    let user = build_diagnose_user_prompt(input);
    let raw = call_llm(cfg, &system, history, &user, session_id, 0.3, 1000)?;
    Ok(parse_ai_reply(&raw, Mood::Think))
}

pub fn diagnose_follow_up(
    cfg: &AiConfig,
    lang: Language,
    prompt: &str,
    history: &[ChatMessage],
    summary: Option<&str>,
    session_id: Option<&str>,
) -> Result<AiReply, String> {
    let system = compose_system_with_summary(&diagnose_system_prompt(cfg, lang), summary);
    let raw = call_llm(cfg, &system, history, prompt, session_id, 0.35, 1100)?;
    Ok(parse_ai_reply(&raw, Mood::Think))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_completions_url_normalizes_paths() {
        assert_eq!(
            chat_completions_url("https://api.openai.com/v1"),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            chat_completions_url("https://api.deepseek.com/v1/"),
            "https://api.deepseek.com/v1/chat/completions"
        );
        assert_eq!(
            chat_completions_url("http://127.0.0.1:11434/v1/chat/completions/"),
            "http://127.0.0.1:11434/v1/chat/completions"
        );
        assert_eq!(
            chat_completions_url("https://myres.openai.azure.com/openai/deployments/gpt4/chat/completions?api-version=2024-02-01"),
            "https://myres.openai.azure.com/openai/deployments/gpt4/chat/completions?api-version=2024-02-01"
        );
        assert_eq!(
            openai_responses_url("https://api.openai.com/v1/"),
            "https://api.openai.com/v1/responses"
        );
        assert_eq!(
            anthropic_messages_url("https://api.anthropic.com"),
            "https://api.anthropic.com/v1/messages"
        );
        assert_eq!(
            anthropic_messages_url("https://api.anthropic.com/v1"),
            "https://api.anthropic.com/v1/messages"
        );
        assert_eq!(
            gemini_generate_url("https://generativelanguage.googleapis.com/v1beta", "gemini-2.5-flash"),
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent"
        );
        assert_eq!(
            ollama_chat_url("http://127.0.0.1:11434/v1"),
            "http://127.0.0.1:11434/api/chat"
        );
        assert_eq!(
            ollama_chat_url("http://127.0.0.1:11434"),
            "http://127.0.0.1:11434/api/chat"
        );
    }

    #[test]
    fn parse_ai_reply_handles_json_fences_think_and_fallback() {
        let r1 = parse_ai_reply(r#"{"mood":"shy","text":"才不是担心你熬夜呢，喵~"}"#, Mood::Wink);
        assert_eq!(r1.mood, Mood::Shy);
        assert_eq!(r1.bubble, "才不是担心你熬夜呢，喵~");
        assert!(r1.detail.is_none());

        let r2 = parse_ai_reply(
            "<THINK>reasoning step\ncheck borrow</THINK>\n```json\n{\"mood\":\"coffee\",\"bubble\":\"借用冲突啦\",\"detail\":\"把可变借用缩小到局部作用域即可\"}\n```",
            Mood::Think,
        );
        assert_eq!(r2.mood, Mood::Coffee);
        assert_eq!(r2.bubble, "借用冲突啦");
        assert_eq!(r2.detail.as_deref(), Some("把可变借用缩小到局部作用域即可"));

        let r3 = parse_ai_reply(r#"{"mood":"unknown_mood","text":"line1\n  line2"}"#, Mood::Sweat);
        assert_eq!(r3.mood, Mood::Sweat);
        assert_eq!(r3.bubble, "line1 line2");

        let long_cjk = "测试超长中文句子".repeat(20);
        let r4 = parse_ai_reply(&long_cjk, Mood::Stare);
        assert_eq!(r4.mood, Mood::Stare);
        assert!(r4.bubble.ends_with('…'));
        assert!(r4.bubble.chars().count() <= 80);
        assert_eq!(r4.detail.as_deref(), Some(long_cjk.as_str()));
    }

    #[test]
    fn opencode_routing_and_model_prefix_stripping() {
        // Legacy /zen/go/v1 and new /inference/go/openai/v1 both route per protocol
        assert_eq!(
            chat_completions_url("https://opencode.ai/zen/go/v1"),
            "https://opencode.ai/inference/go/openai/v1/chat/completions"
        );
        assert_eq!(
            openai_responses_url("https://opencode.ai/zen/go/v1"),
            "https://opencode.ai/inference/go/openai/v1/responses"
        );
        assert_eq!(
            anthropic_messages_url("https://opencode.ai/zen/go/v1"),
            "https://opencode.ai/inference/go/anthropic/v1/messages"
        );
        assert_eq!(
            anthropic_messages_url("https://opencode.ai/inference/go/openai/v1"),
            "https://opencode.ai/inference/go/anthropic/v1/messages"
        );
        assert_eq!(
            gemini_generate_url("https://opencode.ai/inference/go/openai/v1", "opencode-go/gemini-4-argon"),
            "https://opencode.ai/inference/go/google/v1beta/models/gemini-4-argon:generateContent"
        );
        // Zen routes
        assert_eq!(
            chat_completions_url("https://opencode.ai/zen/v1"),
            "https://opencode.ai/inference/openai/v1/chat/completions"
        );
        assert_eq!(
            anthropic_messages_url("https://opencode.ai/inference/openai/v1"),
            "https://opencode.ai/inference/anthropic/v1/messages"
        );
        assert_eq!(
            gemini_generate_url("https://opencode.ai/zen/v1", "gemini-3.8-flash"),
            "https://opencode.ai/inference/google/v1beta/models/gemini-3.8-flash:generateContent"
        );
        assert_eq!(
            normalize_model_for_endpoint("https://opencode.ai/inference/go/openai/v1", "opencode-go/deepseek-v4.1-flash"),
            "deepseek-v4.1-flash"
        );
        assert_eq!(
            normalize_model_for_endpoint("https://opencode.ai/inference/openai/v1", "opencode/gpt-6-luna"),
            "gpt-6-luna"
        );
        assert_eq!(
            normalize_model_for_endpoint("https://openrouter.ai/api/v1", "opencode/foo"),
            "opencode/foo"
        );
        assert!(generate_opencode_session_id().starts_with("ses_"));
    }

    #[test]
    fn history_normalization_and_multiturn_payloads() {
        let now = 10_000;
        let raw = vec![
            ChatMessage { role: ChatRole::Assistant, content: "orphan".to_string(), ts: now },
            ChatMessage { role: ChatRole::User, content: "old".to_string(), ts: 100 },
            ChatMessage { role: ChatRole::Assistant, content: "old_a".to_string(), ts: 101 },
            ChatMessage { role: ChatRole::User, content: "u1".to_string(), ts: now - 10 },
            ChatMessage { role: ChatRole::User, content: "u1_fixed".to_string(), ts: now - 9 },
            ChatMessage { role: ChatRole::Assistant, content: "a1".to_string(), ts: now - 8 },
            ChatMessage { role: ChatRole::User, content: "u2".to_string(), ts: now - 5 },
            ChatMessage { role: ChatRole::Assistant, content: "a2".to_string(), ts: now - 4 },
            ChatMessage { role: ChatRole::User, content: "dangling".to_string(), ts: now - 1 },
        ];

        assert!(normalize_history(&raw, 0, 120, now).is_empty());
        assert_eq!(count_valid_turns(&raw, 0, 120, now), 0);
        let norm = normalize_history(&raw, 2, 120, now);
        assert_eq!(norm.len(), 4);
        assert_eq!(count_valid_turns(&raw, 2, 120, now), 2);
        assert_eq!(norm[0].content, "u1_fixed");
        assert_eq!(norm[1].content, "a1");
        assert_eq!(norm[2].content, "u2");
        assert_eq!(norm[3].content, "a2");

        let trimmed = normalize_history(&raw, 1, 120, now);
        assert_eq!(trimmed.len(), 2);
        assert_eq!(count_valid_turns(&raw, 1, 120, now), 1);
        assert_eq!(trimmed[0].content, "u2");

        assert!(model_supports_temperature("deepseek-v4.1-flash"));
        assert!(model_supports_temperature("gpt-6-luna"));
        assert!(model_supports_temperature("qwen3.8-flash"));
        assert!(!model_supports_temperature("o4-mini"));
        assert!(!model_supports_temperature("deepseek-reasoner"));
        assert!(!model_supports_temperature("claude-haiku-5-5"));
        assert!(!model_supports_temperature("opencode-go/kimi-k3.1-pro"));
        assert!(!model_supports_temperature("gemini-4-argon"));

        let oa = build_openai_messages("sys", &trimmed, "now");
        assert_eq!(oa.len(), 4);
        assert_eq!(oa[0]["role"], "system");
        assert_eq!(oa[1]["role"], "user");
        assert_eq!(oa[2]["role"], "assistant");
        assert_eq!(oa[3]["content"], "now");

        assert_eq!(build_responses_input(&[], "solo"), Value::String("solo".to_string()));
        let resp = build_responses_input(&trimmed, "now");
        assert_eq!(resp.as_array().unwrap().len(), 3);

        let ant = build_anthropic_messages(&trimmed, "now");
        assert_eq!(ant.len(), 3);
        assert_eq!(ant[0]["role"], "user");
        assert_eq!(ant[1]["role"], "assistant");

        let gem = build_gemini_contents(&trimmed, "now");
        assert_eq!(gem.len(), 3);
        assert_eq!(gem[0]["role"], "user");
        assert_eq!(gem[1]["role"], "model");
        assert_eq!(gem[2]["parts"][0]["text"], "now");
    }

    #[test]
    fn parse_ai_reply_unescapes_literal_newlines_and_preserves_markdown() {
        let raw = r###"{"mood":"think","bubble":"缺失依赖","detail":"## 原因\\n- 缺少 `pkg-config`\\n\\n```bash\\nsudo pacman -S pkgconf\\n```"}"###;
        let reply = parse_ai_reply(raw, Mood::Wink);
        assert_eq!(reply.mood, Mood::Think);
        let d = reply.detail.expect("expected detail");
        assert!(d.contains("## 原因\n- 缺少 `pkg-config`"));
        assert!(d.contains("```bash\nsudo pacman -S pkgconf\n```"));
    }

    #[test]
    fn compact_memory_store_enforces_budget_summary_and_sliding_ttl() {
        let now = 10_000u64;
        let mut store = AiMemoryStore {
            session_id: "ses_old".to_string(),
            summary: String::new(),
            updated_at: now - 30,
            messages: vec![
                // Turn 1 older than TTL individually, but session is still active!
                ChatMessage {
                    role: ChatRole::User,
                    content: "first question about cargo build".to_string(),
                    ts: now - 9_000,
                },
                ChatMessage {
                    role: ChatRole::Assistant,
                    content: r#"{"mood":"think","bubble":"缺失依赖","detail":"安装 pkgconf"}"#.to_string(),
                    ts: now - 9_000,
                },
                ChatMessage {
                    role: ChatRole::User,
                    content: "second very long question ".repeat(6),
                    ts: now - 60,
                },
                ChatMessage {
                    role: ChatRole::Assistant,
                    content: r#"{"mood":"peace","bubble":"已经修好啦","detail":"ok"}"#.to_string(),
                    ts: now - 60,
                },
                ChatMessage {
                    role: ChatRole::User,
                    content: "latest follow up".to_string(),
                    ts: now - 30,
                },
                ChatMessage {
                    role: ChatRole::Assistant,
                    content: r#"{"mood":"sparkle","bubble":"验证通过","detail":"done"}"#.to_string(),
                    ts: now - 30,
                },
            ],
        };

        // Budget forces evicting oldest turns into readable summary (no raw JSON)
        compact_memory_store(&mut store, 8, 120, now, 120, 300);
        assert_eq!(store.session_id, "ses_old");
        assert_eq!(store.messages.len(), 2);
        assert_eq!(store.messages[0].content, "latest follow up");
        assert!(store.summary.contains("first question"));
        assert!(store.summary.contains("缺失依赖"));
        assert!(!store.summary.contains("{\"mood\""));

        // Active session with ample budget preserves Turn 1 despite old individual ts
        let mut active = AiMemoryStore {
            session_id: "ses_keep".to_string(),
            summary: String::new(),
            updated_at: now - 60,
            messages: vec![
                ChatMessage {
                    role: ChatRole::User,
                    content: "turn 1".to_string(),
                    ts: now - 9_000,
                },
                ChatMessage {
                    role: ChatRole::Assistant,
                    content: "reply 1".to_string(),
                    ts: now - 9_000,
                },
            ],
        };
        compact_memory_store(&mut active, 8, 120, now, 2_000, 400);
        assert_eq!(active.messages.len(), 2);

        // Inactive past TTL wipes messages, summary, and rotates session_id
        compact_memory_store(&mut store, 8, 120, now + 8_000, 2_000, 400);
        assert!(store.messages.is_empty());
        assert!(store.summary.is_empty());
        assert_ne!(store.session_id, "ses_old");
    }

    #[test]
    fn context_isolation_poke_dedup_and_role_merging_work() {
        let now = 5_000u64;
        let store = AiMemoryStore {
            session_id: "ses_1".to_string(),
            summary: String::new(),
            updated_at: now - 120,
            messages: vec![
                ChatMessage {
                    role: ChatRole::User,
                    content: "Failed command: cargo test\nWorking directory: /tmp/app".to_string(),
                    ts: now - 120,
                },
                ChatMessage {
                    role: ChatRole::Assistant,
                    content: "check assertions".to_string(),
                    ts: now - 120,
                },
            ],
        };
        assert!(should_carry_chat_context(&store, "/tmp/app", "git status", now));
        assert!(should_carry_chat_context(&store, "/other", "sudo cargo build", now));
        assert!(!should_carry_chat_context(&store, "/other", "docker ps", now));
        assert!(!should_carry_chat_context(&store, "/tmp/app", "cargo test", now + 20 * 60));

        // Consecutive ambient poke dedup preserves media event
        let mut amb = vec![
            ChatMessage { role: ChatRole::User, content: "[media] Song A".to_string(), ts: 1 },
            ChatMessage { role: ChatRole::Assistant, content: "nice".to_string(), ts: 1 },
            ChatMessage { role: ChatRole::User, content: "[poke x1]".to_string(), ts: 2 },
            ChatMessage { role: ChatRole::Assistant, content: "meow1".to_string(), ts: 2 },
            ChatMessage { role: ChatRole::User, content: "[poke x2]".to_string(), ts: 3 },
            ChatMessage { role: ChatRole::Assistant, content: "meow2".to_string(), ts: 3 },
        ];
        dedup_consecutive_ambient_pokes(&mut amb);
        assert_eq!(amb.len(), 4);
        assert_eq!(amb[0].content, "[media] Song A");
        assert_eq!(amb[2].content, "[poke x2]");

        // Strict alternation merge for Anthropic & Gemini
        let odd = vec![
            ChatMessage { role: ChatRole::Assistant, content: "orphan".to_string(), ts: 1 },
            ChatMessage { role: ChatRole::User, content: "u1".to_string(), ts: 2 },
            ChatMessage { role: ChatRole::User, content: "u2".to_string(), ts: 3 },
            ChatMessage { role: ChatRole::Assistant, content: "a1".to_string(), ts: 4 },
            ChatMessage { role: ChatRole::User, content: "u3".to_string(), ts: 5 },
        ];
        let ant = build_anthropic_messages(&odd, "now");
        assert_eq!(ant.len(), 3);
        assert_eq!(ant[0]["role"], "user");
        assert_eq!(ant[0]["content"], "u1\n\nu2");
        assert_eq!(ant[1]["role"], "assistant");
        assert_eq!(ant[2]["content"], "u3\n\nnow");

        let gem = build_gemini_contents(&odd, "now");
        assert_eq!(gem.len(), 3);
        assert_eq!(gem[0]["role"], "user");
        assert_eq!(gem[0]["parts"][0]["text"], "u1\n\nu2");
        assert_eq!(gem[2]["parts"][0]["text"], "u3\n\nnow");
    }
}
