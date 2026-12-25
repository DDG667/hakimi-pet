#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use crate::core::ai::{
    append_memory_turn_if_gen_for_pack, ask, clear_all_memory, clear_memory_for_pack,
    execute_ambient_request, format_chat_reply_memory, load_memory_store_with_limits_for_pack,
    memory_generation_for_pack, save_memory_store_if_gen, sync_and_load_ambient_memory,
    test_connection, AiResult,
};
use crate::core::config::{
    init_config_dir, init_state_dir, load_config, save_config, AiConfig, AppConfig,
    AI_FORMAT_OPTIONS, AI_PROVIDERS,
};
use crate::core::i18n::{msg_ai_test_failed, msg_ai_thinking, Language};
use crate::core::mood::{BubbleStyle, Mood};
use crate::core::packs::{
    active_pack, active_pack_id, discover_packs, embedded_default_pngs, load_and_activate_pack,
    pack_revision, read_regular_file_bounded, validate_pack_dir, validate_pack_id,
    PackSpriteSource, DEFAULT_PACK_ID, MAX_PACK_PNG_BYTES,
};
use crate::core::pet::{PetState, StateOutcome};
use crate::core::update::APP_VERSION;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const POINTER_DOWN: i32 = 0;
pub const POINTER_MOVE: i32 = 1;
pub const POINTER_UP: i32 = 2;
pub const POINTER_POKE: i32 = 3;
pub const POINTER_DRAG_START: i32 = 4;
pub const POINTER_DRAG_MOVE: i32 = 5;
pub const POINTER_DRAG_END: i32 = 6;
pub const POINTER_TOGGLE_STEALTH: i32 = 7;
pub const POINTER_RANDOM_POSE: i32 = 8;
pub const POINTER_CANCEL: i32 = 9;

const DRAG_THRESHOLD_PX: f32 = 10.0;
const LONG_PRESS_MS: u64 = 220;
const PERIODIC_TICK_INTERVAL: Duration = Duration::from_secs(10);
const MAX_PENDING_CHAT_REPLIES: usize = 16;

#[derive(Debug, Clone, Serialize)]
pub struct FrameSnapshot {
    pub mood: String,
    pub sprite_key: String,
    pub variant_index: usize,
    pub pack_id: String,
    pub pack_revision: u64,
    pub language: String,
    pub float_offset_y: i32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub tilt_rad: f32,
    pub opacity: f32,
    pub scale: f32,
    pub stealth: bool,
    pub dragging: bool,
    pub ai_thinking: bool,
    pub chat_in_flight: bool,
    pub bubble_text: Option<String>,
    pub bubble_style: String,
    pub bubble_alpha: f32,
    pub next_delay_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChatReplyEvent {
    pub id: u64,
    pub ok: bool,
    pub mood: String,
    pub bubble: String,
    pub detail: Option<String>,
    pub error: Option<String>,
}

pub struct AndroidRuntime {
    pub state: PetState,
    persist_to_disk: bool,
    pressed: bool,
    press_started: Option<Instant>,
    press_start_x: f32,
    press_start_y: f32,
    last_x: f32,
    last_y: f32,
    ambient_tx: Sender<AiResult>,
    ambient_rx: Receiver<AiResult>,
    chat_tx: Sender<ChatReplyEvent>,
    chat_rx: Receiver<ChatReplyEvent>,
    pending_chat_replies: VecDeque<ChatReplyEvent>,
    chat_seq: u64,
    chat_in_flight_id: Option<u64>,
    last_periodic_tick: Instant,
}

impl AndroidRuntime {
    pub fn new(config_dir: PathBuf, active_pack_override: Option<&str>) -> Result<Self, String> {
        let _ = init_config_dir(config_dir.clone());
        let _ = init_state_dir(config_dir);

        let mut cfg = load_config();
        let target_pack = active_pack_override
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(cfg.active_pack.as_str())
            .to_string();

        if load_and_activate_pack(&target_pack).is_err() {
            let _ = load_and_activate_pack(DEFAULT_PACK_ID);
            cfg.active_pack = DEFAULT_PACK_ID.to_string();
        } else {
            cfg.active_pack = active_pack_id();
        }

        let (mem_store, mem_gen) = sync_and_load_ambient_memory(&cfg.ai);
        let mut state = PetState::new(16, 12, false, cfg);
        state.load_ai_memory_store_with_gen(mem_store, mem_gen);
        state.discovered_packs = discover_packs();

        let (ambient_tx, ambient_rx) = mpsc::channel();
        let (chat_tx, chat_rx) = mpsc::channel();
        Ok(Self {
            state,
            persist_to_disk: true,
            pressed: false,
            press_started: None,
            press_start_x: 0.0,
            press_start_y: 0.0,
            last_x: 0.0,
            last_y: 0.0,
            ambient_tx,
            ambient_rx,
            chat_tx,
            chat_rx,
            pending_chat_replies: VecDeque::new(),
            chat_seq: 0,
            chat_in_flight_id: None,
            last_periodic_tick: Instant::now(),
        })
    }

