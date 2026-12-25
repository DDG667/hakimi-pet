use super::protocol::pick_first_str;
use super::{AiReply, AiTrigger};
use crate::core::config::{ai_memory_path, ai_memory_path_for_pack, AiConfig};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub const CURRENT_MEMORY_SCHEMA_VERSION: u32 = 1;

fn default_memory_schema_version() -> u32 {
    CURRENT_MEMORY_SCHEMA_VERSION
}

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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AiMemoryStore {
    #[serde(default = "default_memory_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub generation: u64,
    pub session_id: String,
    pub summary: String,
    pub updated_at: u64,
    pub messages: Vec<ChatMessage>,
}

impl Default for AiMemoryStore {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_MEMORY_SCHEMA_VERSION,
            generation: 0,
            session_id: String::new(),
            summary: String::new(),
            updated_at: 0,
            messages: Vec::new(),
        }
    }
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

fn ensure_private_dir(dir: &Path) -> Result<(), String> {
    #[cfg_attr(not(unix), allow(unused_variables))]
    let existed = dir.exists();
    fs::create_dir_all(dir).map_err(|e| format!("failed to create {}: {e}", dir.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let is_dedicated = dir
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n == "hakimi-pet");
        if !existed || is_dedicated {
            let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
        }
    }
    Ok(())
}

fn check_not_symlink(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(format!(
            "refusing to follow/overwrite symlink {}",
            path.display()
        )),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("failed to stat {}: {e}", path.display())),
    }
}

fn read_file_nofollow(path: &Path) -> Result<Option<String>, String> {
    let mut opts = fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc::O_NOFOLLOW);
    }
    let mut file = match opts.open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("failed to open {}: {e}", path.display())),
    };
    let meta = file
        .metadata()
        .map_err(|e| format!("failed to stat {}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("refusing non-regular file {}", path.display()));
    }
    let mut raw = String::new();
    file.read_to_string(&mut raw)
        .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    Ok(Some(raw))
}

fn write_atomic_private_memory(path: &Path, data: &[u8]) -> Result<(), String> {
    let dir = path
        .parent()
        .ok_or_else(|| format!("path has no parent directory: {}", path.display()))?;
    ensure_private_dir(dir)?;
    check_not_symlink(path)?;
    let stem = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("hakimi-ai");
    let tmp_path = dir.join(format!(
        ".{stem}.{}.{:08x}.tmp",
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
    let mut file = opts
        .open(&tmp_path)
        .map_err(|e| format!("failed to create temp file {}: {e}", tmp_path.display()))?;
    if let Err(e) = file.write_all(data).and_then(|()| file.sync_all()) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("failed to write {}: {e}", tmp_path.display()));
    }
    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "failed to rename {} -> {}: {e}",
            tmp_path.display(),
            path.display()
        ));
    }
    Ok(())
}

#[cfg_attr(not(any(unix, target_os = "windows")), allow(unused_variables))]
fn acquire_memory_lock_for_pack(pack_id: &str, scope: &str) -> Result<MemoryLockGuard, String> {
    let in_proc = memory_io_lock().lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(unix)]
    let file = {
        use std::os::fd::AsRawFd;
        use std::os::unix::fs::OpenOptionsExt;
        let path = ai_memory_path_for_pack(pack_id, scope);
        let dir = path
            .parent()
            .ok_or_else(|| "AI memory path has no parent directory".to_string())?;
        ensure_private_dir(dir)?;
        let lock_path = dir.join(format!(".hakimi-ai-{scope}.lock"));
        check_not_symlink(&lock_path)?;
        let f = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&lock_path)
            .map_err(|e| format!("failed to open lock {}: {e}", lock_path.display()))?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        loop {
            let rc = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
            if rc == 0 {
                break Some(f);
            }
            if std::time::Instant::now() >= deadline {
                return Err(format!(
                    "timed out waiting for AI memory lock {}",
                    lock_path.display()
                ));
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };
    #[cfg(target_os = "windows")]
    let (mutex, owned) = {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0};
        let name: Vec<u16> = OsStr::new(&format!(r"Local\HakimiPetAiMem_{pack_id}_{scope}"))
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let h = unsafe {
            windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 0, name.as_ptr())
        };
        if h.is_null() {
            return Err("failed to create Windows AI memory mutex".to_string());
        }
        let rc = unsafe { windows_sys::Win32::System::Threading::WaitForSingleObject(h, 5_000) };
        let owned = rc == WAIT_OBJECT_0 || rc == WAIT_ABANDONED;
        if !owned {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(h);
            }
            return Err("timed out waiting for Windows AI memory mutex".to_string());
        }
        (h, owned)
    };
    Ok(MemoryLockGuard {
        _in_proc: in_proc,
        #[cfg(unix)]
        file,
        #[cfg(target_os = "windows")]
        mutex,
        #[cfg(target_os = "windows")]
        owned,
    })
}

