use super::{AiDialogAction, AiDialogState, AiDialogTurn, MenuPage, PetState, StateOutcome};
use crate::core::ai::{
    clip_text_chars, compact_memory_store_with_ratio, dedup_consecutive_ambient_pokes,
    format_ambient_reply_memory, format_chat_reply_memory, generate_opencode_session_id,
    unix_now_secs, AiMemoryStore, AiRequest, AiResult, AiTrigger, ChatMessage, ChatRole,
};
use crate::core::config::AiConfig;
use crate::core::i18n::{
    msg_ai_clipboard_invalid, msg_ai_key_pasted, msg_ai_model_clipboard_invalid,
    msg_ai_model_pasted, msg_ai_not_configured_hint, msg_ai_test_failed, msg_ai_url_pasted,
    ui_strings, Language,
};
use crate::core::mood::Mood;
use std::time::{Duration, Instant};

impl PetState {
    pub fn cancel_pending_ai(&mut self) {
        self.ai_in_flight_id = None;
        self.ai_in_flight_thinking = false;
        self.ai_result_during_drag = None;
        self.ai_seq = self.ai_seq.wrapping_add(1);
        if let Some(dlg) = self.ai_dialog.as_mut() {
            dlg.loading = false;
            dlg.pending_user_label = None;
        }
    }

    pub fn load_ai_memory_store_with_gen(&mut self, mut store: AiMemoryStore, gen: u64) {
        let (max_chars, max_summary, ratio) = self.config.ai.effective_context_limits("ambient");
        compact_memory_store_with_ratio(
            &mut store,
            self.config.ai.effective_memory_turns(),
            self.config.ai.memory_ttl_mins,
            unix_now_secs(),
            max_chars,
            max_summary,
            ratio,
        );
        self.ai_history = store.messages;
        self.ai_summary = store.summary;
        self.ai_updated_at = store.updated_at;
        self.ai_ambient_gen = gen;
        self.ai_session_id = store.session_id;
    }

    pub fn ai_memory_store(&self) -> AiMemoryStore {
        let mut store = AiMemoryStore {
            session_id: self.ai_session_id.clone(),
            summary: self.ai_summary.clone(),
            updated_at: self.ai_updated_at,
            messages: self.ai_history.clone(),
            ..Default::default()
        };
        let (max_chars, max_summary, ratio) = self.config.ai.effective_context_limits("ambient");
        compact_memory_store_with_ratio(
            &mut store,
            self.config.ai.effective_memory_turns(),
            self.config.ai.memory_ttl_mins,
            unix_now_secs(),
            max_chars,
            max_summary,
            ratio,
        );
        store
    }

    pub fn ai_memory_used_turns(&self) -> usize {
        if !self.config.ai.memory_enabled() {
            return 0;
        }
        let ttl_secs = self.config.ai.memory_ttl_mins.saturating_mul(60);
        if ttl_secs > 0
            && self.ai_updated_at > 0
            && unix_now_secs().saturating_sub(self.ai_updated_at) > ttl_secs
        {
            return 0;
        }
        self.ai_history.len() / 2
    }

    pub(super) fn compact_ambient_state(&mut self) {
        let mut store = AiMemoryStore {
            session_id: self.ai_session_id.clone(),
            summary: self.ai_summary.clone(),
            updated_at: self.ai_updated_at,
            messages: std::mem::take(&mut self.ai_history),
            ..Default::default()
        };
        let (max_chars, max_summary, ratio) = self.config.ai.effective_context_limits("ambient");
        compact_memory_store_with_ratio(
            &mut store,
            self.config.ai.effective_memory_turns(),
            self.config.ai.memory_ttl_mins,
            unix_now_secs(),
            max_chars,
            max_summary,
            ratio,
        );
        self.ai_history = store.messages;
        self.ai_summary = store.summary;
        self.ai_updated_at = store.updated_at;
        self.ai_session_id = store.session_id;
    }