    #[cfg(test)]
    fn new_in_memory() -> Self {
        let cfg = AppConfig {
            active_pack: DEFAULT_PACK_ID.to_string(),
            ..Default::default()
        };
        let state = PetState::new(16, 12, false, cfg);
        let (ambient_tx, ambient_rx) = mpsc::channel();
        let (chat_tx, chat_rx) = mpsc::channel();
        Self {
            state,
            persist_to_disk: false,
            pressed: false,
            press_started: None,
            press_start_x: 0.0,
            press_start_y: 0.0,
            last_x: 0.0,
            last_y: 0.0,
            ambient_tx,
            ambient_rx,
            chat_tx,
            chat_rx,
            pending_chat_replies: VecDeque::new(),
            chat_seq: 0,
            chat_in_flight_id: None,
            last_periodic_tick: Instant::now(),
        }
    }

    pub fn snapshot(&self) -> FrameSnapshot {
        let is_thinking = self.state.is_ai_thinking() || self.chat_in_flight_id.is_some();
        let display_mood = PetState::select_sprite_mood(
            self.state.stealth,
            self.state.dragging,
            is_thinking,
            self.state.current_mood,
        );
        let pack = active_pack();
        let variants = pack.sprites_for_mood(display_mood).len().max(1);
        let variant_index = (self.state.mood_variant_seed as usize) % variants;
        let rev = pack_revision();
        let pack_id = pack.id().to_string();
        let mood_str = display_mood.as_str().to_string();
        let sprite_key = format!("{pack_id}:{rev}:{mood_str}:{variant_index}");
        let (scale_x, scale_y, tilt_rad) = self.state.avatar_transform_params();
        let opacity = if self.state.stealth {
            self.state.config.stealth_opacity
        } else {
            self.state.config.normal_opacity
        };
        let (bubble_text, bubble_style, bubble_alpha) = match &self.state.bubble {
            Some(b) if !self.state.stealth => {
                let style = match b.style {
                    BubbleStyle::Normal => "normal",
                    BubbleStyle::Roast => "roast",
                    BubbleStyle::Angry => "angry",
                };
                (
                    Some(b.text.clone()),
                    style.to_string(),
                    self.state.bubble_alpha(),
                )
            }
            _ => (None, "normal".to_string(), 0.0),
        };
        let next_delay_ms = self.state.next_animation_delay().as_millis().clamp(16, 450) as u64;

        FrameSnapshot {
            mood: mood_str,
            sprite_key,
            variant_index,
            pack_id,
            pack_revision: rev,
            language: self.state.config.language.clone(),
            float_offset_y: self.state.current_float_px(),
            scale_x,
            scale_y,
            tilt_rad,
            opacity,
            scale: self.state.config.scale,
            stealth: self.state.stealth,
            dragging: self.state.dragging,
            ai_thinking: is_thinking,
            chat_in_flight: self.chat_in_flight_id.is_some(),
            bubble_text,
            bubble_style,
            bubble_alpha,
            next_delay_ms,
        }
    }

    fn apply_outcome(&mut self, outcome: StateOutcome) {
        if self.persist_to_disk && outcome.save_config {
            let _ = save_config(&self.state.config);
        }
        if self.persist_to_disk
            && outcome.save_ai_memory
            && self.state.config.ai.persist_context
            && self.state.config.ai.memory_enabled()
        {
            let store = self.state.ai_memory_store();
            if matches!(
                save_memory_store_if_gen("ambient", &store, self.state.ai_ambient_gen),
                Ok(false)
            ) {
                let (fresh, gen) = sync_and_load_ambient_memory(&self.state.config.ai);
                self.state.load_ai_memory_store_with_gen(fresh, gen);
            }
        }
        if outcome.reload_ai_memory {
            let (store, gen) = sync_and_load_ambient_memory(&self.state.config.ai);
            self.state.load_ai_memory_store_with_gen(store, gen);
        }
        if outcome.reload_pack {
            self.state.discovered_packs = discover_packs();
        }
        if let Some(req) = outcome.ai_request {
            let req_id = req.id;
            let fallback_text = req.fallback_text.clone();
            let fallback_mood = req.fallback_mood;
            let duration_secs = req.duration_secs;
            let showed_thinking = req.showed_thinking;
            let session_id = req.session_id.clone();
            let memory_gen = req.memory_gen;
            let tx = self.ambient_tx.clone();
            if std::thread::Builder::new()
                .name("hakimi-android-ai".to_string())
                .spawn(move || {
                    let res = catch_unwind(AssertUnwindSafe(|| execute_ambient_request(req)))
                        .unwrap_or_else(|_| AiResult {
                            id: req_id,
                            reply: Err("internal rust panic".to_string()),
                            fallback_text,
                            fallback_mood,
                            duration_secs,
                            showed_thinking,
                            is_test: false,
                            is_diagnose_bubble: false,
                            is_dialog_followup: false,
                            user_prompt: String::new(),
                            session_id,
                            dialog_summary: String::new(),
                            memory_gen,
                        });
                    let _ = tx.send(res);
                })
                .is_err()
            {
                self.state.cancel_pending_ai();
            }
        }
    }