fn acquire_memory_lock(scope: &str) -> Result<MemoryLockGuard, String> {
    acquire_memory_lock_for_pack(&crate::core::packs::active_pack_id(), scope)
}

fn memory_gen_path_for_pack(pack_id: &str, scope: &str) -> std::path::PathBuf {
    let mem_path = ai_memory_path_for_pack(pack_id, scope);
    let dir = mem_path
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    dir.join(format!(".hakimi-ai-{scope}.gen"))
}

#[derive(Deserialize)]
struct MemoryFileHeader {
    #[serde(default)]
    schema_version: Option<u64>,
    #[serde(default)]
    generation: Option<u64>,
}

fn read_gen_file_unlocked_for_pack(pack_id: &str, scope: &str) -> u64 {
    read_file_nofollow(&memory_gen_path_for_pack(pack_id, scope))
        .ok()
        .flatten()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

fn read_gen_file_unlocked(scope: &str) -> u64 {
    read_gen_file_unlocked_for_pack(&crate::core::packs::active_pack_id(), scope)
}

fn read_memory_header_nofollow(path: &Path) -> Option<MemoryFileHeader> {
    read_file_nofollow(path)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str::<MemoryFileHeader>(&raw).ok())
}

fn write_memory_gen_unlocked_for_pack(
    pack_id: &str,
    scope: &str,
    next_gen: u64,
) -> Result<u64, String> {
    let path = memory_gen_path_for_pack(pack_id, scope);
    write_atomic_private_memory(&path, next_gen.to_string().as_bytes())?;
    Ok(next_gen)
}

fn write_memory_gen_unlocked(scope: &str, next_gen: u64) -> Result<u64, String> {
    write_memory_gen_unlocked_for_pack(&crate::core::packs::active_pack_id(), scope, next_gen)
}

fn read_memory_gen_unlocked_for_pack(pack_id: &str, scope: &str) -> u64 {
    let gen_file = read_gen_file_unlocked_for_pack(pack_id, scope);
    let json_gen = read_memory_header_nofollow(&ai_memory_path_for_pack(pack_id, scope))
        .and_then(|h| h.generation)
        .unwrap_or(0);
    gen_file.max(json_gen)
}

fn bump_memory_gen_unlocked(scope: &str) -> Result<u64, String> {
    let pack_id = crate::core::packs::active_pack_id();
    let next = read_memory_gen_unlocked_for_pack(&pack_id, scope).wrapping_add(1);
    write_memory_gen_unlocked_for_pack(&pack_id, scope, next)
}

pub fn memory_generation_for_pack(pack_id: &str, scope: &str) -> u64 {
    match acquire_memory_lock_for_pack(pack_id, scope) {
        Ok(_guard) => read_memory_gen_unlocked_for_pack(pack_id, scope),
        Err(e) => {
            eprintln!("[hakimi-pet] warning: {e}");
            0
        }
    }
}

pub fn memory_generation(scope: &str) -> u64 {
    memory_generation_for_pack(&crate::core::packs::active_pack_id(), scope)
}

