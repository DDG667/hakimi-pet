use super::protocol::pick_first_str;
use super::{AiReply, AiTrigger};
use crate::core::config::ai_memory_path;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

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

#[cfg(test)]
pub const AMBIENT_CONTEXT_CHAR_BUDGET: usize = 2_400;
#[cfg(test)]
pub const CHAT_CONTEXT_CHAR_BUDGET: usize = 48_000;
#[cfg(test)]
pub const AMBIENT_SUMMARY_MAX_CHARS: usize = 480;
#[cfg(test)]
pub const CHAT_SUMMARY_MAX_CHARS: usize = 1_600;

#[cfg(test)]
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

#[cfg(test)]
pub fn compact_memory_store(
    store: &mut AiMemoryStore,
    max_turns: usize,
    ttl_mins: u64,
    now_secs: u64,
    max_chars: usize,
    max_summary_chars: usize,
) {
    compact_memory_store_with_ratio(
        store,
        max_turns,
        ttl_mins,
        now_secs,
        max_chars,
        max_summary_chars,
        100,
    );
}

pub fn compact_memory_store_with_ratio(
    store: &mut AiMemoryStore,
    max_turns: usize,
    ttl_mins: u64,
    now_secs: u64,
    max_chars: usize,
    max_summary_chars: usize,
    compact_ratio: u8,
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
    let ratio = compact_ratio.clamp(50, 100) as usize;
    let total_chars: usize = pairs
        .iter()
        .map(|(u, a)| u.content.chars().count() + a.content.chars().count())
        .sum();
    let trigger_chars = if max_chars == 0 {
        0
    } else {
        (max_chars.saturating_mul(ratio) / 100).max(1)
    };
    let needs_compact = pairs.len() > max_turns || (max_chars > 0 && total_chars > trigger_chars);
    let target_chars = if max_chars == 0 {
        0
    } else if ratio < 100 && needs_compact {
        let target_ratio = ratio.saturating_sub(20).max(40);
        (max_chars.saturating_mul(target_ratio) / 100)
            .min(trigger_chars)
            .max(1)
    } else {
        max_chars
    };

    let mut kept_count = 0usize;
    let mut kept_chars = 0usize;
    if !needs_compact {
        kept_count = pairs.len();
    } else {
        for (u, a) in pairs.iter().rev() {
            let pair_chars = u.content.chars().count() + a.content.chars().count();
            if kept_count == 0
                || (kept_count < max_turns
                    && (target_chars == 0 || kept_chars + pair_chars <= target_chars))
            {
                kept_count += 1;
                kept_chars += pair_chars;
            } else {
                break;
            }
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

fn content_mentions_path(content: &str, norm_cwd: &str) -> bool {
    let mut search_from = 0usize;
    while let Some(rel) = content[search_from..].find(norm_cwd) {
        let start = search_from + rel;
        let end = start + norm_cwd.len();
        let before_ok = content[..start]
            .chars()
            .next_back()
            .is_none_or(|c| c.is_whitespace() || matches!(c, '"' | '\'' | ':' | '(' | '[' | '`'));
        let after_ok = content[end..].chars().next().is_none_or(|c| {
            c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ';' | ')' | ']' | '`' | '}')
        });
        if before_ok && after_ok {
            return true;
        }
        search_from = end;
    }
    false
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
        if !norm_cwd.is_empty() && norm_cwd != "." && content_mentions_path(&msg.content, norm_cwd)
        {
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

pub(super) fn compose_system_with_summary(base_system: &str, summary: Option<&str>) -> String {
    match summary.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => format!("{base_system}\n\n[Earlier Context Summary]\n{s}"),
        None => base_system.to_string(),
    }
}

fn memory_io_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

struct MemoryLockGuard {
    _in_proc: std::sync::MutexGuard<'static, ()>,
    #[cfg(unix)]
    file: Option<fs::File>,
    #[cfg(target_os = "windows")]
    mutex: windows_sys::Win32::Foundation::HANDLE,
    #[cfg(target_os = "windows")]
    owned: bool,
}

#[cfg(unix)]
impl Drop for MemoryLockGuard {
    fn drop(&mut self) {
        if let Some(f) = &self.file {
            use std::os::fd::AsRawFd;
            unsafe {
                libc::flock(f.as_raw_fd(), libc::LOCK_UN);
            }
        }
    }
}

#[cfg(target_os = "windows")]
impl Drop for MemoryLockGuard {
    fn drop(&mut self) {
        if !self.mutex.is_null() {
            unsafe {
                if self.owned {
                    windows_sys::Win32::System::Threading::ReleaseMutex(self.mutex);
                }
                windows_sys::Win32::Foundation::CloseHandle(self.mutex);
            }
        }
    }
}

#[cfg_attr(not(any(unix, target_os = "windows")), allow(unused_variables))]
fn acquire_memory_lock(scope: &str) -> MemoryLockGuard {
    let in_proc = memory_io_lock().lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(unix)]
    let file = {
        use std::os::fd::AsRawFd;
        use std::os::unix::fs::OpenOptionsExt;
        let path = ai_memory_path(scope);
        path.parent().and_then(|dir| {
            let _ = fs::create_dir_all(dir);
            let lock_path = dir.join(format!(".hakimi-ai-{scope}.lock"));
            let f = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW)
                .open(&lock_path)
                .ok()?;
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            loop {
                let rc = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
                if rc == 0 {
                    return Some(f);
                }
                if std::time::Instant::now() >= deadline {
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        })
    };
    #[cfg(target_os = "windows")]
    let (mutex, owned) = {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0};
        let name: Vec<u16> = OsStr::new(&format!(r"Local\HakimiPetAiMem_{scope}"))
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let h = unsafe {
            windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 0, name.as_ptr())
        };
        let owned = if !h.is_null() {
            let rc =
                unsafe { windows_sys::Win32::System::Threading::WaitForSingleObject(h, 5_000) };
            rc == WAIT_OBJECT_0 || rc == WAIT_ABANDONED
        } else {
            false
        };
        (h, owned)
    };
    MemoryLockGuard {
        _in_proc: in_proc,
        #[cfg(unix)]
        file,
        #[cfg(target_os = "windows")]
        mutex,
        #[cfg(target_os = "windows")]
        owned,
    }
}

fn memory_gen_path(scope: &str) -> std::path::PathBuf {
    let mem_path = ai_memory_path(scope);
    let dir = mem_path
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    dir.join(format!(".hakimi-ai-{scope}.gen"))
}

fn read_memory_gen_unlocked(scope: &str) -> u64 {
    let path = memory_gen_path(scope);
    fs::read_to_string(path)
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

fn bump_memory_gen_unlocked(scope: &str) -> u64 {
    let next = read_memory_gen_unlocked(scope).wrapping_add(1);
    let path = memory_gen_path(scope);
    let Some(dir) = path.parent() else {
        return next;
    };
    let _ = fs::create_dir_all(dir);
    let tmp_path = dir.join(format!(
        ".hakimi-ai-{scope}.gen.{}.{:08x}.tmp",
        std::process::id(),
        fastrand::u32(..)
    ));
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    if let Ok(mut file) = opts.open(&tmp_path) {
        if file.write_all(next.to_string().as_bytes()).is_ok() && file.sync_all().is_ok() {
            if fs::rename(&tmp_path, &path).is_err() {
                let _ = fs::remove_file(&tmp_path);
            }
        } else {
            let _ = fs::remove_file(&tmp_path);
        }
    }
    next
}

pub fn memory_generation(scope: &str) -> u64 {
    let _guard = acquire_memory_lock(scope);
    read_memory_gen_unlocked(scope)
}

fn load_memory_store_unlocked(
    scope: &str,
    max_turns: usize,
    ttl_mins: u64,
    max_chars: usize,
    max_summary_chars: usize,
    compact_ratio: u8,
) -> AiMemoryStore {
    let path = ai_memory_path(scope);
    let existed = path.exists();
    let now = unix_now_secs();
    let mut store = fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<AiMemoryStore>(&raw).ok())
        .unwrap_or_default();
    compact_memory_store_with_ratio(
        &mut store,
        max_turns,
        ttl_mins,
        now,
        max_chars,
        max_summary_chars,
        compact_ratio,
    );
    if existed && (max_turns == 0 || (store.messages.is_empty() && store.summary.is_empty())) {
        let _ = fs::remove_file(&path);
    }
    store
}

fn save_memory_store_unlocked(scope: &str, store: &AiMemoryStore) {
    let path = ai_memory_path(scope);
    if store.messages.is_empty() && store.summary.is_empty() {
        let _ = fs::remove_file(&path);
        return;
    }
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
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    if let Ok(mut file) = opts.open(&tmp_path) {
        if file.write_all(json.as_bytes()).is_ok() && file.sync_all().is_ok() {
            if fs::rename(&tmp_path, &path).is_err() {
                let _ = fs::remove_file(&tmp_path);
            }
        } else {
            let _ = fs::remove_file(&tmp_path);
        }
    }
}

#[cfg(test)]
pub fn load_memory_store(scope: &str, max_turns: usize, ttl_mins: u64) -> AiMemoryStore {
    let (max_chars, max_summary_chars) = scope_context_limits(scope);
    load_memory_store_with_limits(
        scope,
        max_turns,
        ttl_mins,
        max_chars,
        max_summary_chars,
        100,
    )
}

pub fn load_memory_store_with_limits(
    scope: &str,
    max_turns: usize,
    ttl_mins: u64,
    max_chars: usize,
    max_summary_chars: usize,
    compact_ratio: u8,
) -> AiMemoryStore {
    let _guard = acquire_memory_lock(scope);
    load_memory_store_unlocked(
        scope,
        max_turns,
        ttl_mins,
        max_chars,
        max_summary_chars,
        compact_ratio,
    )
}

pub fn save_memory_store_if_gen(scope: &str, store: &AiMemoryStore, expected_gen: u64) -> bool {
    let _guard = acquire_memory_lock(scope);
    if read_memory_gen_unlocked(scope) != expected_gen {
        return false;
    }
    save_memory_store_unlocked(scope, store);
    true
}

#[cfg(test)]
pub fn append_memory_turn(
    scope: &str,
    user_text: &str,
    assistant_text: &str,
    max_turns: usize,
    ttl_mins: u64,
    max_user_chars: usize,
    max_asst_chars: usize,
) -> AiMemoryStore {
    let (max_chars, max_summary_chars) = scope_context_limits(scope);
    append_memory_turn_with_limits(
        scope,
        user_text,
        assistant_text,
        max_turns,
        ttl_mins,
        max_user_chars,
        max_asst_chars,
        max_chars,
        max_summary_chars,
        100,
    )
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn append_memory_turn_with_limits(
    scope: &str,
    user_text: &str,
    assistant_text: &str,
    max_turns: usize,
    ttl_mins: u64,
    max_user_chars: usize,
    max_asst_chars: usize,
    max_chars: usize,
    max_summary_chars: usize,
    compact_ratio: u8,
) -> AiMemoryStore {
    append_memory_turn_with_session(
        scope,
        user_text,
        assistant_text,
        max_turns,
        ttl_mins,
        max_user_chars,
        max_asst_chars,
        max_chars,
        max_summary_chars,
        compact_ratio,
        None,
    )
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn append_memory_turn_with_session(
    scope: &str,
    user_text: &str,
    assistant_text: &str,
    max_turns: usize,
    ttl_mins: u64,
    max_user_chars: usize,
    max_asst_chars: usize,
    max_chars: usize,
    max_summary_chars: usize,
    compact_ratio: u8,
    preferred_session_id: Option<&str>,
) -> AiMemoryStore {
    let _guard = acquire_memory_lock(scope);
    let mut store = load_memory_store_unlocked(
        scope,
        max_turns,
        ttl_mins,
        max_chars,
        max_summary_chars,
        compact_ratio,
    );
    if max_turns == 0 {
        return store;
    }
    if store.messages.is_empty() && store.summary.is_empty() {
        if let Some(sid) = preferred_session_id.filter(|s| !s.trim().is_empty()) {
            store.session_id = sid.to_string();
        }
    }
    let now = unix_now_secs();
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
    compact_memory_store_with_ratio(
        &mut store,
        max_turns,
        ttl_mins,
        now,
        max_chars,
        max_summary_chars,
        compact_ratio,
    );
    save_memory_store_unlocked(scope, &store);
    store
}

#[allow(clippy::too_many_arguments)]
pub fn append_memory_turn_if_gen(
    scope: &str,
    user_text: &str,
    assistant_text: &str,
    max_turns: usize,
    ttl_mins: u64,
    max_user_chars: usize,
    max_asst_chars: usize,
    max_chars: usize,
    max_summary_chars: usize,
    compact_ratio: u8,
    preferred_session_id: Option<&str>,
    expected_gen: u64,
) -> Option<AiMemoryStore> {
    let _guard = acquire_memory_lock(scope);
    if read_memory_gen_unlocked(scope) != expected_gen {
        return None;
    }
    let mut store = load_memory_store_unlocked(
        scope,
        max_turns,
        ttl_mins,
        max_chars,
        max_summary_chars,
        compact_ratio,
    );
    if max_turns == 0 {
        return Some(store);
    }
    if store.messages.is_empty() && store.summary.is_empty() {
        if let Some(sid) = preferred_session_id.filter(|s| !s.trim().is_empty()) {
            store.session_id = sid.to_string();
        }
    }
    let now = unix_now_secs();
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
    compact_memory_store_with_ratio(
        &mut store,
        max_turns,
        ttl_mins,
        now,
        max_chars,
        max_summary_chars,
        compact_ratio,
    );
    save_memory_store_unlocked(scope, &store);
    Some(store)
}

pub fn clear_memory(scope: &str) {
    let _guard = acquire_memory_lock(scope);
    bump_memory_gen_unlocked(scope);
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