    pub fn on_pointer_event(&mut self, kind: i32, x: f32, y: f32) -> FrameSnapshot {
        match kind {
            POINTER_DOWN => {
                self.pressed = true;
                self.press_started = Some(Instant::now());
                self.press_start_x = x;
                self.press_start_y = y;
                self.last_x = x;
                self.last_y = y;
            }
            POINTER_MOVE => {
                if self.pressed {
                    let dx_total = (x - self.press_start_x) as f64;
                    let dy_total = (y - self.press_start_y) as f64;
                    let dist = (dx_total * dx_total + dy_total * dy_total).sqrt();
                    let elapsed_ms = self
                        .press_started
                        .map(|t| t.elapsed().as_millis() as u64)
                        .unwrap_or(0);
                    let hidden = self.state.is_hidden();
                    if !self.state.dragging
                        && (PetState::can_start_motion_drag(
                            self.pressed,
                            self.state.dragging,
                            hidden,
                            dist,
                            DRAG_THRESHOLD_PX as f64,
                        ) || (elapsed_ms >= LONG_PRESS_MS
                            && PetState::can_enter_long_press_drag(
                                self.pressed,
                                self.state.dragging,
                                hidden,
                            )))
                    {
                        let out = self.state.enter_drag();
                        self.apply_outcome(out);
                    }
                    let step_dx = (x - self.last_x) as f64;
                    self.last_x = x;
                    self.last_y = y;
                    if self.state.dragging {
                        self.state.update_drag_tilt(step_dx);
                    }
                }
            }
            POINTER_UP => {
                if self.state.dragging {
                    let out = self.state.end_drag();
                    self.apply_outcome(out);
                } else if self.pressed {
                    let out = self.state.short_click();
                    self.apply_outcome(out);
                }
                self.pressed = false;
                self.press_started = None;
            }
            POINTER_POKE => {
                let out = self.state.short_click();
                self.apply_outcome(out);
            }
            POINTER_DRAG_START => {
                self.pressed = true;
                self.press_started = Some(Instant::now());
                let out = self.state.enter_drag();
                self.apply_outcome(out);
            }
            POINTER_DRAG_MOVE => {
                if self.state.dragging {
                    self.state.update_drag_tilt(x as f64);
                }
            }
            POINTER_DRAG_END => {
                self.pressed = false;
                self.press_started = None;
                if self.state.dragging {
                    let out = self.state.end_drag();
                    self.apply_outcome(out);
                }
            }
            POINTER_TOGGLE_STEALTH => {
                let out = if self.state.stealth {
                    self.state.exit_stealth()
                } else {
                    self.state.enter_stealth()
                };
                self.apply_outcome(out);
            }
            POINTER_RANDOM_POSE => {
                let out = self.state.random_pose();
                self.apply_outcome(out);
            }
            POINTER_CANCEL => {
                self.pressed = false;
                self.press_started = None;
                if self.state.dragging {
                    let out = self.state.end_drag();
                    self.apply_outcome(out);
                }
            }
            _ => {}
        }
        self.snapshot()
    }

    fn drain_chat_replies(&mut self) {
        while let Ok(ev) = self.chat_rx.try_recv() {
            if self.chat_in_flight_id == Some(ev.id) {
                self.chat_in_flight_id = None;
            }
            if !self.state.stealth {
                let mood = Mood::from_str(&ev.mood).unwrap_or(if ev.ok {
                    Mood::Sparkle
                } else {
                    Mood::Sweat
                });
                let text = if ev.bubble.trim().is_empty() {
                    ev.detail.clone().unwrap_or_default()
                } else {
                    ev.bubble.clone()
                };
                if !text.is_empty() {
                    let _ = self.state.show_message(text, mood, 8);
                }
            }
            if self.pending_chat_replies.len() >= MAX_PENDING_CHAT_REPLIES {
                self.pending_chat_replies.pop_front();
            }
            self.pending_chat_replies.push_back(ev);
        }
    }

