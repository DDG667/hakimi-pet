use super::*;
use serde_json::Value;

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
        gemini_generate_url(
            "https://generativelanguage.googleapis.com/v1beta",
            "gemini-2.5-flash"
        ),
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
    let r1 = parse_ai_reply(
        r#"{"mood":"shy","text":"才不是担心你熬夜呢，喵~"}"#,
        Mood::Wink,
    );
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

    let r3 = parse_ai_reply(
        r#"{"mood":"unknown_mood","text":"line1\n  line2"}"#,
        Mood::Sweat,
    );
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
        gemini_generate_url(
            "https://opencode.ai/inference/go/openai/v1",
            "opencode-go/gemini-4-argon"
        ),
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
        normalize_model_for_endpoint(
            "https://opencode.ai/inference/go/openai/v1",
            "opencode-go/deepseek-v4.1-flash"
        ),
        "deepseek-v4.1-flash"
    );
    assert_eq!(
        normalize_model_for_endpoint(
            "https://opencode.ai/inference/openai/v1",
            "opencode/gpt-6-luna"
        ),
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
        ChatMessage {
            role: ChatRole::Assistant,
            content: "orphan".to_string(),
            ts: now,
        },
        ChatMessage {
            role: ChatRole::User,
            content: "old".to_string(),
            ts: 100,
        },
        ChatMessage {
            role: ChatRole::Assistant,
            content: "old_a".to_string(),
            ts: 101,
        },
        ChatMessage {
            role: ChatRole::User,
            content: "u1".to_string(),
            ts: now - 10,
        },
        ChatMessage {
            role: ChatRole::User,
            content: "u1_fixed".to_string(),
            ts: now - 9,
        },
        ChatMessage {
            role: ChatRole::Assistant,
            content: "a1".to_string(),
            ts: now - 8,
        },
        ChatMessage {
            role: ChatRole::User,
            content: "u2".to_string(),
            ts: now - 5,
        },
        ChatMessage {
            role: ChatRole::Assistant,
            content: "a2".to_string(),
            ts: now - 4,
        },
        ChatMessage {
            role: ChatRole::User,
            content: "dangling".to_string(),
            ts: now - 1,
        },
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

    assert_eq!(
        build_responses_input(&[], "solo"),
        Value::String("solo".to_string())
    );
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
                content: r#"{"mood":"think","bubble":"缺失依赖","detail":"安装 pkgconf"}"#
                    .to_string(),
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
        ..Default::default()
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
        ..Default::default()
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
fn unlimited_turns_compacts_when_reaching_context_ratio() {
    let now = 20_000u64;
    let mut store = AiMemoryStore {
        session_id: "ses_inf".to_string(),
        summary: String::new(),
        updated_at: now,
        messages: (0..10)
            .flat_map(|i| {
                [
                    ChatMessage {
                        role: ChatRole::User,
                        content: format!("question {i}: {}", "u".repeat(90)),
                        ts: now - 100 + i as u64,
                    },
                    ChatMessage {
                        role: ChatRole::Assistant,
                        content: format!("answer {i}: {}", "a".repeat(90)),
                        ts: now - 100 + i as u64,
                    },
                ]
            })
            .collect(),
        ..Default::default()
    };
    // 10 turns * ~200 chars = ~2000 chars. With max_chars=2400 and ratio=80% (trigger=1920),
    // unlimited turns (usize::MAX) should trigger compaction down to ~60% (1440 chars) and populate summary.
    compact_memory_store_with_ratio(&mut store, usize::MAX, 120, now, 2_400, 600, 80);
    let total_chars: usize = store
        .messages
        .iter()
        .map(|m| m.content.chars().count())
        .sum();
    assert!(
        total_chars <= 1_440,
        "expected compacted chars <= 1440 (60% headroom target), got {total_chars}"
    );
    assert!(store.messages.len() >= 2 && store.messages.len() < 20);
    assert!(!store.summary.is_empty());
    assert!(store.summary.chars().count() <= 600);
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
        ..Default::default()
    };
    assert!(should_carry_chat_context(
        &store,
        "/tmp/app",
        "git status",
        now
    ));
    assert!(should_carry_chat_context(
        &store,
        "/other",
        "sudo cargo build",
        now
    ));
    assert!(!should_carry_chat_context(
        &store,
        "/other",
        "docker ps",
        now
    ));
    assert!(!should_carry_chat_context(
        &store,
        "/tmp/app",
        "cargo test",
        now + 20 * 60
    ));

    // Consecutive ambient poke dedup preserves media event
    let mut amb = vec![
        ChatMessage {
            role: ChatRole::User,
            content: "[media] Song A".to_string(),
            ts: 1,
        },
        ChatMessage {
            role: ChatRole::Assistant,
            content: "nice".to_string(),
            ts: 1,
        },
        ChatMessage {
            role: ChatRole::User,
            content: "[poke x1]".to_string(),
            ts: 2,
        },
        ChatMessage {
            role: ChatRole::Assistant,
            content: "meow1".to_string(),
            ts: 2,
        },
        ChatMessage {
            role: ChatRole::User,
            content: "[poke x2]".to_string(),
            ts: 3,
        },
        ChatMessage {
            role: ChatRole::Assistant,
            content: "meow2".to_string(),
            ts: 3,
        },
    ];
    dedup_consecutive_ambient_pokes(&mut amb);
    assert_eq!(amb.len(), 4);
    assert_eq!(amb[0].content, "[media] Song A");
    assert_eq!(amb[2].content, "[poke x2]");

    // Strict alternation merge for Anthropic & Gemini
    let odd = vec![
        ChatMessage {
            role: ChatRole::Assistant,
            content: "orphan".to_string(),
            ts: 1,
        },
        ChatMessage {
            role: ChatRole::User,
            content: "u1".to_string(),
            ts: 2,
        },
        ChatMessage {
            role: ChatRole::User,
            content: "u2".to_string(),
            ts: 3,
        },
        ChatMessage {
            role: ChatRole::Assistant,
            content: "a1".to_string(),
            ts: 4,
        },
        ChatMessage {
            role: ChatRole::User,
            content: "u3".to_string(),
            ts: 5,
        },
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

#[test]
fn concurrent_append_memory_turn_preserves_all_turns() {
    let scope = format!("test_lock_{}_{:08x}", std::process::id(), fastrand::u32(..));
    clear_memory(&scope);
    let mut handles = Vec::new();
    for i in 0..8usize {
        let sc = scope.clone();
        handles.push(std::thread::spawn(move || {
            append_memory_turn(
                &sc,
                &format!("question {i}"),
                &format!("answer {i}"),
                20,
                60,
                200,
                200,
            );
        }));
    }
    for h in handles {
        h.join().expect("worker thread panicked");
    }
    let store = load_memory_store(&scope, 20, 60);
    clear_memory(&scope);
    assert_eq!(
        store.messages.len(),
        16,
        "all 8 concurrent turns must be preserved"
    );
}

#[test]
fn query_preserving_urls_and_reasoning_model_rules_work() {
    let origin = ["http:", "", "127.0.0.1:8080"].join("/");
    let base = format!("{origin}/openai/deployments/gpt4?api-version=2024-06-01");
    assert_eq!(
        chat_completions_url(&base),
        format!("{origin}/openai/deployments/gpt4/chat/completions?api-version=2024-06-01")
    );
    let gem_base = format!("{origin}/v1beta?key=secret");
    assert_eq!(
        gemini_generate_url(&gem_base, "gemini-2.5-flash"),
        format!("{origin}/v1beta/models/gemini-2.5-flash:generateContent?key=secret")
    );
    assert!(!model_supports_temperature("openai/o4-mini"));
    assert!(!model_supports_temperature("deepseek-ai/DeepSeek-R1"));
    assert!(model_supports_temperature("openai/gpt-4o"));
    assert!(model_uses_max_completion_tokens("openai/o4-mini"));
    assert!(model_uses_max_completion_tokens("o3-mini"));
    assert!(!model_uses_max_completion_tokens("gpt-4o"));
}

#[test]
fn append_memory_turn_with_session_preserves_initial_session_id() {
    let scope = format!("test_sid_{}_{:08x}", std::process::id(), fastrand::u32(..));
    clear_memory(&scope);
    let store = append_memory_turn_with_session(
        &scope,
        "hello",
        "hi there",
        10,
        60,
        200,
        200,
        4000,
        600,
        80,
        Some("ses_fixed_123"),
    );
    assert_eq!(store.session_id, "ses_fixed_123");
    let reloaded = load_memory_store(&scope, 10, 60);
    clear_memory(&scope);
    assert_eq!(reloaded.session_id, "ses_fixed_123");
}

#[test]
fn memory_gen_prevents_resurrection_and_path_boundary_is_strict() {
    let scope = format!("test_gen_{}_{:08x}", std::process::id(), fastrand::u32(..));
    clear_memory(&scope);
    let g0 = memory_generation(&scope);
    assert_eq!(
        save_memory_store_if_gen(
            &scope,
            &AiMemoryStore {
                session_id: "s1".to_string(),
                summary: String::new(),
                updated_at: unix_now_secs(),
                messages: vec![
                    ChatMessage {
                        role: ChatRole::User,
                        content: "cwd /tmp".to_string(),
                        ts: unix_now_secs(),
                    },
                    ChatMessage {
                        role: ChatRole::Assistant,
                        content: "ok".to_string(),
                        ts: unix_now_secs(),
                    },
                ],
                ..Default::default()
            },
            g0,
        ),
        Ok(true)
    );
    clear_memory(&scope);
    // Stale generation write must fail without resurrecting file
    assert_eq!(
        save_memory_store_if_gen(
            &scope,
            &AiMemoryStore {
                session_id: "stale".to_string(),
                summary: String::new(),
                updated_at: unix_now_secs(),
                messages: vec![ChatMessage {
                    role: ChatRole::User,
                    content: "resurrect".to_string(),
                    ts: unix_now_secs(),
                }],
                ..Default::default()
            },
            g0,
        ),
        Ok(false)
    );
    assert!(load_memory_store(&scope, 10, 60).messages.is_empty());

    // Path boundary check: /tmp must NOT match /tmp/other
    let store = AiMemoryStore {
        session_id: "s2".to_string(),
        summary: String::new(),
        updated_at: unix_now_secs(),
        messages: vec![ChatMessage {
            role: ChatRole::User,
            content: "Error in /tmp/other/project".to_string(),
            ts: unix_now_secs(),
        }],
        ..Default::default()
    };
    assert!(!should_carry_chat_context(
        &store,
        "/tmp",
        "ls",
        unix_now_secs()
    ));
    assert!(should_carry_chat_context(
        &store,
        "/tmp/other/project",
        "ls",
        unix_now_secs()
    ));
}

#[test]
fn normalize_detail_preserves_windows_paths_and_keyless_json_is_not_shown() {
    let win = normalize_detail_text(r"Check C:\new\test\file.txt".to_string());
    assert_eq!(win, r"Check C:\new\test\file.txt");
    let escaped = normalize_detail_text("## Cause\\n- step one\\n\\tindented".to_string());
    assert_eq!(escaped, "## Cause\n- step one\n  indented");

    let reply = parse_ai_reply(r#"{"mood":"wink"}"#, Mood::Think);
    assert_eq!(reply.mood, Mood::Wink);
    assert_eq!(reply.bubble, "...");
    assert!(reply.detail.is_none());
}

#[test]
fn bounded_err_body_truncates_large_html_and_handles_invalid_utf8() {
    let mut raw = vec![b'<'; 20_000];
    raw.extend_from_slice(&[0xff, 0xfe]);
    let (text, truncated) = read_bounded_err_body(raw.as_slice(), 16 * 1024);
    assert!(truncated);
    assert_eq!(text.len(), 16 * 1024);
    let formatted = format_status_err_body(502, &text, truncated, &["sk-secret"]);
    assert!(formatted.starts_with("HTTP 502:"));
    assert!(formatted.contains("[truncated]"));

    let bad_utf8: &[u8] = b"err \xff\xfe sk-secret123 https://u:p@example.com?api_key=abc";
    let (small, small_trunc) = read_bounded_err_body(bad_utf8, 16 * 1024);
    assert!(!small_trunc);
    let safe = format_status_err_body(500, &small, small_trunc, &["sk-secret123"]);
    assert!(!safe.contains("sk-secret123"));
    assert!(!safe.contains("abc"));
    assert!(!safe.contains("u:p@"));
}

#[test]
fn persist_context_restart_corrupt_future_schema_clock_rollback_and_cleanup() {
    use crate::core::config::{ai_memory_path, AiConfig};
    let scope = format!(
        "test_persist_{}_{:08x}",
        std::process::id(),
        fastrand::u32(..)
    );
    let path = ai_memory_path(&scope);
    clear_memory(&scope);
    let g0 = memory_generation(&scope);
    let now = unix_now_secs();

    // 1. Restart recovery: write turns, drop, reload
    let saved = AiMemoryStore {
        session_id: "ses_persist".to_string(),
        summary: "prior summary".to_string(),
        updated_at: now + 3600, // Also tests future timestamp (clock rollback) no-underflow
        messages: vec![
            ChatMessage {
                role: ChatRole::User,
                content: "remember alpha".to_string(),
                ts: now + 3600,
            },
            ChatMessage {
                role: ChatRole::Assistant,
                content: "got alpha".to_string(),
                ts: now + 3600,
            },
        ],
        ..Default::default()
    };
    assert_eq!(save_memory_store_if_gen(&scope, &saved, g0), Ok(true));
    assert!(path.exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "AI memory file must have mode 0600");
    }
    let (reloaded, g_reloaded) = load_memory_store_with_gen(&scope, 10, 60, 12_000, 1_600, 80);
    assert_eq!(g_reloaded, g0);
    assert_eq!(reloaded.schema_version, CURRENT_MEMORY_SCHEMA_VERSION);
    assert_eq!(reloaded.session_id, "ses_persist");
    assert_eq!(reloaded.messages.len(), 2);
    assert_eq!(reloaded.messages[0].content, "remember alpha");
    assert_eq!(reloaded.messages[1].content, "got alpha");

    // 2. Disabled cleanup deletes file and bumps generation (L4)
    let disabled_cfg = AiConfig {
        persist_context: false,
        ..Default::default()
    };
    cleanup_memory_scopes_if_disabled_or_expired(&disabled_cfg, &[&scope]);
    assert!(!path.exists(), "disabled persist_context must delete file");
    assert!(
        memory_generation(&scope) > g0,
        "disabled cleanup must bump generation"
    );
    assert_eq!(save_memory_store_if_gen(&scope, &saved, g0), Ok(false));

    // 2b. Single-pass sync_and_load_scope_memory loads when enabled and clears + bumps gen when disabled
    let enabled_cfg = AiConfig {
        persist_context: true,
        memory_turns: 10,
        memory_ttl_mins: 60,
        ..Default::default()
    };
    let g_before_sync = memory_generation(&scope);
    assert_eq!(
        save_memory_store_if_gen(&scope, &saved, g_before_sync),
        Ok(true)
    );
    let (synced_store, synced_gen) = sync_and_load_scope_memory(&enabled_cfg, &scope, &[]);
    assert_eq!(synced_gen, g_before_sync);
    assert_eq!(synced_store.messages.len(), 2);
    assert_eq!(synced_store.generation, g_before_sync);
    let (disabled_store, disabled_gen) = sync_and_load_scope_memory(&disabled_cfg, &scope, &[]);
    assert!(disabled_store.messages.is_empty());
    assert!(disabled_gen > g_before_sync);
    assert!(!path.exists());

    // 3. Corrupted JSON quarantines without panic
    std::fs::write(&path, "{not valid json").unwrap();
    let corrupt_loaded = load_memory_store(&scope, 10, 60);
    assert!(corrupt_loaded.messages.is_empty());
    assert!(!path.exists());
    let _ = std::fs::remove_file(path.with_extension("json.corrupt"));

    // 4. Future schema_version is preserved read-only and never overwritten
    let future_json = r#"{"schema_version":99,"generation":7,"session_id":"future","messages":[]}"#;
    std::fs::write(&path, future_json).unwrap();
    let fut_loaded = load_memory_store(&scope, 10, 60);
    assert!(fut_loaded.messages.is_empty());
    assert!(path.exists(), "future schema file must NOT be deleted");
    assert!(save_memory_store_if_gen(&scope, &saved, memory_generation(&scope)).is_err());
    let _ = std::fs::remove_file(&path);

    // 5. Unix symlink attack refused
    #[cfg(unix)]
    {
        let victim = path.with_extension("victim");
        std::fs::write(&victim, "keep-me").unwrap();
        let _ = std::fs::remove_file(&path);
        std::os::unix::fs::symlink(&victim, &path).unwrap();
        assert!(save_memory_store_if_gen(&scope, &saved, memory_generation(&scope)).is_err());
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep-me");
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&victim);
    }

    // Cleanup test gen/lock files
    let _ = std::fs::remove_file(&path);
    if let Some(dir) = path.parent() {
        let _ = std::fs::remove_file(dir.join(format!(".hakimi-ai-{scope}.gen")));
        let _ = std::fs::remove_file(dir.join(format!(".hakimi-ai-{scope}.lock")));
    }
}