fn parse_memory_typed(path: &Path, raw: &str) -> (AiMemoryStore, Option<u64>, bool) {
    let header: MemoryFileHeader = match serde_json::from_str(raw) {
        Ok(h) => h,
        Err(e) => {
            eprintln!(
                "[hakimi-pet] warning: corrupted AI memory file {} ({e}); quarantining and starting fresh",
                path.display()
            );
            let corrupt = path.with_extension("json.corrupt");
            if fs::rename(path, &corrupt).is_err() {
                let _ = fs::remove_file(path);
            }
            return (AiMemoryStore::default(), None, false);
        }
    };
    if let Some(ver) = header.schema_version {
        if ver > CURRENT_MEMORY_SCHEMA_VERSION as u64 {
            eprintln!(
                "[hakimi-pet] warning: AI memory file {} has unsupported schema_version {ver} (> {CURRENT_MEMORY_SCHEMA_VERSION}); preserving read-only",
                path.display()
            );
            return (AiMemoryStore::default(), header.generation, true);
        }
    }
    match serde_json::from_str::<AiMemoryStore>(raw) {
        Ok(mut store) => {
            store.schema_version = CURRENT_MEMORY_SCHEMA_VERSION;
            let json_gen = Some(store.generation);
            (store, json_gen, false)
        }
        Err(e) => {
            eprintln!(
                "[hakimi-pet] warning: invalid AI memory schema in {} ({e}); quarantining and starting fresh",
                path.display()
            );
            let corrupt = path.with_extension("json.corrupt");
            if fs::rename(path, &corrupt).is_err() {
                let _ = fs::remove_file(path);
            }
            (AiMemoryStore::default(), None, false)
        }
    }
}

fn file_has_future_schema(path: &Path) -> bool {
    read_memory_header_nofollow(path)
        .and_then(|h| h.schema_version)
        .is_some_and(|ver| ver > CURRENT_MEMORY_SCHEMA_VERSION as u64)
}

fn load_memory_store_unlocked_for_pack(
    pack_id: &str,
    scope: &str,
    max_turns: usize,
    ttl_mins: u64,
    max_chars: usize,
    max_summary_chars: usize,
    compact_ratio: u8,
) -> (AiMemoryStore, u64) {
    let path = ai_memory_path_for_pack(pack_id, scope);
    let now = unix_now_secs();
    let gen_file = read_gen_file_unlocked_for_pack(pack_id, scope);
    let (raw_opt, existed) = match read_file_nofollow(&path) {
        Ok(Some(raw)) => (Some(raw), true),
        Ok(None) => (None, false),
        Err(e) => {
            eprintln!("[hakimi-pet] warning: {e}");
            return (AiMemoryStore::default(), gen_file);
        }
    };
    let (mut store, json_gen, is_future_schema) = match raw_opt {
        Some(raw) => parse_memory_typed(&path, &raw),
        None => (AiMemoryStore::default(), None, false),
    };
    let gen = gen_file.max(json_gen.unwrap_or(0));
    if is_future_schema {
        return (AiMemoryStore::default(), gen);
    }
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
        if let Err(e) = fs::remove_file(&path) {
            if e.kind() != std::io::ErrorKind::NotFound {
                eprintln!(
                    "[hakimi-pet] warning: failed to remove {}: {e}",
                    path.display()
                );
            }
        }
    }
    store.generation = gen;
    (store, gen)
}

fn load_memory_store_unlocked(
    scope: &str,
    max_turns: usize,
    ttl_mins: u64,
    max_chars: usize,
    max_summary_chars: usize,
    compact_ratio: u8,
) -> (AiMemoryStore, u64) {
    load_memory_store_unlocked_for_pack(
        &crate::core::packs::active_pack_id(),
        scope,
        max_turns,
        ttl_mins,
        max_chars,
        max_summary_chars,
        compact_ratio,
    )
}

fn save_memory_store_unlocked_for_pack(
    pack_id: &str,
    scope: &str,
    store: &AiMemoryStore,
    gen: u64,
) -> Result<(), String> {
    let path = ai_memory_path_for_pack(pack_id, scope);
    check_not_symlink(&path)?;
    if file_has_future_schema(&path) {
        return Err(format!(
            "refusing to overwrite AI memory file {} with newer schema_version",
            path.display()
        ));
    }
    if store.messages.is_empty() && store.summary.is_empty() {
        if let Err(e) = fs::remove_file(&path) {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(format!("failed to remove {}: {e}", path.display()));
            }
        }
        return Ok(());
    }
    let mut persisted = store.clone();
    persisted.schema_version = CURRENT_MEMORY_SCHEMA_VERSION;
    persisted.generation = gen;
    let json = serde_json::to_string(&persisted)
        .map_err(|e| format!("failed to serialize AI memory: {e}"))?;
    write_atomic_private_memory(&path, json.as_bytes())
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

