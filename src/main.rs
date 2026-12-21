mod core;
mod platform;
mod render;

use crate::core::ai::{
    append_memory_turn_if_gen, ask as ai_ask, build_ask_user_prompt, build_diagnose_user_prompt,
    clear_all_memory, clear_memory, clip_text_chars, diagnose as ai_diagnose,
    format_chat_reply_memory, generate_opencode_session_id, load_memory_store_with_limits,
    memory_generation, test_connection, AiMemoryStore, DiagnoseInput,
};
use crate::core::config::{
    config_path, extract_url_host, load_config, save_config, save_config_force, validate_api_key,
    AiConfig, ApiKeySource, AppConfig, AI_PROVIDERS,
};
use crate::core::i18n::{msg_ai_thinking, Language};
use crate::core::ipc::{FailedCmdContext, IpcRequest, StatusResponse};
use crate::core::mood::Mood;
use crate::core::update::{check_latest_release, UpdateStatus, APP_VERSION};
use clap::{Parser, Subcommand, ValueEnum};
use std::io::{IsTerminal, Write};
use std::process::ExitCode;
use std::str::FromStr;

#[derive(Parser)]
#[command(
    name = "hakimi-pet",
    version,
    about = "Lightweight cross-platform Hakimi desktop pet (Wayland/Niri & Windows)"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Start desktop pet in background
    Start,
    /// Stop running desktop pet
    Stop,
    /// Restart desktop pet
    Restart,
    /// Toggle running state (default when no subcommand given)
    Toggle,
    /// Query status
    Status {
        /// Print machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Reset position to bottom-right default
    Reset,
    /// Switch expression / pose
    Mood {
        #[arg(default_value = "wink")]
        mood: String,
    },
    /// Show speech bubble with optional mood, duration, and failed command context
    Say {
        #[arg(long, allow_hyphen_values = true)]
        err_cmd: Option<String>,
        #[arg(long, allow_hyphen_values = true)]
        err_code: Option<i32>,
        #[arg(long, allow_hyphen_values = true)]
        err_cwd: Option<String>,
        #[arg(long, allow_hyphen_values = true)]
        err_detail: Option<String>,
        #[arg(default_value = "喵？")]
        text: String,
        #[arg(default_value = "wink")]
        mood: String,
        #[arg(default_value_t = 6)]
        duration: u64,
    },
    /// Control transparent sleepy stealth mode
    Stealth {
        #[arg(value_enum, default_value_t = StealthModeArg::Toggle)]
        mode: StealthModeArg,
    },
    /// Control Pomodoro focus timer
    Pomodoro {
        #[arg(value_enum, default_value_t = PomodoroArg::Toggle)]
        action: PomodoroArg,
        mins: Option<u64>,
    },
    /// Manage desktop autostart (systemd user unit on Linux, Registry Run on Windows)
    Autostart {
        #[arg(value_enum, default_value_t = AutostartArg::Status)]
        action: AutostartArg,
    },
    /// Manage config.toml (show | path | reset | reload | scale <0.6..1.8> | lang <zh-CN|zh-TW|en|ja|auto> | ai <subcmd>)
    Config {
        #[arg(default_value = "show")]
        action: String,
        #[arg(trailing_var_arg = true)]
        args: Vec<String>,
    },
    /// Ask Hakimi AI a quick question (prints answer in terminal & updates pet bubble)
    Ask {
        /// Start a fresh conversation (clears saved chat memory first)
        #[arg(short = 'n', long)]
        new: bool,
        /// Do not read or save conversation memory for this request
        #[arg(long)]
        no_memory: bool,
        /// Skip updating the running desktop pet bubble
        #[arg(long)]
        no_pet: bool,
        /// Print machine-readable JSON output
        #[arg(long)]
        json: bool,
        /// Question or prompt for Hakimi
        #[arg(trailing_var_arg = true, required = true, allow_hyphen_values = true)]
        prompt: Vec<String>,
    },
    /// Diagnose a failed command with Hakimi AI on demand (reads optional piped stdin)
    Diagnose {
        /// Failed command line
        #[arg(long, default_value = "", allow_hyphen_values = true)]
        cmd: String,
        /// Exit code of the failed command
        #[arg(long, default_value_t = 1)]
        exit_code: i32,
        /// Working directory where command ran
        #[arg(long, allow_hyphen_values = true)]
        cwd: Option<String>,
        /// Error snippet text
        #[arg(long, allow_hyphen_values = true)]
        err: Option<String>,
        /// Start a fresh conversation (clears saved chat memory first)
        #[arg(short = 'n', long)]
        new: bool,
        /// Do not read or save conversation memory for this request
        #[arg(long)]
        no_memory: bool,
        /// Skip updating the running desktop pet bubble
        #[arg(long)]
        no_pet: bool,
        /// Print machine-readable JSON output
        #[arg(long)]
        json: bool,
        /// Optional user note or extra context
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        note: Vec<String>,
    },
    /// Check GitHub Releases for a newer version
    Update,
    /// Run desktop pet daemon in foreground
    Run,
}

#[derive(Clone, Copy, ValueEnum)]
enum StealthModeArg {
    On,
    Off,
    Toggle,
}

