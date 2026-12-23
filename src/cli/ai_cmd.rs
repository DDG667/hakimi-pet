use crate::core::ai::{
    append_memory_turn_if_gen, ask as ai_ask, build_ask_user_prompt, build_diagnose_user_prompt,
    clear_memory, diagnose as ai_diagnose, format_chat_reply_memory, generate_opencode_session_id,
    load_memory_store_with_limits, memory_generation, AiMemoryStore, DiagnoseInput,
};
use crate::core::config::{config_path, load_config, save_config, AiConfig, AppConfig};
use crate::core::i18n::{msg_ai_thinking, Language};
use crate::core::ipc::IpcRequest;
use crate::core::mood::Mood;
use crate::platform;
use std::io::{IsTerminal, Write};
use std::process::ExitCode;

fn format_head_tail_stdin(head: &[u8], tail: &[u8], dropped: usize) -> Option<String> {
    if head.is_empty() && tail.is_empty() {
        return None;
    }
    let text = if dropped == 0 && tail.is_empty() {
        String::from_utf8_lossy(head).trim().to_string()
    } else if dropped == 0 {
        let mut all = Vec::with_capacity(head.len() + tail.len());
        all.extend_from_slice(head);
        all.extend_from_slice(tail);
        String::from_utf8_lossy(&all).trim().to_string()
    } else {
        format!(
            "{}\n... [truncated {dropped} bytes] ...\n{}",
            String::from_utf8_lossy(head).trim_end(),
            String::from_utf8_lossy(tail).trim_start()
        )
        .trim()
        .to_string()
    };
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn push_head_tail(
    chunk: &[u8],
    head: &mut Vec<u8>,
    tail: &mut std::collections::VecDeque<u8>,
    head_cap: usize,
    tail_cap: usize,
    dropped: &mut usize,
) {
    let mut rest = chunk;
    if head.len() < head_cap {
        let take_h = (head_cap - head.len()).min(rest.len());
        head.extend_from_slice(&rest[..take_h]);
        rest = &rest[take_h..];
    }
    for &b in rest {
        if tail.len() >= tail_cap {
            tail.pop_front();
            *dropped += 1;
        }
        tail.push_back(b);
    }
}

#[cfg(target_os = "linux")]
fn read_piped_stdin_capped(max_bytes: usize) -> Option<String> {
    use std::collections::VecDeque;
    use std::os::unix::io::AsRawFd;
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return None;
    }
    const MAX_DRAIN_BYTES: usize = 4 * 1024 * 1024;
    let head_cap = (max_bytes / 4).max(1);
    let tail_cap = max_bytes.saturating_sub(head_cap);
    let fd = stdin.as_raw_fd();
    let mut head = Vec::with_capacity(head_cap);
    let mut tail = VecDeque::with_capacity(tail_cap);
    let mut dropped = 0usize;
    let mut total_read = 0usize;
    let mut chunk = [0u8; 4096];
    while total_read < MAX_DRAIN_BYTES {
        let mut pfd = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        let timeout_ms = if total_read == 0 {
            1_200
        } else if total_read < max_bytes {
            5_000
        } else {
            1_000
        };
        let ready = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
        if ready <= 0 {
            break;
        }
        let n = unsafe { libc::read(fd, chunk.as_mut_ptr() as *mut libc::c_void, chunk.len()) };
        if n <= 0 {
            break;
        }
        let slice = &chunk[..n as usize];
        total_read += slice.len();
        push_head_tail(
            slice,
            &mut head,
            &mut tail,
            head_cap,
            tail_cap,
            &mut dropped,
        );
    }
    let tail_vec: Vec<u8> = tail.into_iter().collect();
    format_head_tail_stdin(&head, &tail_vec, dropped)
}

#[cfg(not(target_os = "linux"))]
fn read_piped_stdin_capped(max_bytes: usize) -> Option<String> {
    use std::collections::VecDeque;
    use std::io::Read;
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return None;
    }
    const MAX_DRAIN_BYTES: usize = 4 * 1024 * 1024;
    let head_cap = (max_bytes / 4).max(1);
    let tail_cap = max_bytes.saturating_sub(head_cap);
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin();
        let mut total = 0usize;
        let mut chunk = [0u8; 4096];
        while total < MAX_DRAIN_BYTES {
            match stdin.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    total += n;
                    if tx.send(chunk[..n].to_vec()).is_err() {
                        break;
                    }
                }
            }
        }
    });
    let mut head = Vec::with_capacity(head_cap);
    let mut tail = VecDeque::with_capacity(tail_cap);
    let mut dropped = 0usize;
    let mut total_read = 0usize;
    while total_read < MAX_DRAIN_BYTES {
        let timeout = if total_read == 0 {
            std::time::Duration::from_millis(1_200)
        } else if total_read < max_bytes {
            std::time::Duration::from_secs(5)
        } else {
            std::time::Duration::from_secs(1)
        };
        match rx.recv_timeout(timeout) {
            Ok(part) => {
                total_read += part.len();
                push_head_tail(
                    &part,
                    &mut head,
                    &mut tail,
                    head_cap,
                    tail_cap,
                    &mut dropped,
                );
            }
            Err(_) => break,
        }
    }
    let tail_vec: Vec<u8> = tail.into_iter().collect();
    format_head_tail_stdin(&head, &tail_vec, dropped)
}