    pub fn tick(&mut self, _dt_ms: i64) -> FrameSnapshot {
        self.drain_chat_replies();
        while let Ok(res) = self.ambient_rx.try_recv() {
            let out = self.state.on_ai_result(res);
            self.apply_outcome(out);
        }

        let _ = self.state.advance_animation();
        let timeout_out = self.state.on_bubble_timeout();
        self.apply_outcome(timeout_out);

        if self.last_periodic_tick.elapsed() >= PERIODIC_TICK_INTERVAL {
            self.last_periodic_tick = Instant::now();
            let timer_out = self.state.check_timers_tick();
            self.apply_outcome(timer_out);
            let idle_out = self.state.on_idle_tick();
            self.apply_outcome(idle_out);
        }

        self.snapshot()
    }

    pub fn send_user_message(&mut self, text: &str) -> Result<u64, String> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err("message cannot be empty".to_string());
        }
        if !self.state.config.ai.is_configured() {
            return Err("AI provider is not configured (missing API key or URL)".to_string());
        }
        if self.chat_in_flight_id.is_some() {
            return Err("a chat request is already in progress".to_string());
        }

        self.chat_seq = self.chat_seq.wrapping_add(1);
        let id = self.chat_seq;
        self.chat_in_flight_id = Some(id);

        let cfg = self.state.config.ai.clone();
        let req_pack_id = active_pack_id();
        let lang = self.state.lang();
        let prompt = trimmed.to_string();
        let tx = self.chat_tx.clone();
        let timeout_ms = cfg.timeout_ms;

        if let Err(e) = std::thread::Builder::new()
            .name("hakimi-android-chat".to_string())
            .spawn(move || {
                let event = catch_unwind(AssertUnwindSafe(|| {
                    let mem_enabled = cfg.persist_context && cfg.memory_enabled();
                    let max_turns = cfg.effective_memory_turns();
                    let (max_chars, max_summary_chars, compact_ratio) =
                        cfg.effective_context_limits("chat");
                    let start_gen = memory_generation_for_pack(&req_pack_id, "chat");
                    let store = if mem_enabled {
                        Some(load_memory_store_with_limits_for_pack(
                            &req_pack_id,
                            "chat",
                            max_turns,
                            cfg.memory_ttl_mins,
                            max_chars,
                            max_summary_chars,
                            compact_ratio,
                        ))
                    } else {
                        None
                    };
                    let history = store.as_ref().map(|s| s.messages.as_slice()).unwrap_or(&[]);
                    let summary = store
                        .as_ref()
                        .map(|s| s.summary.as_str())
                        .filter(|s| !s.trim().is_empty());
                    let sid = store.as_ref().map(|s| s.session_id.as_str());

                    match ask(&cfg, lang, &prompt, None, history, summary, sid) {
                        Ok(reply) => {
                            if mem_enabled {
                                let _ = append_memory_turn_if_gen_for_pack(
                                    &req_pack_id,
                                    "chat",
                                    &prompt,
                                    &format_chat_reply_memory(&reply, 2000),
                                    max_turns,
                                    cfg.memory_ttl_mins,
                                    1600,
                                    2200,
                                    max_chars,
                                    max_summary_chars,
                                    compact_ratio,
                                    sid,
                                    start_gen,
                                );
                            }
                            ChatReplyEvent {
                                id,
                                ok: true,
                                mood: reply.mood.as_str().to_string(),
                                bubble: reply.bubble,
                                detail: reply.detail,
                                error: None,
                            }
                        }
                        Err(err) => ChatReplyEvent {
                            id,
                            ok: false,
                            mood: Mood::Sweat.as_str().to_string(),
                            bubble: msg_ai_test_failed(lang),
                            detail: None,
                            error: Some(err),
                        },
                    }
                }))
                .unwrap_or_else(|_| ChatReplyEvent {
                    id,
                    ok: false,
                    mood: Mood::Sweat.as_str().to_string(),
                    bubble: msg_ai_test_failed(lang),
                    detail: None,
                    error: Some("internal rust panic".to_string()),
                });
                let _ = tx.send(event);
            })
        {
            self.chat_in_flight_id = None;
            return Err(format!("failed to spawn chat thread: {e}"));
        }

        if !self.state.stealth {
            let dur = (timeout_ms / 1000 + 4).clamp(6, 60);
            let _ = self
                .state
                .show_message(msg_ai_thinking(lang), Mood::Think, dur);
        }