    pub(super) fn try_build_ambient_ai(
        &mut self,
        trigger: AiTrigger,
        fallback_text: String,
        fallback_mood: Mood,
        duration_secs: u64,
        showed_thinking: bool,
    ) -> Option<AiRequest> {
        if self.stealth
            || self.dragging
            || self.is_hidden()
            || !self.config.ai.is_ambient_ready()
            || self.ai_in_flight_id.is_some()
        {
            return None;
        }
        let now = Instant::now();
        let cooldown = Duration::from_secs(self.config.ai.cooldown_sec);
        if !self
            .last_ai_call
            .is_none_or(|t| now.duration_since(t) >= cooldown)
        {
            return None;
        }
        self.last_ai_call = Some(now);
        self.ai_seq = self.ai_seq.wrapping_add(1);
        let id = self.ai_seq;
        self.ai_in_flight_id = Some(id);
        self.ai_in_flight_thinking = showed_thinking;
        self.compact_ambient_state();
        let history = self.ai_history.clone();
        let summary = self.ai_summary.clone();
        Some(AiRequest {
            id,
            lang: self.lang(),
            trigger,
            fallback_text,
            fallback_mood,
            duration_secs,
            showed_thinking,
            config: self.config.ai.clone(),
            history,
            summary,
            session_id: self.ai_session_id.clone(),
            memory_gen: self.ai_ambient_gen,
        })
    }

    pub fn close_ai_dialog(&mut self) -> StateOutcome {
        let Some(dlg) = self.ai_dialog.take() else {
            return StateOutcome::default();
        };
        if dlg.loading {
            self.cancel_pending_ai();
        }
        self.ai_dialog_hover = None;
        StateOutcome {
            needs_redraw: true,
            ..Default::default()
        }
    }

