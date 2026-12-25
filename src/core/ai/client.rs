use super::memory::{
    append_memory_turn_if_gen_for_pack, clip_text_chars, compact_memory_store_with_ratio,
    compose_system_with_summary, format_ambient_user_memory, format_chat_reply_memory,
    generate_opencode_session_id, load_memory_store_with_limits_for_pack,
    memory_generation_for_pack, save_memory_store_if_gen_for_pack, should_carry_chat_context,
    unix_now_secs, AiMemoryStore,
};
use super::protocol::{
    anthropic_messages_url, build_anthropic_messages, build_gemini_contents, build_openai_messages,
    build_responses_input, chat_completions_url, gemini_generate_url, model_supports_temperature,
    model_uses_max_completion_tokens, normalize_model_for_endpoint, ollama_chat_url,
    openai_responses_url, parse_ai_reply, sanitize_bubble,
};
use super::{
    build_ambient_prompts, build_ask_user_prompt, build_diagnose_user_prompt,
    diagnose_system_prompt, lang_instruction, persona_block, AiReply, AiRequest, AiResult,
    AiTrigger, ChatMessage, ChatRole, DiagnoseInput, ALL_MOOD_LIST,
};
use crate::core::config::{
    redact_secrets_in_text, url_matches_domain, validate_api_key, warn_once_if_insecure_http_key,
    AiConfig, AiProtocol,
};
use crate::core::i18n::Language;
use crate::core::mood::Mood;
use serde_json::{json, Value};
use std::io::Read;
use std::time::Duration;

const MAX_AI_RESPONSE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_ERR_BODY_BYTES: usize = 16 * 1024;

pub(crate) fn read_bounded_err_body<R: Read>(reader: R, max_bytes: usize) -> (String, bool) {
    let mut bytes = Vec::new();
    let _ = reader
        .take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut bytes);
    let truncated = bytes.len() > max_bytes;
    if truncated {
        bytes.truncate(max_bytes);
    }
    (String::from_utf8_lossy(&bytes).into_owned(), truncated)
}

pub(crate) fn format_status_err_body(
    code: u16,
    raw_body: &str,
    truncated: bool,
    secrets: &[&str],
) -> String {
    let mut detail = serde_json::from_str::<Value>(raw_body)
        .ok()
        .and_then(|v| {
            v.get("error")
                .and_then(|e| e.get("message").or(Some(e)))
                .or_else(|| v.get("message"))
                .and_then(|m| m.as_str())
                .map(str::to_string)
        })
        .unwrap_or_else(|| sanitize_bubble(raw_body, 120));
    if truncated && !detail.contains("[truncated]") {
        if detail.is_empty() {
            detail = "[truncated]".to_string();
        } else {
            detail.push_str(" [truncated]");
        }
    }
    let safe_detail = redact_secrets_in_text(&detail, secrets);
    if safe_detail.is_empty() {
        format!("HTTP {code}")
    } else {
        format!("HTTP {code}: {safe_detail}")
    }
}

fn format_ureq_err(err: ureq::Error, api_key: Option<&str>) -> String {
    let secrets: Vec<&str> = api_key.into_iter().collect();
    match err {
        ureq::Error::Status(code, r) => {
            let (body, truncated) = read_bounded_err_body(r.into_reader(), MAX_ERR_BODY_BYTES);
            format_status_err_body(code, &body, truncated, &secrets)
        }
        ureq::Error::Transport(t) => {
            format!(
                "request failed: {}",
                redact_secrets_in_text(&t.to_string(), &secrets)
            )
        }
    }
}

fn read_json_capped(resp: ureq::Response) -> Result<Value, String> {
    let mut bytes = Vec::new();
    resp.into_reader()
        .take(MAX_AI_RESPONSE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("failed to read response body: {e}"))?;
    if bytes.len() as u64 > MAX_AI_RESPONSE_BYTES {
        return Err("response body exceeded 2 MiB limit".to_string());
    }
    serde_json::from_slice(&bytes).map_err(|e| format!("invalid JSON response: {e}"))
}

fn is_azure_openai_url(url_lower: &str) -> bool {
    url_matches_domain(url_lower, "openai.azure.com")
        || url_matches_domain(url_lower, "cognitiveservices.azure.com")
        || url_matches_domain(url_lower, "services.ai.azure.com")
}