pub fn load_memory_store_with_limits_for_pack(
    pack_id: &str,
    scope: &str,
    max_turns: usize,
    ttl_mins: u64,
    max_chars: usize,
    max_summary_chars: usize,
    compact_ratio: u8,
) -> AiMemoryStore {
    let Ok(_guard) = acquire_memory_lock_for_pack(pack_id, scope) else {
        return AiMemoryStore::default();
    };
    load_memory_store_unlocked_for_pack(
        pack_id,
        scope,
        max_turns,
        ttl_mins,
        max_chars,
        max_summary_chars,
        compact_ratio,
    )
    .0
}

pub fn load_memory_store_with_limits(
    scope: &str,
    max_turns: usize,
    ttl_mins: u64,
    max_chars: usize,
    max_summary_chars: usize,
    compact_ratio: u8,
) -> AiMemoryStore {
    load_memory_store_with_limits_for_pack(
        &crate::core::packs::active_pack_id(),
        scope,
        max_turns,
        ttl_mins,
        max_chars,
        max_summary_chars,
        compact_ratio,
    )
}

pub fn load_memory_store_with_gen(
    scope: &str,
    max_turns: usize,
    ttl_mins: u64,
    max_chars: usize,
    max_summary_chars: usize,
    compact_ratio: u8,
) -> (AiMemoryStore, u64) {
    let Ok(_guard) = acquire_memory_lock(scope) else {
        return (AiMemoryStore::default(), 0);
    };
    load_memory_store_unlocked(
        scope,
        max_turns,
        ttl_mins,
        max_chars,
        max_summary_chars,
        compact_ratio,
    )
}

pub fn cleanup_memory_scopes_if_disabled_or_expired(cfg: &AiConfig, scopes: &[&str]) {
    if !cfg.persist_context || !cfg.memory_enabled() {
        for &scope in scopes {
            let Ok(_guard) = acquire_memory_lock(scope) else {
                continue;
            };
            let path = ai_memory_path(scope);
            if check_not_symlink(&path).is_err() {
                continue;
            }
            let header = read_memory_header_nofollow(&path);
            if header
                .as_ref()
                .and_then(|h| h.schema_version)
                .is_some_and(|ver| ver > CURRENT_MEMORY_SCHEMA_VERSION as u64)
            {
                continue;
            }
            let prev_gen =
                read_gen_file_unlocked(scope).max(header.and_then(|h| h.generation).unwrap_or(0));
            if let Err(e) = write_memory_gen_unlocked(scope, prev_gen.wrapping_add(1)) {
                eprintln!(
                    "[hakimi-pet] warning: failed to bump AI memory generation ({scope}): {e}"
                );
            }
            if let Err(e) = fs::remove_file(&path) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    eprintln!(
                        "[hakimi-pet] warning: failed to remove {}: {e}",
                        path.display()
                    );
                }
            }
        }
        return;
    }
    let max_turns = cfg.effective_memory_turns();
    for &scope in scopes {
        let (max_chars, max_summary, ratio) = cfg.effective_context_limits(scope);
        let _ = load_memory_store_with_limits(
            scope,
            max_turns,
            cfg.memory_ttl_mins,
            max_chars,
            max_summary,
            ratio,
        );
    }
}

pub(crate) fn sync_and_load_scope_memory(
    cfg: &AiConfig,
    primary_scope: &str,
    other_scopes: &[&str],
) -> (AiMemoryStore, u64) {
    if !cfg.persist_context || !cfg.memory_enabled() {
        let mut all_scopes = Vec::with_capacity(1 + other_scopes.len());
        all_scopes.push(primary_scope);
        all_scopes.extend_from_slice(other_scopes);
        cleanup_memory_scopes_if_disabled_or_expired(cfg, &all_scopes);
        return (AiMemoryStore::default(), memory_generation(primary_scope));
    }
    if !other_scopes.is_empty() {
        cleanup_memory_scopes_if_disabled_or_expired(cfg, other_scopes);
    }
    let (max_chars, max_summary, ratio) = cfg.effective_context_limits(primary_scope);
    load_memory_store_with_gen(
        primary_scope,
        cfg.effective_memory_turns(),
        cfg.memory_ttl_mins,
        max_chars,
        max_summary,
        ratio,
    )
}

/// Cleans up expired/disabled memory scopes and loads the `"ambient"` scope in a single pass
/// so startup and config reload never read/parse `ambient` twice.
pub fn sync_and_load_ambient_memory(cfg: &AiConfig) -> (AiMemoryStore, u64) {
    sync_and_load_scope_memory(cfg, "ambient", &["chat"])
}