pub(crate) fn warn_if_insecure_http_key(cfg: &AiConfig) {
    if let Some(msg) = crate::core::config::format_insecure_http_key_warning(cfg) {
        eprintln!("{msg}");
    }
}

pub(crate) fn save_cfg_or_err(cfg: &AppConfig) -> bool {
    if let Err(e) = save_config(cfg) {
        eprintln!("hakimi-pet error: {e}");
        false
    } else {
        true
    }
}

pub(crate) fn read_secret_line_hidden(prompt: &str) -> Result<String, String> {
    if !std::io::stdin().is_terminal() {
        let mut buf = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut buf)
            .map_err(|e| format!("failed to read API key from stdin: {e}"))?;
        return Ok(buf);
    }
    eprint!("{prompt}");
    let _ = std::io::stderr().flush();

    #[cfg(unix)]
    let raw = {
        use std::os::unix::io::AsRawFd;
        let fd = std::io::stdin().as_raw_fd();
        let mut old: libc::termios = unsafe { std::mem::zeroed() };
        let saved = unsafe { libc::tcgetattr(fd, &mut old) } == 0;
        struct TermGuard {
            fd: i32,
            old: libc::termios,
            active: bool,
        }
        impl Drop for TermGuard {
            fn drop(&mut self) {
                if self.active {
                    unsafe {
                        libc::tcsetattr(self.fd, libc::TCSANOW, &self.old);
                    }
                }
            }
        }
        let _guard = TermGuard {
            fd,
            old,
            active: saved,
        };
        if saved {
            let mut noecho = old;
            noecho.c_lflag &= !libc::ECHO;
            unsafe {
                libc::tcsetattr(fd, libc::TCSANOW, &noecho);
            }
        }
        let mut line = String::new();
        let r = std::io::stdin()
            .read_line(&mut line)
            .map_err(|e| format!("failed to read API key: {e}"));
        eprintln!();
        r.map(|_| line)
    };

    #[cfg(target_os = "windows")]
    let raw = {
        use windows_sys::Win32::System::Console::{
            GetConsoleMode, GetStdHandle, SetConsoleMode, ENABLE_ECHO_INPUT, STD_INPUT_HANDLE,
        };
        let handle = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
        let mut mode: u32 = 0;
        let saved = unsafe { GetConsoleMode(handle, &mut mode) } != 0;
        struct ConsoleGuard {
            handle: windows_sys::Win32::Foundation::HANDLE,
            mode: u32,
            active: bool,
        }
        impl Drop for ConsoleGuard {
            fn drop(&mut self) {
                if self.active {
                    unsafe {
                        SetConsoleMode(self.handle, self.mode);
                    }
                }
            }
        }
        let _guard = ConsoleGuard {
            handle,
            mode,
            active: saved,
        };
        if saved {
            unsafe {
                SetConsoleMode(handle, mode & !ENABLE_ECHO_INPUT);
            }
        }
        let mut line = String::new();
        let r = std::io::stdin()
            .read_line(&mut line)
            .map_err(|e| format!("failed to read API key: {e}"));
        eprintln!();
        r.map(|_| line)
    };

    #[cfg(not(any(unix, target_os = "windows")))]
    let raw = {
        let mut line = String::new();
        std::io::stdin()
            .read_line(&mut line)
            .map_err(|e| format!("failed to read API key: {e}"))
            .map(|_| line)
    };

    raw
}