        Ok(id)
    }

    pub fn poll_reply(&mut self) -> Option<ChatReplyEvent> {
        self.drain_chat_replies();
        self.pending_chat_replies.pop_front()
    }

    pub fn select_pack(&mut self, id: &str) -> Value {
        let trimmed = id.trim();
        let target = if trimmed.is_empty() {
            DEFAULT_PACK_ID
        } else {
            trimmed
        };
        match load_and_activate_pack(target) {
            Ok((_pack, warnings)) => {
                let resolved = active_pack_id();
                self.state.config.active_pack = resolved.clone();
                let _ = save_config(&self.state.config);
                let (mem_store, mem_gen) = sync_and_load_ambient_memory(&self.state.config.ai);
                self.state.load_ai_memory_store_with_gen(mem_store, mem_gen);
                self.state.discovered_packs = discover_packs();
                self.state.mood_variant_seed = self.state.mood_variant_seed.wrapping_add(1);
                json!({
                    "ok": true,
                    "active_pack": resolved,
                    "warnings": warnings,
                    "error": Value::Null,
                })
            }
            Err(err) => json!({
                "ok": false,
                "active_pack": active_pack_id(),
                "warnings": Vec::<String>::new(),
                "error": err,
            }),
        }
    }

    pub fn reset_memory(&mut self, pack_id: Option<&str>) -> Value {
        let target = pack_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(active_pack_id);
        let active = active_pack_id();
        if target == active {
            clear_all_memory();
            let (store, gen) = sync_and_load_ambient_memory(&self.state.config.ai);
            self.state.load_ai_memory_store_with_gen(store, gen);
            return json!({ "ok": true, "pack_id": target });
        }
        if target != DEFAULT_PACK_ID {
            if let Err(err) = validate_pack_id(&target) {
                return json!({ "ok": false, "pack_id": target, "error": err });
            }
        }
        clear_memory_for_pack(&target);
        json!({ "ok": true, "pack_id": target })
    }

    pub fn get_config_json(&self) -> String {
        let val = json!({
            "version": APP_VERSION,
            "config": self.state.config,
            "active_pack": active_pack_id(),
            "pack_revision": pack_revision(),
            "ai_configured": self.state.config.ai.is_configured(),
        });
        serde_json::to_string(&val).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn update_config_json(&mut self, patch_json: &str) -> Value {
        let patch: Value = match serde_json::from_str(patch_json) {
            Ok(v) => v,
            Err(e) => return json!({ "ok": false, "error": format!("invalid config JSON: {e}") }),
        };

        let mut cfg = self.state.config.clone();
        if let Some(obj) = patch.as_object() {
            if let Some(v) = obj.get("language").and_then(Value::as_str) {
                cfg.language = v.trim().to_string();
            }
            if let Some(v) = obj.get("scale").and_then(Value::as_f64) {
                cfg.scale = v as f32;
            }
            if let Some(v) = obj.get("normal_opacity").and_then(Value::as_f64) {
                cfg.normal_opacity = v as f32;
            }
            if let Some(v) = obj.get("stealth_opacity").and_then(Value::as_f64) {
                cfg.stealth_opacity = v as f32;
            }
            if let Some(v) = obj.get("animations").and_then(Value::as_bool) {
                cfg.animations = v;
            }
            if let Some(v) = obj.get("late_night_care").and_then(Value::as_bool) {
                cfg.late_night_care = v;
            }
            if let Some(v) = obj.get("idle_sleep_sec").and_then(Value::as_u64) {
                cfg.idle_sleep_sec = v;
            }
            if let Some(ai_obj) = obj.get("ai").and_then(Value::as_object) {
                if let Some(v) = ai_obj.get("enabled").and_then(Value::as_bool) {
                    cfg.ai.enabled = v;
                }
                if let Some(v) = ai_obj.get("provider").and_then(Value::as_str) {
                    cfg.ai.apply_provider_preset(v);
                }
                if let Some(v) = ai_obj.get("api_format").and_then(Value::as_str) {
                    cfg.ai.api_format = v.trim().to_string();
                }
                if let Some(v) = ai_obj.get("base_url").and_then(Value::as_str) {
                    cfg.ai.base_url = v.trim().to_string();
                }
                if let Some(v) = ai_obj.get("api_key").and_then(Value::as_str) {
                    cfg.ai.api_key = v.trim().to_string();
                }
                if let Some(v) = ai_obj.get("model").and_then(Value::as_str) {
                    cfg.ai.set_model(v.trim());
                }
                if let Some(v) = ai_obj.get("persona").and_then(Value::as_str) {
                    cfg.ai.persona = v.to_string();
                }
                if let Some(v) = ai_obj.get("poke_chance").and_then(Value::as_f64) {
                    cfg.ai.poke_chance = v as f32;
                }
                if let Some(v) = ai_obj.get("cooldown_sec").and_then(Value::as_u64) {
                    cfg.ai.cooldown_sec = v;
                }
                if let Some(v) = ai_obj.get("persist_context").and_then(Value::as_bool) {
                    cfg.ai.persist_context = v;
                }
                if let Some(v) = ai_obj.get("memory_turns").and_then(Value::as_u64) {
                    cfg.ai.memory_turns = v as usize;
                    if !ai_obj.contains_key("memory_unlimited") {
                        cfg.ai.memory_unlimited = false;
                    }
                }
                if let Some(v) = ai_obj.get("memory_unlimited").and_then(Value::as_bool) {
                    cfg.ai.memory_unlimited = v;
                }
                if let Some(v) = ai_obj.get("memory_ttl_mins").and_then(Value::as_u64) {
                    cfg.ai.memory_ttl_mins = v;
                }
                if let Some(v) = ai_obj.get("memory_context_chars").and_then(Value::as_u64) {
                    cfg.ai.memory_context_chars = v as usize;
                }
                if let Some(v) = ai_obj.get("memory_summary_chars").and_then(Value::as_u64) {
                    cfg.ai.memory_summary_chars = v as usize;
                }
                if let Some(v) = ai_obj.get("memory_compact_ratio").and_then(Value::as_u64) {
                    cfg.ai.memory_compact_ratio = v.min(u8::MAX as u64) as u8;
                }
                if let Some(v) = ai_obj.get("react_to_poke").and_then(Value::as_bool) {
                    cfg.ai.react_to_poke = v;
                }
                if let Some(v) = ai_obj.get("react_to_late_night").and_then(Value::as_bool) {
                    cfg.ai.react_to_late_night = v;
                }
            }
        } else if let Ok(full_cfg) = serde_json::from_value::<AppConfig>(patch) {
            cfg = full_cfg;
        } else {
            return json!({ "ok": false, "error": "config patch must be a JSON object" });
        }

        cfg.clamp();
        let prev_ai = &self.state.config.ai;
        let ai_memory_changed = prev_ai.enabled != cfg.ai.enabled
            || prev_ai.memory_turns != cfg.ai.memory_turns
            || prev_ai.memory_unlimited != cfg.ai.memory_unlimited
            || prev_ai.memory_context_chars != cfg.ai.memory_context_chars
            || prev_ai.memory_summary_chars != cfg.ai.memory_summary_chars
            || prev_ai.memory_compact_ratio != cfg.ai.memory_compact_ratio
            || prev_ai.memory_ttl_mins != cfg.ai.memory_ttl_mins
            || prev_ai.persist_context != cfg.ai.persist_context;
        let save_err = if self.persist_to_disk {
            save_config(&cfg).err()
        } else {
            None
        };
        self.state.config = cfg;
        if ai_memory_changed {
            if self.persist_to_disk {
                let (store, gen) = sync_and_load_ambient_memory(&self.state.config.ai);
                self.state.load_ai_memory_store_with_gen(store, gen);
            } else if !self.state.config.ai.memory_enabled() {
                self.state
                    .load_ai_memory_store_with_gen(Default::default(), self.state.ai_ambient_gen);
            }
        }
        json!({
            "ok": save_err.is_none(),
            "error": save_err,
            "config": self.state.config,
            "ai_configured": self.state.config.ai.is_configured(),
        })
    }

    pub fn test_ai_connection(&self) -> Value {
        run_ai_connection_test(&self.state.config.ai, self.state.lang())
    }
}

