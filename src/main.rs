mod core;
mod platform;
mod render;

use crate::core::config::{AppConfig, config_path, load_config, save_config};
use crate::core::i18n::Language;
use crate::core::ipc::{IpcRequest, StatusResponse};
use crate::core::mood::Mood;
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
    /// Show speech bubble with optional mood and duration
    Say {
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
        #[arg(default_value_t = 25)]
        mins: u64,
    },
    /// Manage desktop autostart (systemd user unit on Linux, Registry Run on Windows)
    Autostart {
        #[arg(value_enum, default_value_t = AutostartArg::Status)]
        action: AutostartArg,
    },
    /// Manage config.toml (show | path | reset | reload | scale <0.6..1.8> | lang <zh-CN|zh-TW|en|ja|auto>)
    Config {
        #[arg(default_value = "show")]
        action: String,
        value: Option<String>,
    },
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
                println!("{raw}");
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
                match active_lang {
                    Language::ZhCn => println!(
                        "运行中 (PID {}) | 状态: {} | 动作: {} | 语言: {} | 缩放: {:.2}x{}{} | 位置: ({}, {}) | 运行: {}s",
                        st.pid, state, st.mood, active_lang.code(), st.scale, media, pom, st.right, st.bottom, st.uptime_secs
                    ),
                    Language::ZhTw => println!(
                        "運行中 (PID {}) | 狀態: {} | 動作: {} | 語言: {} | 縮放: {:.2}x{}{} | 位置: ({}, {}) | 運行: {}s",
                        st.pid, state, st.mood, active_lang.code(), st.scale, media, pom, st.right, st.bottom, st.uptime_secs
                    ),
                    Language::En => println!(
                        "Running (PID {}) | State: {} | Mood: {} | Lang: {} | Scale: {:.2}x{}{} | Pos: ({}, {}) | Uptime: {}s",
                        st.pid, state, st.mood, active_lang.code(), st.scale, media, pom, st.right, st.bottom, st.uptime_secs
                    ),
                    Language::Ja => println!(
                        "起動中 (PID {}) | 状態: {} | ポーズ: {} | 言語: {} | 倍率: {:.2}x{}{} | 位置: ({}, {}) | 稼働: {}s",
                        st.pid, state, st.mood, active_lang.code(), st.scale, media, pom, st.right, st.bottom, st.uptime_secs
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
        Cmd::Start => cmd_start(lang),
        Cmd::Stop => cmd_stop(lang),
        Cmd::Restart => {
            let _ = cmd_stop(lang);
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
        Cmd::Reset => {
            let _ = platform::send_ipc_or_ignore(&IpcRequest::ResetPos);
            ExitCode::SUCCESS
        }
        Cmd::Mood { mood } => match Mood::from_str(&mood) {
            Ok(m) => {
                let _ = platform::send_ipc_or_ignore(&IpcRequest::Mood(m));
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("invalid mood '{mood}': {e}");
                ExitCode::FAILURE
            }
        },
        Cmd::Say {
            text,
            mood,
            duration,
        } => {
            let parsed_mood = Mood::from_str(&mood).unwrap_or(Mood::Wink);
            let _ = platform::send_ipc_or_ignore(&IpcRequest::Say {
                text,
                mood: parsed_mood,
                duration: duration.clamp(2, 60),
            });
            ExitCode::SUCCESS
        }
        Cmd::Stealth { mode } => {
            let arg = match mode {
                StealthModeArg::On => Some(true),
                StealthModeArg::Off => Some(false),
                StealthModeArg::Toggle => None,
            };
            let _ = platform::send_ipc_or_ignore(&IpcRequest::Stealth(arg));
            ExitCode::SUCCESS
        }
        Cmd::Pomodoro { action, mins } => {
            if matches!(action, PomodoroArg::Status) {
                if let Ok(Some(raw)) = platform::send_ipc(&IpcRequest::Status) {
                    if let Ok(st) = serde_json::from_str::<StatusResponse>(&raw) {
                        match (lang, st.pomodoro_remaining_secs) {
                            (Language::ZhCn, Some(s)) => println!("🍅 番茄钟进行中，剩余 {:02}:{:02}", s / 60, s % 60),
                            (Language::ZhCn, None) => println!("番茄钟未开启"),
                            (Language::ZhTw, Some(s)) => println!("🍅 番茄鐘進行中，剩餘 {:02}:{:02}", s / 60, s % 60),
                            (Language::ZhTw, None) => println!("番茄鐘未開啟"),
                            (Language::En, Some(s)) => println!("🍅 Pomodoro active: {:02}:{:02} left", s / 60, s % 60),
                            (Language::En, None) => println!("Pomodoro inactive"),
                            (Language::Ja, Some(s)) => println!("🍅 ポモドーロ稼働中：残り {:02}:{:02}", s / 60, s % 60),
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
                mins: Some(mins.clamp(1, 120)),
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
        Cmd::Config { action, value } => match action.as_str() {
            "path" => {
                println!("{}", config_path().display());
                ExitCode::SUCCESS
            }
            "show" => {
                let cfg = load_config();
                println!("{}", toml::to_string_pretty(&cfg).unwrap_or_default());
                ExitCode::SUCCESS
            }
            "reset" => {
                let cfg = AppConfig::default();
                save_config(&cfg);
                let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                println!("🐾 Reset config.toml to defaults.");
                ExitCode::SUCCESS
            }
            "reload" => {
                let _ = platform::send_ipc_or_ignore(&IpcRequest::ReloadConfig);
                ExitCode::SUCCESS
            }
            "scale" => {
                let Some(val) = value.and_then(|v| v.parse::<f32>().ok()) else {
                    eprintln!("Usage: hakimi-pet config scale <0.6..1.8>");
                    return ExitCode::FAILURE;
                };
                let mut cfg = load_config();
                cfg.scale = val;
                cfg.clamp();
                save_config(&cfg);
                let _ = platform::send_ipc_or_ignore(&IpcRequest::SetScale(cfg.scale));
                println!("Scale -> {:.2}x", cfg.scale);
                ExitCode::SUCCESS
            }
            "lang" | "language" => {
                let Some(val) = value else {
                    eprintln!("Usage: hakimi-pet config lang <zh-CN|zh-TW|en|ja|auto>");
                    return ExitCode::FAILURE;
                };
                let mut cfg = load_config();
                cfg.language = Language::normalize_config_spec(&val);
                cfg.clamp();
                save_config(&cfg);
                let _ = platform::send_ipc_or_ignore(&IpcRequest::SetLanguage(cfg.language.clone()));
                let resolved = cfg.resolved_language();
                println!("Language -> {} ({})", cfg.language, resolved.native_name());
                ExitCode::SUCCESS
            }
            other => {
                eprintln!(
                    "Unknown config subcommand '{other}', expected: show | path | reset | reload | scale <0.6..1.8> | lang <zh-CN|zh-TW|en|ja|auto>"
                );
                ExitCode::FAILURE
            }
        },
    }
}