fn build_agent(cfg: &AiConfig) -> ureq::Agent {
    let connect_ms = cfg.timeout_ms.clamp(1_000, 10_000);
    let mut builder = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_millis(connect_ms))
        .timeout(Duration::from_millis(cfg.timeout_ms))
        .redirects(0);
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
    req = req.set(
        "User-Agent",
        concat!("hakimi-pet/", env!("CARGO_PKG_VERSION")),
    );
    if url_matches_domain(url_lower, "opencode.ai") {
        let sid = session_id
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(generate_opencode_session_id);
        let rid = format!("req_{:016x}", fastrand::u64(..));
        req = req
            .set("x-opencode-session", &sid)
            .set("x-opencode-request", &rid);
    }
    if url_matches_domain(url_lower, "openrouter.ai") {
        req = req
            .set("HTTP-Referer", "https://github.com/DDG667/hakimi-pet")
            .set("X-Title", "hakimi-pet");
    }
    req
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
    let api_key = match cfg.resolved_api_key() {
        Some(raw) => Some(validate_api_key(&raw)?),
        None => None,
    };
    if api_key.is_none() && !cfg.is_loopback_endpoint() {
        return Err(
            "AI API key is not configured (set HAKIMI_AI_API_KEY or [ai].api_key)".to_string(),
        );
    }
    warn_once_if_insecure_http_key(cfg);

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
            session_id,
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
    });
    if let Some(map) = payload.as_object_mut() {
        let token_key = if model_uses_max_completion_tokens(&model) {
            "max_completion_tokens"
        } else {
            "max_tokens"
        };
        map.insert(token_key.to_string(), json!(max_tokens));
        if model_supports_temperature(&model) {
            map.insert("temperature".to_string(), json!(temperature));
        }
    }

    let mut req = agent
        .post(&url)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json");
    if let Some(key) = api_key {
        if is_azure_openai_url(&url_lower) {
            req = req.set("api-key", key);
        } else {
            req = req.set("Authorization", &format!("Bearer {key}"));
        }
    }
    req = apply_common_headers(req, &url_lower, session_id);

    let resp = req
        .send_json(payload)
        .map_err(|e| format_ureq_err(e, api_key))?;
    let body = read_json_capped(resp)?;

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
            .filter(|p| {
                matches!(
                    p.get("type").and_then(|t| t.as_str()),
                    None | Some("text") | Some("output_text")
                )
            })
            .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
            .collect::<Vec<_>>()
            .join("\n");
        if !joined.trim().is_empty() {
            return Ok(joined);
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
        if is_azure_openai_url(&url_lower) {
            req = req.set("api-key", key);
        } else {
            req = req.set("Authorization", &format!("Bearer {key}"));
        }
    }
    req = apply_common_headers(req, &url_lower, session_id);
    let resp = req
        .send_json(payload)
        .map_err(|e| format_ureq_err(e, api_key))?;
    let body = read_json_capped(resp)?;

    if let Some(s) = body.get("output_text").and_then(|v| v.as_str()) {
        if !s.trim().is_empty() {
            return Ok(s.to_string());
        }
    }
    if let Some(outputs) = body.get("output").and_then(|v| v.as_array()) {
        let mut parts = Vec::new();
        for item in outputs {
            if let Some(item_type) = item.get("type").and_then(|v| v.as_str()) {
                if item_type != "message" {
                    continue;
                }
            }
            if let Some(contents) = item.get("content").and_then(|v| v.as_array()) {
                for c in contents {
                    if let Some(c_type) = c.get("type").and_then(|v| v.as_str()) {
                        if !matches!(c_type, "output_text" | "text") {
                            continue;
                        }
                    }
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
    let resp = req
        .send_json(payload)
        .map_err(|e| format_ureq_err(e, api_key))?;
    let body = read_json_capped(resp)?;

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
    let resp = req
        .send_json(payload)
        .map_err(|e| format_ureq_err(e, api_key))?;
    let body = read_json_capped(resp)?;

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
    session_id: Option<&str>,
    temperature: f32,
    max_tokens: u32,
) -> Result<String, String> {
    let url = ollama_chat_url(&cfg.base_url);
    let url_lower = url.to_ascii_lowercase();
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
    req = apply_common_headers(req, &url_lower, session_id);
    let resp = req
        .send_json(payload)
        .map_err(|e| format_ureq_err(e, api_key))?;
    let body = read_json_capped(resp)?;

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

pub fn execute_ambient_request(req: AiRequest) -> AiResult {
    if let AiTrigger::DiagnoseBubble {
        command,
        exit_code,
        cwd,
        local_hint,
    } = req.trigger
    {
        let req_pack_id = crate::core::packs::active_pack_id();
        let now = unix_now_secs();
        let mem_enabled = req.config.persist_context && req.config.memory_enabled();
        let max_turns = req.config.effective_memory_turns();
        let (max_chars, max_summary_chars, compact_ratio) =
            req.config.effective_context_limits("chat");
        let store = if mem_enabled {
            load_memory_store_with_limits_for_pack(
                &req_pack_id,
                "chat",
                max_turns,
                req.config.memory_ttl_mins,
                max_chars,
                max_summary_chars,
                compact_ratio,
            )
        } else {
            AiMemoryStore::default()
        };
        let carry = mem_enabled && should_carry_chat_context(&store, &cwd, &command, now);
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
        let carried_summary = if carry {
            store.summary.clone()
        } else {
            String::new()
        };
        let start_gen = memory_generation_for_pack(&req_pack_id, "chat");
        let user_prompt = build_diagnose_user_prompt(&diag_input);
        let reply = diagnose(
            &req.config,
            req.lang,
            &diag_input,
            history,
            summary,
            Some(sid.as_str()),
        );
        if mem_enabled {
            if let Ok(ref r) = reply {
                let ts = unix_now_secs();
                if carry {
                    let _ = append_memory_turn_if_gen_for_pack(
                        &req_pack_id,
                        "chat",
                        &user_prompt,
                        &format_chat_reply_memory(r, 2000),
                        max_turns,
                        req.config.memory_ttl_mins,
                        1600,
                        2200,
                        max_chars,
                        max_summary_chars,
                        compact_ratio,
                        None,
                        start_gen,
                    );
                } else {
                    let mut fresh = AiMemoryStore {
                        schema_version: super::CURRENT_MEMORY_SCHEMA_VERSION,
                        generation: start_gen,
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
                    compact_memory_store_with_ratio(
                        &mut fresh,
                        max_turns,
                        req.config.memory_ttl_mins,
                        ts,
                        max_chars,
                        max_summary_chars,
                        compact_ratio,
                    );
                    let _ =
                        save_memory_store_if_gen_for_pack(&req_pack_id, "chat", &fresh, start_gen);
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
            dialog_summary: carried_summary,
            memory_gen: start_gen,
        };
    }

    if let AiTrigger::DiagnoseFollowUp { prompt } = req.trigger {
        let req_pack_id = crate::core::packs::active_pack_id();
        let mem_enabled = req.config.persist_context && req.config.memory_enabled();
        let max_turns = req.config.effective_memory_turns();
        let (max_chars, max_summary_chars, compact_ratio) =
            req.config.effective_context_limits("chat");
        let store = if req.history.is_empty() && mem_enabled {
            Some(load_memory_store_with_limits_for_pack(
                &req_pack_id,
                "chat",
                max_turns,
                req.config.memory_ttl_mins,
                max_chars,
                max_summary_chars,
                compact_ratio,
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
        let start_gen = memory_generation_for_pack(&req_pack_id, "chat");
        let reply = diagnose_follow_up(
            &req.config,
            req.lang,
            &prompt,
            history,
            summary_str,
            Some(sid.as_str()),
        );
        if mem_enabled {
            if let Ok(ref r) = reply {
                let _ = append_memory_turn_if_gen_for_pack(
                    &req_pack_id,
                    "chat",
                    &prompt,
                    &format_chat_reply_memory(r, 2000),
                    max_turns,
                    req.config.memory_ttl_mins,
                    1600,
                    2200,
                    max_chars,
                    max_summary_chars,
                    compact_ratio,
                    None,
                    start_gen,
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
            dialog_summary: String::new(),
            memory_gen: start_gen,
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
        dialog_summary: String::new(),
        memory_gen: req.memory_gen,
    }
}

pub fn test_connection(cfg: &AiConfig, lang: Language) -> Result<AiReply, String> {
    let (system, user, default_mood) = build_ambient_prompts(cfg, lang, &AiTrigger::ConnectionTest);
    let sid = generate_opencode_session_id();
    let raw = call_llm(cfg, &system, &[], &user, Some(&sid), 0.7, 256)?;
    Ok(parse_ai_reply(&raw, default_mood))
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