    fn start_dialog_followup(&mut self, user_label: String, prompt: String) -> StateOutcome {
        let lang = self.lang();
        if !self.config.ai.is_configured() {
            if let Some(dlg) = self.ai_dialog.as_mut() {
                dlg.status_hint = Some(msg_ai_not_configured_hint(lang).to_string());
                return StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                };
            }
            return StateOutcome::default();
        }
        if self.ai_dialog.as_ref().is_none_or(|dlg| dlg.loading) {
            return StateOutcome::default();
        }
        self.cancel_pending_ai();
        let Some(dlg) = self.ai_dialog.as_mut() else {
            return StateOutcome::default();
        };
        dlg.loading = true;
        dlg.copied = false;
        dlg.cmd_copied = false;
        dlg.status_hint = None;
        dlg.pending_user_label = Some(user_label);
        let dialog_history = dlg.dialog_history.clone();
        let dialog_summary = dlg.dialog_summary.clone();
        let dialog_sid = if dlg.dialog_session_id.trim().is_empty() {
            let sid = generate_opencode_session_id();
            dlg.dialog_session_id = sid.clone();
            sid
        } else {
            dlg.dialog_session_id.clone()
        };
        let id = self.ai_seq;
        self.ai_in_flight_id = Some(id);
        self.ai_in_flight_thinking = true;
        if !self.dragging {
            self.set_mood(Mood::Think);
        }
        StateOutcome {
            needs_redraw: true,
            ai_request: Some(AiRequest {
                id,
                lang,
                trigger: AiTrigger::DiagnoseFollowUp { prompt },
                fallback_text: msg_ai_test_failed(lang),
                fallback_mood: Mood::Sweat,
                duration_secs: 12,
                showed_thinking: true,
                config: self.config.ai.clone(),
                history: dialog_history,
                summary: dialog_summary,
                session_id: dialog_sid,
                memory_gen: 0,
            }),
            ..Default::default()
        }
    }

    pub fn apply_clipboard_ai_followup(&mut self, text: Result<String, String>) -> StateOutcome {
        let lang = self.lang();
        let ui = ui_strings(lang);
        let Some(dlg) = self.ai_dialog.as_mut() else {
            return StateOutcome::default();
        };
        if dlg.loading {
            return StateOutcome::default();
        }
        let raw = text.unwrap_or_default();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            dlg.status_hint = Some(ui.ai_followup_clip_empty.to_string());
            return StateOutcome {
                needs_redraw: true,
                ..Default::default()
            };
        }
        let clipped = clip_text_chars(trimmed, 1800);
        let first_line = trimmed
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or(trimmed);
        let preview = if first_line.chars().count() > 30 {
            let mut s: String = first_line.chars().take(29).collect();
            s.push('…');
            s
        } else {
            first_line.to_string()
        };
        let label = format!("📋 {preview}");
        let prompt = match lang {
            Language::ZhCn => format!("继续基于之前的排错分析，请结合我新复制的内容回答/排查：\n\n{clipped}"),
            Language::ZhTw => format!("繼續基於先前的排錯分析，請結合我新複製的內容回答/排查：\n\n{clipped}"),
            Language::En => format!("Following up on the previous diagnosis, please analyze this newly copied text/output:\n\n{clipped}"),
            Language::Ja => format!("先ほどの診断に続けて、コピーした内容も踏まえて回答・調査してください：\n\n{clipped}"),
        };
        self.start_dialog_followup(label, prompt)
    }

    pub fn execute_ai_dialog_action(&mut self, action: AiDialogAction) -> StateOutcome {
        self.last_interaction = Instant::now();
        let lang = self.lang();
        let ui = ui_strings(lang);
        match action {
            AiDialogAction::Close => self.close_ai_dialog(),
            AiDialogAction::Copy => {
                let Some(dlg) = self.ai_dialog.as_mut() else {
                    return StateOutcome::default();
                };
                dlg.copied = true;
                dlg.cmd_copied = false;
                let text = dlg.copy_text.clone();
                StateOutcome {
                    needs_redraw: true,
                    copy_to_clipboard: Some(text),
                    ..Default::default()
                }
            }
            AiDialogAction::ToggleFollowUp => {
                let Some(dlg) = self.ai_dialog.as_mut() else {
                    return StateOutcome::default();
                };
                dlg.follow_up_open = !dlg.follow_up_open;
                dlg.status_hint = None;
                StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                }
            }
            AiDialogAction::FollowUpExplain => {
                let label = ui.btn_followup_explain.to_string();
                let prompt = match lang {
                    Language::ZhCn => "请更详细地解释刚才报错的根本原因、涉及的概念，以及以后如何避免类似问题。".to_string(),
                    Language::ZhTw => "請更詳細地解釋剛才報錯的根本原因、涉及的概念，以及以後如何避免類似問題。".to_string(),
                    Language::En => "Please explain the root cause of the previous error in more detail, key concepts involved, and how to prevent it next time.".to_string(),
                    Language::Ja => "先ほどのエラーの根本原因、関連する仕組み、今後の再発防止策をもう少し詳しく教えてください。".to_string(),
                };
                self.start_dialog_followup(label, prompt)
            }
            AiDialogAction::FollowUpAlternative => {
                let label = ui.btn_followup_alt.to_string();
                let prompt = match lang {
                    Language::ZhCn => "请给出另一个更稳妥、无副作用或更容易回滚的替代修复方案，并对比优缺点。".to_string(),
                    Language::ZhTw => "請給出另一個更穩妥、無副作用或更容易回滾的替代修復方案，並對比優缺點。".to_string(),
                    Language::En => "Please suggest a safer or easier-to-revert alternative fix, briefly comparing trade-offs.".to_string(),
                    Language::Ja => "より安全で副作用が少なく、元に戻しやすい代替案を提案し、メリット・デメリットを簡潔に比較してください。".to_string(),
                };
                self.start_dialog_followup(label, prompt)
            }
            AiDialogAction::FollowUpClipboard => {
                if self.ai_dialog.as_ref().is_none_or(|d| d.loading) {
                    return StateOutcome::default();
                }
                StateOutcome {
                    follow_up_ai_clipboard: true,
                    ..Default::default()
                }
            }
            AiDialogAction::CopyTerminalAsk => {
                let Some(dlg) = self.ai_dialog.as_mut() else {
                    return StateOutcome::default();
                };
                dlg.cmd_copied = true;
                dlg.copied = false;
                dlg.status_hint = Some(ui.ai_followup_cmd_hint.to_string());
                StateOutcome {
                    needs_redraw: true,
                    copy_to_clipboard: Some("hakimi-pet ask ".to_string()),
                    ..Default::default()
                }
            }
        }
    }

    pub fn scroll_ai_dialog(&mut self, delta_px: i32) -> bool {
        let Some(dlg) = self.ai_dialog.as_mut() else {
            return false;
        };
        let next = (dlg.scroll_y + delta_px).clamp(0, dlg.max_scroll_y.max(0));
        if next != dlg.scroll_y {
            dlg.scroll_y = next;
            true
        } else {
            false
        }
    }

    pub fn on_ai_result(&mut self, res: AiResult) -> StateOutcome {
        if self.ai_in_flight_id != Some(res.id) {
            return StateOutcome::default();
        }
        self.ai_in_flight_id = None;
        self.ai_in_flight_thinking = false;
        if self.stealth || self.is_hidden() {
            let mut had_dialog = false;
            if let Some(dlg) = self.ai_dialog.as_mut() {
                dlg.loading = false;
                dlg.pending_user_label = None;
                had_dialog = true;
            }
            return StateOutcome {
                needs_redraw: had_dialog && !self.is_hidden(),
                ..Default::default()
            };
        }
        match res.reply {
            Ok(reply) if res.is_diagnose_bubble && res.is_dialog_followup => {
                let Some(dlg) = self.ai_dialog.as_mut() else {
                    return StateOutcome::default();
                };
                let detail = reply
                    .detail
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| reply.bubble.clone());
                let user_label = dlg.pending_user_label.take();
                let ts = unix_now_secs();
                dlg.dialog_history.push(ChatMessage {
                    role: ChatRole::User,
                    content: clip_text_chars(&res.user_prompt, 1600),
                    ts,
                });
                dlg.dialog_history.push(ChatMessage {
                    role: ChatRole::Assistant,
                    content: clip_text_chars(&format_chat_reply_memory(&reply, 2000), 2200),
                    ts,
                });
                let mut d_store = AiMemoryStore {
                    session_id: dlg.dialog_session_id.clone(),
                    summary: std::mem::take(&mut dlg.dialog_summary),
                    updated_at: ts,
                    messages: std::mem::take(&mut dlg.dialog_history),
                    ..Default::default()
                };
                let (chat_max_chars, chat_max_summary, chat_ratio) =
                    self.config.ai.effective_context_limits("chat");
                let dlg_turns = self.config.ai.effective_memory_turns().max(12);
                compact_memory_store_with_ratio(
                    &mut d_store,
                    dlg_turns,
                    0,
                    ts,
                    chat_max_chars,
                    chat_max_summary,
                    chat_ratio,
                );
                dlg.dialog_summary = d_store.summary;
                dlg.dialog_history = d_store.messages;
                if dlg.dialog_session_id.trim().is_empty() {
                    dlg.dialog_session_id = d_store.session_id;
                }
                dlg.loading = false;
                dlg.summary = reply.bubble.clone();
                dlg.detail = detail.clone();
                dlg.copy_text = detail.clone();
                dlg.copied = false;
                dlg.cmd_copied = false;
                dlg.status_hint = None;
                dlg.turns.push(AiDialogTurn { user_label, detail });
                dlg.scroll_y = i32::MAX / 2;
                if self.dragging {
                    self.current_mood = reply.mood;
                    self.ai_result_during_drag = Some(reply.mood);
                } else {
                    self.set_mood(reply.mood);
                    self.trigger_bounce();
                }
                self.last_interaction = Instant::now();
                StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                }
            }
            Err(err_msg) if res.is_dialog_followup => {
                let Some(dlg) = self.ai_dialog.as_mut() else {
                    return StateOutcome::default();
                };
                dlg.loading = false;
                dlg.pending_user_label = None;
                let clean: String = err_msg.split_whitespace().collect::<Vec<_>>().join(" ");
                let short = if clean.chars().count() > 72 {
                    let mut s: String = clean.chars().take(71).collect();
                    s.push('…');
                    s
                } else {
                    clean
                };
                let msg = if short.is_empty() {
                    res.fallback_text
                } else {
                    format!("❌ {short}")
                };
                dlg.status_hint = Some(msg);
                if self.dragging {
                    self.current_mood = Mood::Sweat;
                    self.ai_result_during_drag = Some(Mood::Sweat);
                } else {
                    self.set_mood(Mood::Sweat);
                }
                StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                }
            }
            Ok(reply) if res.is_diagnose_bubble => {
                let detail = reply
                    .detail
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| reply.bubble.clone());
                let summary = reply.bubble.clone();
                if self.dragging {
                    self.current_mood = reply.mood;
                    self.ai_result_during_drag = Some(reply.mood);
                } else {
                    self.set_mood(reply.mood);
                    self.trigger_bounce();
                }
                self.last_interaction = Instant::now();
                self.bubble = None;
                self.menu_open = false;
                self.menu_hover = None;
                self.active_slider = None;
                let ts = unix_now_secs();
                let dialog_session_id = if res.session_id.trim().is_empty() {
                    generate_opencode_session_id()
                } else {
                    res.session_id.clone()
                };
                let dialog_history = vec![
                    ChatMessage {
                        role: ChatRole::User,
                        content: clip_text_chars(&res.user_prompt, 1600),
                        ts,
                    },
                    ChatMessage {
                        role: ChatRole::Assistant,
                        content: clip_text_chars(&format_chat_reply_memory(&reply, 2000), 2200),
                        ts,
                    },
                ];
                self.ai_dialog = Some(AiDialogState {
                    title: ui_strings(self.lang()).ai_dialog_title.to_string(),
                    summary,
                    detail: detail.clone(),
                    turns: vec![AiDialogTurn {
                        user_label: None,
                        detail: detail.clone(),
                    }],
                    copy_text: detail,
                    copied: false,
                    cmd_copied: false,
                    follow_up_open: false,
                    loading: false,
                    status_hint: None,
                    pending_user_label: None,
                    dialog_session_id,
                    dialog_summary: res.dialog_summary,
                    dialog_history,
                    scroll_y: 0,
                    max_scroll_y: 0,
                });
                self.ai_dialog_hover = None;
                StateOutcome {
                    needs_redraw: true,
                    cancel_bubble_timer: true,
                    ..Default::default()
                }
            }
            Ok(reply) => {
                let mut save_mem = false;
                if !res.is_test
                    && self.config.ai.memory_enabled()
                    && res.memory_gen == self.ai_ambient_gen
                {
                    let ts = unix_now_secs();
                    if res.user_prompt.starts_with("[poke") {
                        dedup_consecutive_ambient_pokes(&mut self.ai_history);
                    }
                    self.ai_history.push(ChatMessage {
                        role: ChatRole::User,
                        content: clip_text_chars(&res.user_prompt, 320),
                        ts,
                    });
                    self.ai_history.push(ChatMessage {
                        role: ChatRole::Assistant,
                        content: format_ambient_reply_memory(&reply),
                        ts,
                    });
                    self.ai_updated_at = ts;
                    self.compact_ambient_state();
                    save_mem = self.config.ai.persist_context;
                }
                let mut out = if self.dragging {
                    let now = Instant::now();
                    let dur = Duration::from_secs(res.duration_secs.max(2));
                    self.last_interaction = now;
                    self.manual_pose_until = None;
                    self.current_mood = reply.mood;
                    self.ai_result_during_drag = Some(reply.mood);
                    self.bubble = Some(super::BubbleState {
                        text: reply.bubble,
                        style: reply.mood.bubble_style(),
                        shown_at: now,
                        expires_at: now + dur,
                        fading_out_at: None,
                        action: None,
                    });
                    StateOutcome {
                        needs_redraw: true,
                        bubble_timeout: Some(dur),
                        ..Default::default()
                    }
                } else {
                    self.show_message_inner(reply.bubble, reply.mood, res.duration_secs, false)
                };
                out.save_ai_memory = save_mem;
                out
            }
            Err(err_msg) => {
                let dur = if res.showed_thinking {
                    res.duration_secs.max(5)
                } else {
                    res.duration_secs
                };
                let text = if res.is_test || res.is_diagnose_bubble {
                    let clean: String = err_msg.split_whitespace().collect::<Vec<_>>().join(" ");
                    let short = if clean.chars().count() > 54 {
                        let mut s: String = clean.chars().take(53).collect();
                        s.push('…');
                        s
                    } else {
                        clean
                    };
                    if short.is_empty() {
                        res.fallback_text
                    } else {
                        format!("❌ {short}")
                    }
                } else {
                    res.fallback_text
                };
                if self.dragging {
                    let now = Instant::now();
                    let timeout = Duration::from_secs(dur.max(2));
                    self.last_interaction = now;
                    self.manual_pose_until = None;
                    self.current_mood = res.fallback_mood;
                    self.ai_result_during_drag = Some(res.fallback_mood);
                    self.bubble = Some(super::BubbleState {
                        text,
                        style: res.fallback_mood.bubble_style(),
                        shown_at: now,
                        expires_at: now + timeout,
                        fading_out_at: None,
                        action: None,
                    });
                    StateOutcome {
                        needs_redraw: true,
                        bubble_timeout: Some(timeout),
                        ..Default::default()
                    }
                } else {
                    self.show_message_inner(text, res.fallback_mood, dur, false)
                }
            }
        }
    }

    pub fn apply_clipboard_ai_text(&mut self, text: Result<String, String>) -> StateOutcome {
        let lang = self.lang();
        let Ok(raw) = text else {
            return self.show_message(msg_ai_clipboard_invalid(lang), Mood::Sweat, 5);
        };
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.len() > 512
            || trimmed.contains('\n')
            || trimmed.contains('\r')
            || trimmed.chars().any(char::is_whitespace)
        {
            return self.show_message(msg_ai_clipboard_invalid(lang), Mood::Sweat, 5);
        }

        let lower = trimmed.to_ascii_lowercase();
        let msg = if lower.starts_with("http://") || lower.starts_with("https://") {
            let clean_url = trimmed.trim_end_matches('/');
            if crate::core::config::extract_url_host(clean_url).is_none() {
                return self.show_message(msg_ai_clipboard_invalid(lang), Mood::Sweat, 5);
            }
            let old_url = self
                .config
                .ai
                .base_url
                .trim()
                .trim_end_matches('/')
                .to_string();
            let old_provider = self.config.ai.provider.clone();
            let preset_url = self.config.ai.preset().base_url.trim_end_matches('/');
            self.config.ai.base_url = clean_url.to_string();
            if !old_url.eq_ignore_ascii_case(clean_url) {
                self.config.ai.api_key.clear();
            }
            if preset_url.is_empty() || !preset_url.eq_ignore_ascii_case(clean_url) {
                self.config.ai.provider = "custom".to_string();
                if !old_provider.eq_ignore_ascii_case("custom") {
                    self.config.ai.api_format = "auto".to_string();
                }
            }
            self.config.clamp();
            msg_ai_url_pasted(
                lang,
                &crate::core::config::redact_url_secrets(&self.config.ai.base_url),
            )
        } else {
            let validated = match crate::core::config::validate_api_key(trimmed) {
                Ok(k) => k,
                Err(_) => {
                    return self.show_message(msg_ai_clipboard_invalid(lang), Mood::Sweat, 5);
                }
            };
            self.config.ai.api_key = validated;
            self.config.clamp();
            msg_ai_key_pasted(lang, &AiConfig::masked_key_preview(trimmed))
        };

        let mut out = self.show_message(msg, Mood::Sparkle, 5);
        out.save_config = true;
        out
    }

    pub fn apply_clipboard_ai_model(&mut self, text: Result<String, String>) -> StateOutcome {
        let lang = self.lang();
        let Ok(raw) = text else {
            return self.show_message(msg_ai_model_clipboard_invalid(lang), Mood::Sweat, 4);
        };
        let trimmed = raw.trim();
        let lower = trimmed.to_ascii_lowercase();
        if trimmed.is_empty()
            || trimmed.len() > 128
            || trimmed.contains('\n')
            || trimmed.contains('\r')
            || trimmed.chars().any(char::is_whitespace)
            || lower.starts_with("http://")
            || lower.starts_with("https://")
        {
            return self.show_message(msg_ai_model_clipboard_invalid(lang), Mood::Sweat, 4);
        }
        self.config.ai.set_model(trimmed);
        self.menu_page = MenuPage::AiSettings;
        self.menu_hover = None;
        let mut out = self.show_message(
            msg_ai_model_pasted(lang, &self.config.ai.model),
            Mood::Sparkle,
            4,
        );
        out.save_config = true;
        out
    }
}