#[derive(Clone, Copy, ValueEnum)]
enum PomodoroArg {
    Start,
    Stop,
    Toggle,
    Status,
}

#[derive(Clone, Copy, ValueEnum)]
enum AutostartArg {
    Enable,
    Disable,
    Status,
}

fn cli_lang() -> Language {
    load_config().resolved_language()
}

fn cmd_start(lang: Language) -> ExitCode {
    if let Some(pid) = platform::is_daemon_running() {
        match lang {
            Language::ZhCn => println!("哈基米桌宠已经在运行了 (PID {pid})，喵。"),
            Language::ZhTw => println!("哈基米桌寵已經在運行了 (PID {pid})，喵。"),
            Language::En => println!("Hakimi pet is already running (PID {pid}), nya."),
            Language::Ja => println!("ハキミは既に起動中にゃ (PID {pid})。"),
        }
        return ExitCode::SUCCESS;
    }
    match platform::start_background() {
        Ok(pid) => {
            match lang {
                Language::ZhCn => println!("🐾 哈基米桌宠已启动 (PID {pid})，喵！"),
                Language::ZhTw => println!("🐾 哈基米桌寵已啟動 (PID {pid})，喵！"),
                Language::En => println!("🐾 Hakimi pet started (PID {pid}), nya!"),
                Language::Ja => println!("🐾 ハキミが起動したにゃ (PID {pid})！"),
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("start failed: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_stop(lang: Language) -> ExitCode {
    match platform::stop_daemon() {
        Ok(true) => {
            match lang {
                Language::ZhCn => println!("🐾 哈基米桌宠已收工下班，喵。"),
                Language::ZhTw => println!("🐾 哈基米桌寵已收工下班，喵。"),
                Language::En => println!("🐾 Hakimi pet clocked out, nya."),
                Language::Ja => println!("🐾 ハキミは退勤したにゃ。"),
            }
            ExitCode::SUCCESS
        }
        Ok(false) => {
            match lang {
                Language::ZhCn => println!("哈基米桌宠本来就没在运行，喵。"),
                Language::ZhTw => println!("哈基米桌寵本來就沒在運行，喵。"),
                Language::En => println!("Hakimi pet wasn't running, nya."),
                Language::Ja => println!("ハキミはもともと起動していないにゃ。"),
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("stop failed: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_status(lang: Language, json: bool) -> ExitCode {
    match platform::send_ipc(&IpcRequest::Status) {
        Ok(Some(raw)) => {
            if json {
                match serde_json::from_str::<StatusResponse>(&raw) {
                    Ok(_) => println!("{raw}"),
                    Err(e) => {
                        eprintln!("invalid status JSON from daemon: {e}");
                        return ExitCode::FAILURE;
                    }
                }
            } else if let Ok(st) = serde_json::from_str::<StatusResponse>(&raw) {
                let active_lang = if st.language.is_empty() {
                    lang
                } else {
                    Language::resolve(&st.language)
                };
                let state = match (active_lang, st.fullscreen_hidden, st.stealth) {
                    (Language::ZhCn, true, _) => "全屏隐身中",
                    (Language::ZhCn, false, true) => "透明打盹",
                    (Language::ZhCn, false, false) => "正常执勤",
                    (Language::ZhTw, true, _) => "全螢幕隱身中",
                    (Language::ZhTw, false, true) => "透明打盹",
                    (Language::ZhTw, false, false) => "正常執勤",
                    (Language::En, true, _) => "Fullscreen hidden",
                    (Language::En, false, true) => "Stealth snooze",
                    (Language::En, false, false) => "Active",
                    (Language::Ja, true, _) => "全画面で非表示",
                    (Language::Ja, false, true) => "ステルスお昼寝",
                    (Language::Ja, false, false) => "稼働中",
                };
                let media = st
                    .track_title
                    .as_deref()
                    .map(|t| format!(" | 🎵 {t}"))
                    .unwrap_or_else(|| {
                        if st.media_playing {
                            match active_lang {
                                Language::ZhCn | Language::ZhTw => " | 🎵 播放中".to_string(),
                                Language::En => " | 🎵 Playing".to_string(),
                                Language::Ja => " | 🎵 再生中".to_string(),
                            }
                        } else {
                            String::new()
                        }
                    });
                let pom = st
                    .pomodoro_remaining_secs
                    .map(|s| format!(" | 🍅 {:02}:{:02}", s / 60, s % 60))
                    .unwrap_or_default();
                let ai_tag = if st.ai_ready {
                    " | 🤖 AI"
                } else if st.ai_enabled {
                    match active_lang {
                        Language::ZhCn => " | 🤖 AI(未配置)",
                        Language::ZhTw => " | 🤖 AI(未設定)",
                        Language::En => " | 🤖 AI(unconfigured)",
                        Language::Ja => " | 🤖 AI(未設定)",
                    }
                } else {
                    ""
                };
                match active_lang {
                    Language::ZhCn => println!(
                        "运行中 (PID {}) | 状态: {} | 动作: {} | 语言: {} | 缩放: {:.2}x{}{}{} | 位置: ({}, {}) | 运行: {}s",
                        st.pid, state, st.mood, active_lang.code(), st.scale, media, pom, ai_tag, st.right, st.bottom, st.uptime_secs
                    ),
                    Language::ZhTw => println!(
                        "運行中 (PID {}) | 狀態: {} | 動作: {} | 語言: {} | 縮放: {:.2}x{}{}{} | 位置: ({}, {}) | 運行: {}s",
                        st.pid, state, st.mood, active_lang.code(), st.scale, media, pom, ai_tag, st.right, st.bottom, st.uptime_secs
                    ),
                    Language::En => println!(
                        "Running (PID {}) | State: {} | Mood: {} | Lang: {} | Scale: {:.2}x{}{}{} | Pos: ({}, {}) | Uptime: {}s",
                        st.pid, state, st.mood, active_lang.code(), st.scale, media, pom, ai_tag, st.right, st.bottom, st.uptime_secs
                    ),
                    Language::Ja => println!(
                        "起動中 (PID {}) | 状態: {} | ポーズ: {} | 言語: {} | 倍率: {:.2}x{}{}{} | 位置: ({}, {}) | 稼働: {}s",
                        st.pid, state, st.mood, active_lang.code(), st.scale, media, pom, ai_tag, st.right, st.bottom, st.uptime_secs
                    ),
                }
            } else {
                println!("{raw}");
            }
            ExitCode::SUCCESS
        }
        _ => {
            if let Some(pid) = platform::is_daemon_running() {
                if json {
                    println!(r#"{{"running":true,"pid":{pid}}}"#);
                } else {
                    println!("Running (PID {pid})");
                }
                ExitCode::SUCCESS
            } else {
                if json {
                    println!(r#"{{"running":false}}"#);
                } else {
                    match lang {
                        Language::ZhCn => println!("未运行"),
                        Language::ZhTw => println!("未運行"),
                        Language::En => println!("Not running"),
                        Language::Ja => println!("未起動"),
                    }
                }
                ExitCode::SUCCESS
            }
        }
    }
}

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

fn warn_if_insecure_http_key(cfg: &AiConfig) {
    if cfg.is_remote_plaintext_http() && cfg.resolved_api_key().is_some() {
        eprintln!(
            "[hakimi-pet] warning: sending API key over plaintext http:// endpoint ({})",
            cfg.base_url.trim()
        );
    }
}

fn save_cfg_or_err(cfg: &AppConfig) -> bool {
    if let Err(e) = save_config(cfg) {
        eprintln!("hakimi-pet error: {e}");
        false
    } else {
        true
    }
}

fn read_secret_line_hidden(prompt: &str) -> Result<String, String> {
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

fn print_ai_unconfigured_error(lang: Language) {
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

fn cmd_ai_finish(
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

fn print_thinking_tty(lang: Language) -> bool {
    if !std::io::stderr().is_terminal() {
        return false;
    }
    eprint!("🐾 {}\r", msg_ai_thinking(lang));
    let _ = std::io::stderr().flush();
    true
}

fn clear_thinking_tty(printed: bool) {
    if printed {
        eprint!("\r\x1b[2K");
        let _ = std::io::stderr().flush();
    }
}

fn cmd_ask(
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
    if !cfg.ai.is_configured() {
        print_ai_unconfigured_error(lang);
        return ExitCode::FAILURE;
    }
    warn_if_insecure_http_key(&cfg.ai);
    let context = read_piped_stdin_capped(16_384);
    let use_memory = !no_memory && cfg.ai.memory_enabled();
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

struct DiagnoseArgs {
    cmd: String,
    exit_code: i32,
    cwd: Option<String>,
    err: Option<String>,
    new: bool,
    no_memory: bool,
    no_pet: bool,
    json: bool,
    note_parts: Vec<String>,
}

fn cmd_diagnose(lang: Language, args: DiagnoseArgs) -> ExitCode {
    let cfg = load_config();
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

    let use_memory = !args.no_memory && cfg.ai.memory_enabled();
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

fn main() -> ExitCode {
    let cli = Cli::parse();
    let cmd = cli.command.unwrap_or(Cmd::Toggle);
    let lang = cli_lang();

    match cmd {
        Cmd::Run => match platform::run_daemon() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("hakimi-pet error: {e}");
                ExitCode::FAILURE
            }
        },
        Cmd::Update => match check_latest_release() {
            UpdateStatus::UpToDate { latest } => {
                println!(
                    "{}",
                    crate::core::i18n::msg_update_up_to_date(lang, &latest)
                );
                println!("  current: v{APP_VERSION}");
                ExitCode::SUCCESS
            }
            UpdateStatus::Available { latest, url } => {
                println!("{}", crate::core::i18n::msg_update_available(lang, &latest));
                println!("  current: v{APP_VERSION} -> latest: {latest}");
                println!("  release: {url}");
                ExitCode::SUCCESS
            }
            UpdateStatus::Error(e) => {
                eprintln!("hakimi-pet update check failed: {e}");
                ExitCode::FAILURE
            }
            _ => ExitCode::SUCCESS,
        },
        Cmd::Start => cmd_start(lang),
        Cmd::Stop => cmd_stop(lang),
        Cmd::Restart => {
            if let Err(e) = platform::stop_daemon() {
                eprintln!("stop failed during restart: {e}");
                return ExitCode::FAILURE;
            }
            cmd_start(lang)
        }
        Cmd::Toggle => {
            if platform::is_daemon_running().is_some() {
                cmd_stop(lang)
            } else {
                cmd_start(lang)
            }
        }
        Cmd::Status { json } => cmd_status(lang, json),
        Cmd::Reset => match platform::send_ipc(&IpcRequest::ResetPos) {
            Ok(_) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("reset IPC failed: {e}");
                ExitCode::FAILURE
            }
        },
        Cmd::Mood { mood } => match Mood::from_str(&mood) {
            Ok(m) => match platform::send_ipc(&IpcRequest::Mood(m)) {
                Ok(_) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("mood IPC failed: {e}");
                    ExitCode::FAILURE
                }
            },
            Err(e) => {
                eprintln!("invalid mood '{mood}': {e}");
                ExitCode::FAILURE
            }
        },
        Cmd::Say {
            err_cmd,
            err_code,
            err_cwd,
            err_detail,
            text,
            mood,
            duration,
        } => {
            let parsed_mood = Mood::from_str(&mood).unwrap_or(Mood::Wink);
            let err_ctx = err_cmd
                .map(|c| c.trim().to_string())
                .filter(|c| !c.is_empty())
                .map(|cmd| FailedCmdContext {
                    cmd,
                    exit_code: err_code.unwrap_or(1),
                    cwd: err_cwd
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| ".".to_string()),
                    local_hint: err_detail
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),
                });
            match platform::send_ipc(&IpcRequest::Say {
                text,
                mood: parsed_mood,
                duration: duration.clamp(2, 60),
                err_ctx,
            }) {
                Ok(_) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("say IPC failed: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Cmd::Stealth { mode } => {
            let arg = match mode {
                StealthModeArg::On => Some(true),
                StealthModeArg::Off => Some(false),
                StealthModeArg::Toggle => None,
            };
            match platform::send_ipc(&IpcRequest::Stealth(arg)) {
                Ok(_) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("stealth IPC failed: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Cmd::Pomodoro { action, mins } => {
            if matches!(action, PomodoroArg::Status) {
                if let Ok(Some(raw)) = platform::send_ipc(&IpcRequest::Status) {
                    if let Ok(st) = serde_json::from_str::<StatusResponse>(&raw) {
                        match (lang, st.pomodoro_remaining_secs) {
                            (Language::ZhCn, Some(s)) => {
                                println!("🍅 番茄钟进行中，剩余 {:02}:{:02}", s / 60, s % 60)
                            }
                            (Language::ZhCn, None) => println!("番茄钟未开启"),
                            (Language::ZhTw, Some(s)) => {
                                println!("🍅 番茄鐘進行中，剩餘 {:02}:{:02}", s / 60, s % 60)
                            }
                            (Language::ZhTw, None) => println!("番茄鐘未開啟"),
                            (Language::En, Some(s)) => {
                                println!("🍅 Pomodoro active: {:02}:{:02} left", s / 60, s % 60)
                            }
                            (Language::En, None) => println!("Pomodoro inactive"),
                            (Language::Ja, Some(s)) => {
                                println!("🍅 ポモドーロ稼働中：残り {:02}:{:02}", s / 60, s % 60)
                            }
                            (Language::Ja, None) => println!("ポモドーロ未開始"),
                        }
                        return ExitCode::SUCCESS;
                    }
                }
                return ExitCode::FAILURE;
            }
            let act_str = match action {
                PomodoroArg::Start => "start",
                PomodoroArg::Stop => "stop",
                PomodoroArg::Toggle => "toggle",
                PomodoroArg::Status => unreachable!(),
            };
            match platform::send_ipc(&IpcRequest::Pomodoro {
                action: act_str.to_string(),
                mins: mins.map(|m| m.clamp(1, 120)),
            }) {
                Ok(Some(reply)) => {
                    println!("{reply}");
                    ExitCode::SUCCESS
                }
                _ => {
                    eprintln!("pomodoro IPC failed (is hakimi-pet running?)");
                    ExitCode::FAILURE
                }
            }
        }
        Cmd::Autostart { action } => match action {
            AutostartArg::Enable => match platform::autostart_enable() {
                Ok(()) => {
                    match lang {
                        Language::ZhCn => println!("🐾 已开启开机自启，喵！"),
                        Language::ZhTw => println!("🐾 已開啟開機自啟，喵！"),
                        Language::En => println!("🐾 Autostart enabled, nya!"),
                        Language::Ja => println!("🐾 自動起動を有効にしたにゃ！"),
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("autostart enable failed: {e}");
                    ExitCode::FAILURE
                }
            },
            AutostartArg::Disable => match platform::autostart_disable() {
                Ok(()) => {
                    match lang {
                        Language::ZhCn => println!("🐾 已关闭开机自启，喵。"),
                        Language::ZhTw => println!("🐾 已關閉開機自啟，喵。"),
                        Language::En => println!("🐾 Autostart disabled, nya."),
                        Language::Ja => println!("🐾 自動起動を無効にしたにゃ。"),
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("autostart disable failed: {e}");
                    ExitCode::FAILURE
                }
            },
            AutostartArg::Status => {
                let on = platform::autostart_status();
                match (lang, on) {
                    (Language::ZhCn, true) => println!("开机自启：已开启"),
                    (Language::ZhCn, false) => println!("开机自启：未开启"),
                    (Language::ZhTw, true) => println!("開機自啟：已開啟"),
                    (Language::ZhTw, false) => println!("開機自啟：未開啟"),
                    (Language::En, true) => println!("Autostart: enabled"),
                    (Language::En, false) => println!("Autostart: disabled"),
                    (Language::Ja, true) => println!("自動起動：有効"),
                    (Language::Ja, false) => println!("自動起動：無効"),
                }
                ExitCode::SUCCESS
            }
        },
        Cmd::Config { action, args } => match action.as_str() {
            "path" => {
                println!("{}", config_path().display());
                ExitCode::SUCCESS
            }
            "show" => {
                let cfg = load_config().redacted_clone();
                println!("{}", toml::to_string_pretty(&cfg).unwrap_or_default());
                ExitCode::SUCCESS
            }
            "reset" => {
                let cfg = AppConfig::default();
                if let Err(e) = save_config_force(&cfg) {
                    eprintln!("hakimi-pet error: {e}");
                    return ExitCode::FAILURE;
                }
                let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                println!("🐾 Reset config.toml to defaults.");
                ExitCode::SUCCESS
            }
            "reload" => match platform::send_ipc(&IpcRequest::ReloadConfig) {
                Ok(_) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("reload IPC failed: {e}");
                    ExitCode::FAILURE
                }
            },
            "scale" => {
                let Some(val) = args
                    .first()
                    .and_then(|v| v.parse::<f32>().ok())
                    .filter(|v| v.is_finite())
                else {
                    eprintln!("Usage: hakimi-pet config scale <0.6..1.8>");
                    return ExitCode::FAILURE;
                };
                let mut cfg = load_config();
                cfg.scale = val;
                cfg.clamp();
                if !save_cfg_or_err(&cfg) {
                    return ExitCode::FAILURE;
                }
                let _ = platform::send_ipc_or_ignore(&IpcRequest::SetScale(cfg.scale));
                println!("Scale -> {:.2}x", cfg.scale);
                ExitCode::SUCCESS
            }
            "lang" | "language" => {
                let Some(val) = args.first() else {
                    eprintln!("Usage: hakimi-pet config lang <zh-CN|zh-TW|en|ja|auto>");
                    return ExitCode::FAILURE;
                };
                let mut cfg = load_config();
                cfg.language = Language::normalize_config_spec(val);
                cfg.clamp();
                if !save_cfg_or_err(&cfg) {
                    return ExitCode::FAILURE;
                }
                let _ =
                    platform::send_ipc_or_ignore(&IpcRequest::SetLanguage(cfg.language.clone()));
                let resolved = cfg.resolved_language();
                println!("Language -> {} ({})", cfg.language, resolved.native_name());
                ExitCode::SUCCESS
            }
            "ai" => {
                let mut cfg = load_config();
                let sub = args.first().map(String::as_str).unwrap_or("status");
                let sub_val = args.get(1).map(String::as_str);
                match sub {
                    "on" | "enable" | "true" => {
                        cfg.ai.enabled = true;
                        cfg.clamp();
                        if !save_cfg_or_err(&cfg) {
                            return ExitCode::FAILURE;
                        }
                        let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                    }
                    "off" | "disable" | "false" => {
                        cfg.ai.enabled = false;
                        cfg.clamp();
                        if !save_cfg_or_err(&cfg) {
                            return ExitCode::FAILURE;
                        }
                        let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                    }
                    "providers" | "list" => {
                        for p in AI_PROVIDERS {
                            let url = if p.base_url.is_empty() {
                                "(custom)"
                            } else {
                                p.base_url
                            };
                            let mdl = p.models.first().copied().unwrap_or("-");
                            println!("{:<12} {:<10} {:<48} {}", p.id, p.api_format, url, mdl);
                        }
                        return ExitCode::SUCCESS;
                    }
                    "provider" => {
                        let Some(id) = sub_val else {
                            eprintln!("Usage: hakimi-pet config ai provider <id> (run 'config ai providers')");
                            return ExitCode::FAILURE;
                        };
                        cfg.ai.apply_provider_preset(id);
                        if !save_cfg_or_err(&cfg) {
                            return ExitCode::FAILURE;
                        }
                        let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                    }
                    "format" => {
                        let Some(fmt) = sub_val else {
                            eprintln!("Usage: hakimi-pet config ai format <auto|openai|openai-responses|anthropic|gemini|ollama>");
                            return ExitCode::FAILURE;
                        };
                        cfg.ai.api_format = fmt.to_string();
                        cfg.clamp();
                        if !save_cfg_or_err(&cfg) {
                            return ExitCode::FAILURE;
                        }
                        let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                    }
                    "model" => {
                        let Some(m) = sub_val else {
                            eprintln!("Usage: hakimi-pet config ai model <model_name>");
                            return ExitCode::FAILURE;
                        };
                        cfg.ai.set_model(m);
                        if !save_cfg_or_err(&cfg) {
                            return ExitCode::FAILURE;
                        }
                        let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                    }
                    "memory" => {
                        let m_sub = args.get(1).map(String::as_str);
                        let m_val = args.get(2).map(String::as_str);
                        match m_sub {
                            Some("clear" | "reset") => {
                                match m_val {
                                    Some("chat") => {
                                        crate::core::ai::clear_memory("chat");
                                        let _ = platform::send_ipc_or_ignore(
                                            &IpcRequest::ClearAiMemory {
                                                scope: Some("chat".to_string()),
                                            },
                                        );
                                        println!("🧹 Cleared AI chat memory.");
                                    }
                                    Some("ambient") => {
                                        crate::core::ai::clear_memory("ambient");
                                        let _ = platform::send_ipc_or_ignore(
                                            &IpcRequest::ClearAiMemory {
                                                scope: Some("ambient".to_string()),
                                            },
                                        );
                                        println!("🧹 Cleared AI ambient memory.");
                                    }
                                    None | Some("all") => {
                                        clear_all_memory();
                                        let _ = platform::send_ipc_or_ignore(
                                            &IpcRequest::ClearAiMemory { scope: None },
                                        );
                                        println!(
                                            "🧹 Cleared AI conversation memory (ambient + chat)."
                                        );
                                    }
                                    Some(other) => {
                                        eprintln!("Usage: hakimi-pet config ai memory clear [chat|ambient|all] (got '{other}')");
                                        return ExitCode::FAILURE;
                                    }
                                }
                                return ExitCode::SUCCESS;
                            }
                            Some("ttl") => {
                                let Some(mins) = m_val.and_then(|v| v.parse::<u64>().ok()) else {
                                    eprintln!("Usage: hakimi-pet config ai memory ttl <minutes (0..10080, 0=never)>");
                                    return ExitCode::FAILURE;
                                };
                                cfg.ai.memory_ttl_mins = mins;
                                cfg.clamp();
                                if !save_cfg_or_err(&cfg) {
                                    return ExitCode::FAILURE;
                                }
                                let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                            }
                            Some("turns") => {
                                match m_val {
                                    Some("unlimited" | "inf" | "∞") => {
                                        cfg.ai.set_memory_turns_preset(None);
                                    }
                                    Some(v) => {
                                        let Ok(turns) = v.parse::<usize>() else {
                                            eprintln!("Usage: hakimi-pet config ai memory turns <0..500|unlimited>");
                                            return ExitCode::FAILURE;
                                        };
                                        cfg.ai.set_memory_turns_preset(Some(turns));
                                    }
                                    None => {
                                        eprintln!("Usage: hakimi-pet config ai memory turns <0..500|unlimited>");
                                        return ExitCode::FAILURE;
                                    }
                                }
                                cfg.clamp();
                                if !save_cfg_or_err(&cfg) {
                                    return ExitCode::FAILURE;
                                }
                                let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                            }
                            Some("context") => {
                                let Some(chars) = m_val.and_then(|v| v.parse::<usize>().ok())
                                else {
                                    eprintln!(
                                        "Usage: hakimi-pet config ai memory context <4000..512000>"
                                    );
                                    return ExitCode::FAILURE;
                                };
                                cfg.ai.memory_context_chars = chars;
                                cfg.clamp();
                                if !save_cfg_or_err(&cfg) {
                                    return ExitCode::FAILURE;
                                }
                                let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                            }
                            Some("summary") => {
                                let Some(chars) = m_val.and_then(|v| v.parse::<usize>().ok())
                                else {
                                    eprintln!(
                                        "Usage: hakimi-pet config ai memory summary <400..32000>"
                                    );
                                    return ExitCode::FAILURE;
                                };
                                cfg.ai.memory_summary_chars = chars;
                                cfg.clamp();
                                if !save_cfg_or_err(&cfg) {
                                    return ExitCode::FAILURE;
                                }
                                let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                            }
                            Some("ratio") => {
                                let Some(pct) = m_val.and_then(|v| v.parse::<u8>().ok()) else {
                                    eprintln!("Usage: hakimi-pet config ai memory ratio <50..100>");
                                    return ExitCode::FAILURE;
                                };
                                cfg.ai.memory_compact_ratio = pct;
                                cfg.clamp();
                                if !save_cfg_or_err(&cfg) {
                                    return ExitCode::FAILURE;
                                }
                                let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                            }
                            None | Some("status" | "show") => {
                                let max_turns = cfg.ai.effective_memory_turns();
                                let (chat_budget, chat_sum, chat_ratio) =
                                    cfg.ai.effective_context_limits("chat");
                                let (amb_budget, amb_sum, amb_ratio) =
                                    cfg.ai.effective_context_limits("ambient");
                                let chat = load_memory_store_with_limits(
                                    "chat",
                                    max_turns,
                                    cfg.ai.memory_ttl_mins,
                                    chat_budget,
                                    chat_sum,
                                    chat_ratio,
                                );
                                let ambient = load_memory_store_with_limits(
                                    "ambient",
                                    max_turns,
                                    cfg.ai.memory_ttl_mins,
                                    amb_budget,
                                    amb_sum,
                                    amb_ratio,
                                );
                                let chat_chars: usize = chat
                                    .messages
                                    .iter()
                                    .map(|m| m.content.chars().count())
                                    .sum();
                                let amb_chars: usize = ambient
                                    .messages
                                    .iter()
                                    .map(|m| m.content.chars().count())
                                    .sum();
                                let now = crate::core::ai::unix_now_secs();
                                let fmt_age = |ts: u64| -> String {
                                    if ts == 0 {
                                        "n/a".to_string()
                                    } else {
                                        let secs = now.saturating_sub(ts);
                                        if secs < 60 {
                                            format!("{secs}s ago")
                                        } else {
                                            format!("{}m ago", secs / 60)
                                        }
                                    }
                                };
                                let turns_desc = if cfg.ai.memory_unlimited {
                                    "∞ (unlimited)".to_string()
                                } else {
                                    cfg.ai.memory_turns.to_string()
                                };
                                println!(
                                    "AI memory:\n  max_turns:     {}\n  context_chars: {} (compact at {}%)\n  summary_chars: {}\n  ttl_mins:      {} ({})\n  chat:          {} turns, {}/{} chars, summary {}/{} chars, active {} (session {})\n  ambient:       {} turns, {}/{} chars, summary {}/{} chars, active {} (session {})",
                                    turns_desc,
                                    chat_budget,
                                    chat_ratio,
                                    chat_sum,
                                    cfg.ai.memory_ttl_mins,
                                    if cfg.ai.memory_ttl_mins == 0 {
                                        "never expire"
                                    } else {
                                        "sliding"
                                    },
                                    chat.messages.len() / 2,
                                    chat_chars,
                                    chat_budget,
                                    chat.summary.chars().count(),
                                    chat_sum,
                                    fmt_age(chat.updated_at),
                                    chat.session_id,
                                    ambient.messages.len() / 2,
                                    amb_chars,
                                    amb_budget,
                                    ambient.summary.chars().count(),
                                    amb_sum,
                                    fmt_age(ambient.updated_at),
                                    ambient.session_id,
                                );
                                if !chat.summary.trim().is_empty() {
                                    println!(
                                        "  chat summary:\n    {}",
                                        chat.summary.replace('\n', "\n    ")
                                    );
                                }
                                if !chat.messages.is_empty() {
                                    println!("  recent chat:");
                                    let start = chat.messages.len().saturating_sub(6);
                                    for m in &chat.messages[start..] {
                                        let role = match m.role {
                                            crate::core::ai::ChatRole::User => "U",
                                            crate::core::ai::ChatRole::Assistant => "A",
                                        };
                                        let preview =
                                            clip_text_chars(&m.content.replace('\n', " "), 80);
                                        println!("    [{role}] {preview}");
                                    }
                                }
                                return ExitCode::SUCCESS;
                            }
                            Some("unlimited" | "inf" | "∞") => {
                                cfg.ai.set_memory_turns_preset(None);
                                cfg.clamp();
                                if !save_cfg_or_err(&cfg) {
                                    return ExitCode::FAILURE;
                                }
                                let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                            }
                            Some(other) => {
                                if let Ok(turns) = other.parse::<usize>() {
                                    cfg.ai.set_memory_turns_preset(Some(turns));
                                    cfg.clamp();
                                    if !save_cfg_or_err(&cfg) {
                                        return ExitCode::FAILURE;
                                    }
                                    let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                                } else {
                                    eprintln!(
                                        "Unknown memory subcommand '{other}', expected: status | <0..500|unlimited> | turns <N|unlimited> | context <chars> | summary <chars> | ratio <50..100> | ttl <mins> | clear"
                                    );
                                    return ExitCode::FAILURE;
                                }
                            }
                        }
                    }
                    "url" => {
                        let Some(u) = sub_val else {
                            eprintln!("Usage: hakimi-pet config ai url <base_url>");
                            return ExitCode::FAILURE;
                        };
                        let clean_url = u.trim().trim_end_matches('/');
                        if extract_url_host(clean_url).is_none() {
                            eprintln!(
                                "Invalid URL '{clean_url}': must start with http:// or https:// and include a valid host (without embedded credentials)"
                            );
                            return ExitCode::FAILURE;
                        }
                        let old_url = cfg.ai.base_url.trim().trim_end_matches('/').to_string();
                        let old_provider = cfg.ai.provider.clone();
                        cfg.ai.base_url = clean_url.to_string();
                        if !old_url.eq_ignore_ascii_case(clean_url) {
                            cfg.ai.api_key.clear();
                        }
                        let preset_url = cfg.ai.preset().base_url.trim_end_matches('/');
                        if preset_url.is_empty() || !preset_url.eq_ignore_ascii_case(clean_url) {
                            cfg.ai.provider = "custom".to_string();
                            if !old_provider.eq_ignore_ascii_case("custom") {
                                cfg.ai.api_format = "auto".to_string();
                            }
                        }
                        cfg.clamp();
                        if !save_cfg_or_err(&cfg) {
                            return ExitCode::FAILURE;
                        }
                        warn_if_insecure_http_key(&cfg.ai);
                        let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                    }
                    "key" => {
                        let raw_key = match sub_val {
                            Some("--stdin") => {
                                let mut buf = String::new();
                                if let Err(e) =
                                    std::io::Read::read_to_string(&mut std::io::stdin(), &mut buf)
                                {
                                    eprintln!("failed to read API key from stdin: {e}");
                                    return ExitCode::FAILURE;
                                }
                                buf
                            }
                            None => match read_secret_line_hidden("Enter AI API key: ") {
                                Ok(v) => v,
                                Err(e) => {
                                    eprintln!("{e}");
                                    return ExitCode::FAILURE;
                                }
                            },
                            Some(k) => {
                                eprintln!(
                                    "[hakimi-pet] warning: passing API key via command line exposes it in process lists/history; prefer `hakimi-pet config ai key --stdin` or no-arg interactive prompt"
                                );
                                k.to_string()
                            }
                        };
                        let valid_key = match validate_api_key(&raw_key) {
                            Ok(k) => k,
                            Err(e) => {
                                eprintln!("invalid API key: {e}");
                                return ExitCode::FAILURE;
                            }
                        };
                        cfg.ai.api_key = valid_key.clone();
                        cfg.clamp();
                        if !save_cfg_or_err(&cfg) {
                            return ExitCode::FAILURE;
                        }
                        let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                        println!(
                            "API key saved ({}) [file mode 0600 on Unix]",
                            AiConfig::masked_key_preview(&valid_key)
                        );
                    }
                    "test" => {
                        if !cfg.ai.is_configured() {
                            print_ai_unconfigured_error(lang);
                            return ExitCode::FAILURE;
                        }
                        warn_if_insecure_http_key(&cfg.ai);
                        let tty_spin = print_thinking_tty(lang);
                        let res = test_connection(&cfg.ai, lang);
                        clear_thinking_tty(tty_spin);
                        return cmd_ai_finish(lang, false, false, res);
                    }
                    "status" => {
                        warn_if_insecure_http_key(&cfg.ai);
                    }
                    other => {
                        eprintln!(
                            "Unknown config ai subcommand '{other}', expected: status | on | off | providers | provider <id> | format <fmt> | model <name> | url <base_url> | key <key> | memory <subcmd> | test"
                        );
                        return ExitCode::FAILURE;
                    }
                }
                let (_, key_src) = cfg.ai.resolved_api_key_with_source();
                let key_desc = match key_src {
                    ApiKeySource::Config => {
                        format!("config ({})", AiConfig::masked_key_preview(&cfg.ai.api_key))
                    }
                    ApiKeySource::Env(name) => format!("env ({name})"),
                    ApiKeySource::LoopbackNoKey => "loopback (none needed)".to_string(),
                    ApiKeySource::Missing => "missing".to_string(),
                };
                let max_turns = cfg.ai.effective_memory_turns();
                let (chat_budget, chat_sum, chat_ratio) = cfg.ai.effective_context_limits("chat");
                let (amb_budget, amb_sum, amb_ratio) = cfg.ai.effective_context_limits("ambient");
                let chat_store = load_memory_store_with_limits(
                    "chat",
                    max_turns,
                    cfg.ai.memory_ttl_mins,
                    chat_budget,
                    chat_sum,
                    chat_ratio,
                );
                let amb_store = load_memory_store_with_limits(
                    "ambient",
                    max_turns,
                    cfg.ai.memory_ttl_mins,
                    amb_budget,
                    amb_sum,
                    amb_ratio,
                );
                let chat_used = chat_store.messages.len() / 2;
                let amb_used = amb_store.messages.len() / 2;
                let chat_tag = if chat_store.summary.trim().is_empty() {
                    ""
                } else {
                    "+summary"
                };
                let amb_tag = if amb_store.summary.trim().is_empty() {
                    ""
                } else {
                    "+summary"
                };
                let turns_desc = if cfg.ai.memory_unlimited {
                    "∞".to_string()
                } else {
                    cfg.ai.memory_turns.to_string()
                };
                println!(
                    "AI companion: {}\n  provider: {} ({})\n  format:   {} -> {}\n  key:      {}\n  model:    {}\n  base_url: {}\n  memory:   {} turns, {}K ctx ({}% compact), {} summary, ttl {}m (chat: {}{}, ambient: {}{})",
                    if cfg.ai.enabled { "on" } else { "off" },
                    cfg.ai.provider,
                    cfg.ai.provider_label(lang),
                    cfg.ai.api_format,
                    cfg.ai.resolved_protocol().as_str(),
                    key_desc,
                    cfg.ai.model,
                    crate::core::config::redact_url_secrets(&cfg.ai.base_url),
                    turns_desc,
                    chat_budget / 1000,
                    chat_ratio,
                    chat_sum,
                    cfg.ai.memory_ttl_mins,
                    chat_used,
                    chat_tag,
                    amb_used,
                    amb_tag
                );
                ExitCode::SUCCESS
            }
            other => {
                eprintln!(
                    "Unknown config subcommand '{other}', expected: show | path | reset | reload | scale <0.6..1.8> | lang <zh-CN|zh-TW|en|ja|auto> | ai <subcmd>"
                );
                ExitCode::FAILURE
            }
        },
        Cmd::Ask {
            new,
            no_memory,
            no_pet,
            json,
            prompt,
        } => cmd_ask(lang, new, no_memory, no_pet, json, prompt),
        Cmd::Diagnose {
            cmd,
            exit_code,
            cwd,
            err,
            new,
            no_memory,
            no_pet,
            json,
            note,
        } => cmd_diagnose(
            lang,
            DiagnoseArgs {
                cmd,
                exit_code,
                cwd,
                err,
                new,
                no_memory,
                no_pet,
                json,
                note_parts: note,
            },
        ),
    }
}