fn run_ai_connection_test(cfg: &AiConfig, lang: Language) -> Value {
    match test_connection(cfg, lang) {
        Ok(reply) => json!({
            "ok": true,
            "mood": reply.mood.as_str(),
            "bubble": reply.bubble,
            "error": Value::Null,
        }),
        Err(err) => json!({
            "ok": false,
            "mood": Mood::Sweat.as_str(),
            "bubble": msg_ai_test_failed(lang),
            "error": err,
        }),
    }
}

pub fn test_ai_connection_global() -> Result<Value, String> {
    let (cfg, lang) = with_runtime(|rt| (rt.state.config.ai.clone(), rt.state.lang()))?;
    Ok(run_ai_connection_test(&cfg, lang))
}

pub fn get_sprite_png(mood_str: &str, variant_index: usize) -> Vec<u8> {
    let mood = Mood::from_str(mood_str).unwrap_or(Mood::Wink);
    let pack = active_pack();
    let list = pack.sprites_for_mood(mood);
    if !list.is_empty() {
        let entry = &list[variant_index % list.len()];
        match entry {
            PackSpriteSource::Embedded(bytes) => return (*bytes).to_vec(),
            PackSpriteSource::External(path) => {
                if let Ok(bytes) = read_regular_file_bounded(path, MAX_PACK_PNG_BYTES) {
                    return bytes;
                }
            }
        }
    }
    let fallback = embedded_default_pngs(mood);
    if !fallback.is_empty() {
        fallback[variant_index % fallback.len()].to_vec()
    } else {
        Vec::new()
    }
}