pub fn save_memory_store_if_gen_for_pack(
    pack_id: &str,
    scope: &str,
    store: &AiMemoryStore,
    expected_gen: u64,
) -> Result<bool, String> {
    let _guard = acquire_memory_lock_for_pack(pack_id, scope)?;
    let cur_gen = read_memory_gen_unlocked_for_pack(pack_id, scope);
    if cur_gen != expected_gen {
        return Ok(false);
    }
    save_memory_store_unlocked_for_pack(pack_id, scope, store, cur_gen)?;
    Ok(true)
}

pub fn save_memory_store_if_gen(
    scope: &str,
    store: &AiMemoryStore,
    expected_gen: u64,
) -> Result<bool, String> {
    save_memory_store_if_gen_for_pack(
        &crate::core::packs::active_pack_id(),
        scope,
        store,
        expected_gen,
    )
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
    let Ok(_guard) = acquire_memory_lock(scope) else {
        return AiMemoryStore::default();
    };
    let (mut store, cur_gen) = load_memory_store_unlocked(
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
    let _ = save_memory_store_unlocked_for_pack(
        &crate::core::packs::active_pack_id(),
        scope,
        &store,
        cur_gen,
    );
    store
}

#[allow(clippy::too_many_arguments)]
pub fn append_memory_turn_if_gen_for_pack(
    pack_id: &str,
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
    let _guard = acquire_memory_lock_for_pack(pack_id, scope).ok()?;
    let (mut store, cur_gen) = load_memory_store_unlocked_for_pack(
        pack_id,
        scope,
        max_turns,
        ttl_mins,
        max_chars,
        max_summary_chars,
        compact_ratio,
    );
    if cur_gen != expected_gen {
        return None;
    }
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
    if let Err(e) = save_memory_store_unlocked_for_pack(pack_id, scope, &store, cur_gen) {
        eprintln!("[hakimi-pet] warning: failed to persist AI memory ({pack_id}/{scope}): {e}");
        return None;
    }
    store.generation = cur_gen;
    Some(store)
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
    append_memory_turn_if_gen_for_pack(
        &crate::core::packs::active_pack_id(),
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
        preferred_session_id,
        expected_gen,
    )
}

pub fn clear_memory(scope: &str) {
    let _guard = match acquire_memory_lock(scope) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("[hakimi-pet] warning: failed to lock AI memory ({scope}) for clear: {e}");
            return;
        }
    };
    if let Err(e) = bump_memory_gen_unlocked(scope) {
        eprintln!("[hakimi-pet] warning: failed to bump AI memory generation ({scope}): {e}");
    }
    let path = ai_memory_path(scope);
    if let Err(e) = fs::remove_file(&path) {
        if e.kind() != std::io::ErrorKind::NotFound {
            eprintln!(
                "[hakimi-pet] warning: failed to remove {}: {e}",
                path.display()
            );
        }
    }
}

pub fn clear_all_memory() {
    clear_memory("ambient");
    clear_memory("chat");
}

pub fn clear_memory_for_pack(pack_id: &str) {
    for scope in ["ambient", "chat"] {
        let path = ai_memory_path_for_pack(pack_id, scope);
        let Some(dir) = path.parent() else {
            continue;
        };
        if !dir.exists() {
            continue;
        }
        let _guard = match acquire_memory_lock_for_pack(pack_id, scope) {
            Ok(g) => g,
            Err(e) => {
                eprintln!(
                    "[hakimi-pet] warning: failed to lock AI memory ({pack_id}/{scope}) for clear: {e}"
                );
                continue;
            }
        };
        let gen_path = dir.join(format!(".hakimi-ai-{scope}.gen"));
        let gen_file = read_file_nofollow(&gen_path)
            .ok()
            .flatten()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        let json_gen = read_memory_header_nofollow(&path)
            .and_then(|h| h.generation)
            .unwrap_or(0);
        let next_gen = gen_file.max(json_gen).wrapping_add(1);
        if write_atomic_private_memory(&gen_path, next_gen.to_string().as_bytes()).is_err() {
            let _ = fs::remove_file(&gen_path);
        }
        if let Err(e) = fs::remove_file(&path) {
            if e.kind() != std::io::ErrorKind::NotFound {
                eprintln!(
                    "[hakimi-pet] warning: failed to remove {}: {e}",
                    path.display()
                );
            }
        }
    }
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