pub(crate) fn print_ai_unconfigured_error(lang: Language) {
    let cfg_file = config_path();
    match lang {
        Language::ZhCn => eprintln!(
            "🐾 AI 尚未配置：请设置环境变量 HAKIMI_AI_API_KEY（或 OPENAI_API_KEY），或在 {} 的 [ai] 段填写 api_key / base_url / model。",
            cfg_file.display()
        ),
        Language::ZhTw => eprintln!(
            "🐾 AI 尚未設定：請設定環境變數 HAKIMI_AI_API_KEY（或 OPENAI_API_KEY），或在 {} 的 [ai] 區段填寫 api_key / base_url / model。",
            cfg_file.display()
        ),
        Language::En => eprintln!(
            "🐾 AI is not configured: set HAKIMI_AI_API_KEY (or OPENAI_API_KEY), or configure [ai] in {}.",
            cfg_file.display()
        ),
        Language::Ja => eprintln!(
            "🐾 AI 未設定：環境変数 HAKIMI_AI_API_KEY（または OPENAI_API_KEY）を設定するか、{} の [ai] を設定してにゃ。",
            cfg_file.display()
        ),
    }
}

pub(crate) fn cmd_ai_finish(
    lang: Language,
    no_pet: bool,
    json: bool,
    res: Result<crate::core::ai::AiReply, String>,
) -> ExitCode {
    match res {
        Ok(reply) => {
            if !no_pet {
                let _ = platform::send_ipc_or_ignore(&IpcRequest::Say {
                    text: reply.bubble.clone(),
                    mood: reply.mood,
                    duration: 8,
                    err_ctx: None,
                });
            }
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "mood": reply.mood.as_str(),
                        "bubble": reply.bubble,
                        "detail": reply.detail,
                    })
                );
            } else {
                let out = reply.detail.as_deref().unwrap_or(&reply.bubble);
                println!("🐾 [{}] {out}", reply.mood.as_str());
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            if !no_pet {
                let short_err = match lang {
                    Language::ZhCn => "AI 请求翻车了…看看终端报错吧，喵。",
                    Language::ZhTw => "AI 請求翻車了…看看終端報錯吧，喵。",
                    Language::En => "AI request failed — check the terminal error, nya.",
                    Language::Ja => "AI リクエスト失敗にゃ…端末のエラーを確認してにゃ。",
                };
                let _ = platform::send_ipc_or_ignore(&IpcRequest::Say {
                    text: short_err.to_string(),
                    mood: Mood::Sweat,
                    duration: 5,
                    err_ctx: None,
                });
            }
            eprintln!("hakimi-pet AI error: {e}");
            ExitCode::FAILURE
        }
    }
}

pub(crate) fn print_thinking_tty(lang: Language) -> bool {
    if !std::io::stderr().is_terminal() {
        return false;
    }
    eprint!("🐾 {}\r", msg_ai_thinking(lang));
    let _ = std::io::stderr().flush();
    true
}

pub(crate) fn clear_thinking_tty(printed: bool) {
    if printed {
        eprint!("\r\x1b[2K");
        let _ = std::io::stderr().flush();
    }
}

pub(crate) fn cmd_ask(
    lang: Language,
    new: bool,
    no_memory: bool,
    no_pet: bool,
    json: bool,
    prompt_parts: Vec<String>,
) -> ExitCode {
    let prompt = prompt_parts.join(" ").trim().to_string();
    if prompt.is_empty() {
        eprintln!("Usage: hakimi-pet ask [--new] [--no-memory] <prompt>");
        return ExitCode::FAILURE;
    }
    let cfg = load_config();
    let _ = crate::core::packs::reload_active_pack(&cfg.active_pack);
    if !cfg.ai.is_configured() {
        print_ai_unconfigured_error(lang);
        return ExitCode::FAILURE;
    }
    warn_if_insecure_http_key(&cfg.ai);
    let context = read_piped_stdin_capped(16_384);
    let use_memory = !no_memory && cfg.ai.persist_context && cfg.ai.memory_enabled();
    let max_turns = cfg.ai.effective_memory_turns();
    let (max_chars, max_summary, compact_ratio) = cfg.ai.effective_context_limits("chat");
    if new && !no_memory {
        clear_memory("chat");
    }
    let store = if use_memory {
        load_memory_store_with_limits(
            "chat",
            max_turns,
            cfg.ai.memory_ttl_mins,
            max_chars,
            max_summary,
            compact_ratio,
        )
    } else {
        AiMemoryStore {
            session_id: generate_opencode_session_id(),
            ..Default::default()
        }
    };
    if !no_pet {
        let dur = (cfg.ai.timeout_ms / 1000 + 2).clamp(5, 60);
        let _ = platform::send_ipc_or_ignore(&IpcRequest::Say {
            text: msg_ai_thinking(lang),
            mood: Mood::Think,
            duration: dur,
            err_ctx: None,
        });
    }
    let user_prompt = build_ask_user_prompt(&prompt, context.as_deref());
    let start_gen = memory_generation("chat");
    let tty_spin = print_thinking_tty(lang);
    let summary = (!store.summary.trim().is_empty()).then_some(store.summary.as_str());
    let res = ai_ask(
        &cfg.ai,
        lang,
        &prompt,
        context.as_deref(),
        &store.messages,
        summary,
        Some(store.session_id.as_str()),
    );
    clear_thinking_tty(tty_spin);
    if use_memory {
        if let Ok(reply) = &res {
            let asst = format_chat_reply_memory(reply, 2000);
            let _ = append_memory_turn_if_gen(
                "chat",
                &user_prompt,
                &asst,
                max_turns,
                cfg.ai.memory_ttl_mins,
                1600,
                2200,
                max_chars,
                max_summary,
                compact_ratio,
                Some(store.session_id.as_str()),
                start_gen,
            );
        }
    }
    cmd_ai_finish(lang, no_pet, json, res)
}

