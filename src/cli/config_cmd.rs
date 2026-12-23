use crate::cli::ai_cmd::{
    clear_thinking_tty, cmd_ai_finish, print_ai_unconfigured_error, print_thinking_tty,
    read_secret_line_hidden, save_cfg_or_err, warn_if_insecure_http_key,
};
use crate::core::ai::{
    clear_all_memory, clip_text_chars, load_memory_store_with_limits, test_connection,
};
use crate::core::config::{
    config_path, extract_url_host, load_config, save_config_force, validate_api_key, AiConfig,
    ApiKeySource, AppConfig, AI_PROVIDERS,
};
use crate::core::i18n::Language;
use crate::core::ipc::IpcRequest;
use crate::platform;
use std::process::ExitCode;

#[derive(Debug, PartialEq, Eq)]
enum KeyArgMode<'a> {
    Stdin,
    Interactive,
    Help,
    Positional(&'a str),
}

fn parse_config_ai_key_args(args: &[String]) -> Result<KeyArgMode<'_>, String> {
    match args {
        [] => Ok(KeyArgMode::Interactive),
        [flag] if flag == "--stdin" => Ok(KeyArgMode::Stdin),
        [flag] if flag == "-h" || flag == "--help" => Ok(KeyArgMode::Help),
        [val] => {
            if val.trim().is_empty() {
                Err(
                    "API key cannot be empty; usage: hakimi-pet config ai key [--stdin]"
                        .to_string(),
                )
            } else {
                Ok(KeyArgMode::Positional(val.as_str()))
            }
        }
        _ => Err("too many arguments; usage: hakimi-pet config ai key [--stdin]".to_string()),
    }
}

pub(crate) fn cmd_config(lang: Language, action: &str, args: &[String]) -> ExitCode {
    if action == "ai" {
        let cfg = load_config();
        let _ = crate::core::packs::reload_active_pack(&cfg.active_pack);
    }
    match action {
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
            let _ = platform::send_ipc_or_ignore(&IpcRequest::SetLanguage(cfg.language.clone()));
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
                        eprintln!(
                            "Usage: hakimi-pet config ai provider <id> (run 'config ai providers')"
                        );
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
                                    let _ =
                                        platform::send_ipc_or_ignore(&IpcRequest::ClearAiMemory {
                                            scope: Some("chat".to_string()),
                                        });
                                    println!("🧹 Cleared AI chat memory.");
                                }
                                Some("ambient") => {
                                    crate::core::ai::clear_memory("ambient");
                                    let _ =
                                        platform::send_ipc_or_ignore(&IpcRequest::ClearAiMemory {
                                            scope: Some("ambient".to_string()),
                                        });
                                    println!("🧹 Cleared AI ambient memory.");
                                }
                                None | Some("all") => {
                                    clear_all_memory();
                                    let _ =
                                        platform::send_ipc_or_ignore(&IpcRequest::ClearAiMemory {
                                            scope: None,
                                        });
                                    println!("🧹 Cleared AI conversation memory (ambient + chat).");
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
                            let Some(chars) = m_val.and_then(|v| v.parse::<usize>().ok()) else {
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
                            let Some(chars) = m_val.and_then(|v| v.parse::<usize>().ok()) else {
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
                    let mode = match parse_config_ai_key_args(&args[1..]) {
                        Ok(m) => m,
                        Err(e) => {
                            eprintln!("hakimi-pet error: {e}");
                            return ExitCode::FAILURE;
                        }
                    };
                    let raw_key = match mode {
                        KeyArgMode::Help => {
                            println!("Usage: hakimi-pet config ai key [--stdin]");
                            println!("  (no args)   Prompt interactively with hidden input");
                            println!("  --stdin     Read API key from stdin (max 4 KiB)");
                            println!("  Note: prefer HAKIMI_AI_API_KEY env var for automation.");
                            return ExitCode::SUCCESS;
                        }
                        KeyArgMode::Stdin => {
                            let mut buf = String::new();
                            if let Err(e) = std::io::Read::read_to_string(
                                &mut std::io::Read::take(std::io::stdin(), 4096),
                                &mut buf,
                            ) {
                                eprintln!("failed to read API key from stdin: {e}");
                                return ExitCode::FAILURE;
                            }
                            buf
                        }
                        KeyArgMode::Interactive => {
                            match read_secret_line_hidden("Enter AI API key: ") {
                                Ok(v) => v,
                                Err(e) => {
                                    eprintln!("{e}");
                                    return ExitCode::FAILURE;
                                }
                            }
                        }
                        KeyArgMode::Positional(k) => {
                            eprintln!(
                                "[hakimi-pet] warning: passing API key via command line exposes it in process lists/history; prefer HAKIMI_AI_API_KEY, `hakimi-pet config ai key --stdin`, or no-arg interactive prompt"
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
                            "Unknown config ai subcommand '{other}', expected: status | on | off | providers | provider <id> | format <fmt> | model <name> | url <base_url> | key [--stdin] | memory <subcmd> | test"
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_config_ai_key_args_enforces_boundaries() {
        assert_eq!(parse_config_ai_key_args(&[]), Ok(KeyArgMode::Interactive));
        assert_eq!(
            parse_config_ai_key_args(&["--stdin".to_string()]),
            Ok(KeyArgMode::Stdin)
        );
        assert_eq!(
            parse_config_ai_key_args(&["--help".to_string()]),
            Ok(KeyArgMode::Help)
        );
        assert_eq!(
            parse_config_ai_key_args(&["sk-test".to_string()]),
            Ok(KeyArgMode::Positional("sk-test"))
        );
        assert!(parse_config_ai_key_args(&["   ".to_string()]).is_err());
        let err = parse_config_ai_key_args(&["sk-secret-1".to_string(), "extra".to_string()])
            .unwrap_err();
        assert!(!err.contains("sk-secret-1"));
        assert!(!err.contains("extra"));
    }
}