pub fn list_packs_json() -> String {
    let active = active_pack_id();
    let items: Vec<Value> = discover_packs()
        .into_iter()
        .map(|p| {
            json!({
                "id": p.id,
                "name": p.name,
                "version": p.version,
                "author": p.author,
                "description": p.description,
                "is_builtin": p.is_builtin,
                "valid": p.valid,
                "active": p.id == active,
                "error": p.error,
                "warnings": p.warnings,
            })
        })
        .collect();
    serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string())
}

pub fn validate_pack_json(path: &str) -> String {
    let val = match validate_pack_dir(Path::new(path)) {
        Ok(report) => json!({
            "valid": true,
            "id": report.manifest.id,
            "name": report.manifest.name,
            "warnings": report.warnings,
            "errors": Vec::<String>::new(),
            "custom_sprite_moods": report.custom_sprite_moods,
        }),
        Err(errors) => json!({
            "valid": false,
            "id": Value::Null,
            "name": Value::Null,
            "warnings": Vec::<String>::new(),
            "errors": errors,
        }),
    };
    serde_json::to_string(&val).unwrap_or_else(|_| "{\"valid\":false}".to_string())
}

pub fn get_providers_json() -> String {
    let providers: Vec<Value> = AI_PROVIDERS
        .iter()
        .map(|p| {
            json!({
                "id": p.id,
                "label_zh": p.label_zh,
                "label_en": p.label_en,
                "base_url": p.base_url,
                "api_format": p.api_format,
                "models": p.models,
            })
        })
        .collect();
    let val = json!({
        "providers": providers,
        "formats": AI_FORMAT_OPTIONS,
    });
    serde_json::to_string(&val).unwrap_or_else(|_| "{\"providers\":[],\"formats\":[]}".to_string())
}

fn global_slot() -> &'static Mutex<Option<AndroidRuntime>> {
    static RUNTIME: OnceLock<Mutex<Option<AndroidRuntime>>> = OnceLock::new();
    RUNTIME.get_or_init(|| Mutex::new(None))
}

pub fn with_runtime<R>(f: impl FnOnce(&mut AndroidRuntime) -> R) -> Result<R, String> {
    let mut guard = global_slot().lock().unwrap_or_else(|e| e.into_inner());
    let rt = guard
        .as_mut()
        .ok_or_else(|| "Hakimi runtime is not initialized".to_string())?;
    Ok(f(rt))
}

