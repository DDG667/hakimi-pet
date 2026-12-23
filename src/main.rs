mod cli;

use hakimi_pet::{core, platform};

use crate::cli::ai_cmd::{cmd_ask, cmd_diagnose, DiagnoseArgs};
use crate::cli::config_cmd::cmd_config;
use crate::cli::pack_cmd::{cmd_pack_import, cmd_pack_list, cmd_pack_use, cmd_pack_validate};
use crate::core::config::load_config;
use crate::core::i18n::Language;
use crate::core::ipc::{FailedCmdContext, IpcRequest, StatusResponse};
use crate::core::mood::Mood;
use crate::core::update::{
    acquire_update_lock, check_latest_release, perform_self_update_locked,
    resolve_current_exe_for_update, run_windows_update_helper, UpdateOutcome, UpdateStage,
    UpdateStatus, APP_VERSION,
};
use clap::{Parser, Subcommand, ValueEnum};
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
    /// Manage character persona & sprite packs (list | use | validate)
    Pack {
        #[command(subcommand)]
        action: PackCmd,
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
    /// Check GitHub Releases for a newer version (or download & install with SHA-256 verification)
    Update {
        /// Only check for updates without downloading or installing
        #[arg(long)]
        check: bool,
    },
    /// Internal Windows deferred binary replacement helper
    #[command(hide = true)]
    ApplyUpdateHelper {
        #[arg(long)]
        wait_pid: u32,
        #[arg(long)]
        src: std::path::PathBuf,
        #[arg(long)]
        dst: std::path::PathBuf,
        #[arg(long)]
        relaunch: bool,
    },
    /// Run desktop pet daemon in foreground
    Run,
}

#[derive(Subcommand)]
enum PackCmd {
    /// List built-in and discovered external character packs
    List {
        /// Print machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Validate and activate a character pack by id
    Use {
        /// Pack id (use "hakimi" to restore built-in default)
        id: String,
    },
    /// Validate a character pack directory without activating it
    Validate {
        /// Path to pack directory containing pack.toml
        path: std::path::PathBuf,
    },
    /// Import, validate, and activate a character pack from a .zip archive
    Import {
        /// Path to character pack .zip file
        zip_path: std::path::PathBuf,
    },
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
        Cmd::Update { check } => {
            if check {
                return match check_latest_release() {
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
                };
            }
            let update_lock = match acquire_update_lock() {
                Ok(guard) => guard,
                Err(e) => {
                    eprintln!("hakimi-pet update failed: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let target_exe = match resolve_current_exe_for_update() {
                Ok(path) => path,
                Err(e) => {
                    eprintln!("hakimi-pet update failed: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let was_running = platform::is_daemon_running().is_some();
            match perform_self_update_locked(
                &update_lock,
                &target_exe,
                |st| match st {
                    UpdateStatus::Updating { latest, stage } => {
                        let s = match stage {
                            UpdateStage::Downloading => "downloading",
                            UpdateStage::Verifying => "verifying SHA-256",
                            UpdateStage::Installing => "installing",
                        };
                        println!("🐾 Updating to {latest}: {s}...");
                    }
                    UpdateStatus::Restarting { latest } => {
                        println!("🐾 Updated to {latest}, restarting...");
                    }
                    _ => {}
                },
                false,
            ) {
                Ok(UpdateOutcome::AlreadyUpToDate { latest }) => {
                    println!(
                        "{}",
                        crate::core::i18n::msg_update_up_to_date(lang, &latest)
                    );
                    println!("  current: v{APP_VERSION}");
                    ExitCode::SUCCESS
                }
                Ok(UpdateOutcome::UpdatedAndRestarting { latest, .. }) => {
                    println!(
                        "🐾 Updated hakimi-pet to {latest} (HTTPS + SHA-256 verified; offline signature not yet enabled)!"
                    );
                    if was_running {
                        if let Err(e) = platform::stop_daemon() {
                            eprintln!("warning: failed to stop old daemon: {e}");
                        }
                        if let Err(e) = std::process::Command::new(&target_exe)
                            .arg("start")
                            .status()
                        {
                            eprintln!(
                                "warning: failed to restart daemon at {}: {e}",
                                target_exe.display()
                            );
                        }
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("hakimi-pet update failed: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Cmd::ApplyUpdateHelper {
            wait_pid,
            src,
            dst,
            relaunch,
        } => match run_windows_update_helper(wait_pid, &src, &dst, relaunch) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("apply-update-helper failed: {e}");
                ExitCode::FAILURE
            }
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
            AutostartArg::Enable => match platform::set_autostart_enabled(true) {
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
            AutostartArg::Disable => match platform::set_autostart_enabled(false) {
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
                let on = platform::is_autostart_enabled();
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
        Cmd::Config { action, args } => cmd_config(lang, &action, &args),
        Cmd::Pack { action } => match action {
            PackCmd::List { json } => cmd_pack_list(json),
            PackCmd::Use { id } => cmd_pack_use(&id),
            PackCmd::Validate { path } => cmd_pack_validate(&path),
            PackCmd::Import { zip_path } => cmd_pack_import(&zip_path),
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