pub(crate) struct DiagnoseArgs {
    pub(crate) cmd: String,
    pub(crate) exit_code: i32,
    pub(crate) cwd: Option<String>,
    pub(crate) err: Option<String>,
    pub(crate) new: bool,
    pub(crate) no_memory: bool,
    pub(crate) no_pet: bool,
    pub(crate) json: bool,
    pub(crate) note_parts: Vec<String>,
}

pub(crate) fn cmd_diagnose(lang: Language, args: DiagnoseArgs) -> ExitCode {
    let cfg = load_config();
    let _ = crate::core::packs::reload_active_pack(&cfg.active_pack);
    if !cfg.ai.is_configured() {
        print_ai_unconfigured_error(lang);
        return ExitCode::FAILURE;
    }
    warn_if_insecure_http_key(&cfg.ai);
    let stdin_err = read_piped_stdin_capped(16_384);
    let merged_err = match (
        args.err.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        stdin_err,
    ) {
        (Some(a), Some(b)) => Some(format!("{a}\n\n{b}")),
        (Some(a), None) => Some(a.to_string()),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };
    let cwd_str = args.cwd.unwrap_or_else(|| {
        std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| ".".to_string())
    });
    let note_str = args.note_parts.join(" ").trim().to_string();
    if args.cmd.trim().is_empty() && merged_err.is_none() && note_str.is_empty() {
        eprintln!("Usage: hakimi-pet diagnose --cmd <command> [--exit-code N] [--err text] [--new] [--no-memory] [note...]");
        return ExitCode::FAILURE;
    }

    let use_memory = !args.no_memory && cfg.ai.persist_context && cfg.ai.memory_enabled();
    let max_turns = cfg.ai.effective_memory_turns();
    let (max_chars, max_summary, compact_ratio) = cfg.ai.effective_context_limits("chat");
    if args.new && !args.no_memory {
        clear_memory("chat");
    }
    let store = if use_memory {
        load_memory_store_with_limits(
            "chat",
            max_turns,
            cfg.ai.memory_ttl_mins,
            max_chars,
            max_summary,
            compact_ratio,
        )
    } else {
        AiMemoryStore {
            session_id: generate_opencode_session_id(),
            ..Default::default()
        }
    };

    if !args.no_pet {
        let dur = (cfg.ai.timeout_ms / 1000 + 2).clamp(5, 60);
        let _ = platform::send_ipc_or_ignore(&IpcRequest::Say {
            text: msg_ai_thinking(lang),
            mood: Mood::Think,
            duration: dur,
            err_ctx: None,
        });
    }
    let diag_input = DiagnoseInput {
        command: &args.cmd,
        exit_code: args.exit_code,
        cwd: &cwd_str,
        stderr_snippet: merged_err.as_deref(),
        user_note: if note_str.is_empty() {
            None
        } else {
            Some(&note_str)
        },
    };
    let user_prompt = build_diagnose_user_prompt(&diag_input);
    let start_gen = memory_generation("chat");
    let tty_spin = print_thinking_tty(lang);
    let summary = (!store.summary.trim().is_empty()).then_some(store.summary.as_str());
    let res = ai_diagnose(
        &cfg.ai,
        lang,
        &diag_input,
        &store.messages,
        summary,
        Some(store.session_id.as_str()),
    );
    clear_thinking_tty(tty_spin);
    if use_memory {
        if let Ok(reply) = &res {
            let asst = format_chat_reply_memory(reply, 2000);
            let _ = append_memory_turn_if_gen(
                "chat",
                &user_prompt,
                &asst,
                max_turns,
                cfg.ai.memory_ttl_mins,
                1600,
                2200,
                max_chars,
                max_summary,
                compact_ratio,
                Some(store.session_id.as_str()),
                start_gen,
            );
        }
    }
    cmd_ai_finish(lang, args.no_pet, args.json, res)
}