pub fn init_global(
    config_dir: &str,
    active_pack_id: Option<&str>,
) -> Result<FrameSnapshot, String> {
    let mut guard = global_slot().lock().unwrap_or_else(|e| e.into_inner());
    let rt = AndroidRuntime::new(PathBuf::from(config_dir), active_pack_id)?;
    let snap = rt.snapshot();
    *guard = Some(rt);
    Ok(snap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_bridge_init_poke_drag_and_stealth() {
        let mut rt = AndroidRuntime::new_in_memory();
        let snap = rt.snapshot();
        assert_eq!(snap.pack_id, "hakimi");
        assert!(!snap.stealth);
        assert!((snap.opacity - 1.0).abs() < 0.01);

        // Poke produces bubble text.
        let poked = rt.on_pointer_event(POINTER_POKE, 0.0, 0.0);
        assert!(poked.bubble_text.is_some());

        // Drag start/move/end transitions cleanly.
        let dragging = rt.on_pointer_event(POINTER_DRAG_START, 0.0, 0.0);
        assert!(dragging.dragging);
        assert_eq!(dragging.mood, "drag");
        let moved = rt.on_pointer_event(POINTER_DRAG_MOVE, 12.0, 0.0);
        assert!(moved.dragging);
        let ended = rt.on_pointer_event(POINTER_DRAG_END, 0.0, 0.0);
        assert!(!ended.dragging);

        // Stealth mode locks opacity to 0.36 and ignores pokes silently.
        let stealth = rt.on_pointer_event(POINTER_TOGGLE_STEALTH, 0.0, 0.0);
        assert!(stealth.stealth);
        assert!((stealth.opacity - 0.36).abs() < 0.01);
        assert_eq!(stealth.mood, "sleepy");
        let stealth_poke = rt.on_pointer_event(POINTER_POKE, 0.0, 0.0);
        assert!(stealth_poke.stealth);
        assert!(stealth_poke.bubble_text.is_none());

        // Wake exits stealth.
        let woke = rt.on_pointer_event(POINTER_TOGGLE_STEALTH, 0.0, 0.0);
        assert!(!woke.stealth);
    }

    #[test]
    fn android_bridge_sprite_png_and_pack_helpers() {
        let _rt = AndroidRuntime::new_in_memory();

        let png = get_sprite_png("wink", 0);
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));

        let packs: Value = serde_json::from_str(&list_packs_json()).unwrap();
        let arr = packs.as_array().unwrap();
        assert!(arr
            .iter()
            .any(|p| p["id"] == "hakimi" && p["is_builtin"] == true));

        let providers: Value = serde_json::from_str(&get_providers_json()).unwrap();
        assert!(providers["providers"].as_array().unwrap().len() >= 20);
        assert!(providers["formats"].as_array().unwrap().len() >= 5);

        let missing = std::env::temp_dir().join("hakimi-nonexistent-pack-dir");
        let invalid_report: Value =
            serde_json::from_str(&validate_pack_json(&missing.to_string_lossy())).unwrap();
        assert_eq!(invalid_report["valid"], false);
    }

    #[test]
    fn android_bridge_config_patch_round_trip() {
        let mut rt = AndroidRuntime::new_in_memory();
        let res = rt.update_config_json(
            r#"{"scale":1.25,"stealth_opacity":0.36,"animations":false,"ai":{"enabled":true,"provider":"deepseek","model":"deepseek-chat"}}"#,
        );
        assert_eq!(res["ok"], true);
        let parsed: Value = serde_json::from_str(&rt.get_config_json()).unwrap();
        assert_eq!(parsed["version"], APP_VERSION);
        assert!((parsed["config"]["scale"].as_f64().unwrap() - 1.25).abs() < 0.01);
        assert_eq!(parsed["config"]["animations"], false);
        assert_eq!(parsed["config"]["ai"]["provider"], "deepseek");
        assert!(parsed["pack_revision"].as_u64().unwrap_or(0) >= 1);
    }

    #[test]
    fn android_bridge_rejects_concurrent_chat_and_resets_pack_memory_gen() {
        let mut rt = AndroidRuntime::new_in_memory();
        rt.chat_in_flight_id = Some(42);
        rt.state.config.ai.api_key = "test-key".to_string();
        rt.state.config.ai.base_url = "https://api.openai.com/v1".to_string();
        let err = rt.send_user_message("hello").unwrap_err();
        assert!(err.contains("already in progress"), "got: {err}");
        assert_eq!(rt.chat_in_flight_id, Some(42));

        // Verify clear_memory_for_pack removes memory file and bumps .gen.
        let pack_id = format!("test-gen-{}-{:08x}", std::process::id(), fastrand::u32(..));
        let path = crate::core::config::ai_memory_path_for_pack(&pack_id, "chat");
        let dir = path.parent().unwrap().to_path_buf();
        std::fs::create_dir_all(&dir).unwrap();
        let gen_path = dir.join(".hakimi-ai-chat.gen");
        std::fs::write(
            &path,
            r#"{"schema_version":1,"generation":5,"messages":[]}"#,
        )
        .unwrap();
        clear_memory_for_pack(&pack_id);
        assert!(!path.exists());
        let bumped = std::fs::read_to_string(&gen_path).unwrap();
        assert_eq!(bumped.trim(), "6");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn android_bridge_ai_memory_config_patch_round_trip() {
        let mut rt = AndroidRuntime::new_in_memory();
        let res = rt.update_config_json(
            r#"{"ai":{"persist_context":false,"memory_turns":20,"memory_unlimited":true,"memory_ttl_mins":360,"memory_context_chars":64000,"memory_summary_chars":2400,"memory_compact_ratio":75}}"#,
        );
        assert_eq!(res["ok"], true);
        let parsed: Value = serde_json::from_str(&rt.get_config_json()).unwrap();
        let ai = &parsed["config"]["ai"];
        assert_eq!(ai["persist_context"], false);
        assert_eq!(ai["memory_turns"], 20);
        assert_eq!(ai["memory_unlimited"], true);
        assert_eq!(ai["memory_ttl_mins"], 360);
        assert_eq!(ai["memory_context_chars"], 64000);
        assert_eq!(ai["memory_summary_chars"], 2400);
        assert_eq!(ai["memory_compact_ratio"], 75);

        let res2 = rt.update_config_json(r#"{"ai":{"memory_turns":12}}"#);
        assert_eq!(res2["ok"], true);
        let parsed2: Value = serde_json::from_str(&rt.get_config_json()).unwrap();
        assert_eq!(parsed2["config"]["ai"]["memory_turns"], 12);
        assert_eq!(parsed2["config"]["ai"]["memory_unlimited"], false);

        let res3 = rt.update_config_json(
            r#"{"ai":{"memory_context_chars":100,"memory_compact_ratio":300}}"#,
        );
        assert_eq!(res3["ok"], true);
        let parsed3: Value = serde_json::from_str(&rt.get_config_json()).unwrap();
        assert_eq!(parsed3["config"]["ai"]["memory_context_chars"], 4000);
        assert_eq!(parsed3["config"]["ai"]["memory_compact_ratio"], 100);
    }
}
