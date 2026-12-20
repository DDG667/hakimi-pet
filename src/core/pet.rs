use crate::core::ai::{
    AMBIENT_CONTEXT_CHAR_BUDGET, AMBIENT_SUMMARY_MAX_CHARS, AiMemoryStore, AiRequest, AiResult,
    AiTrigger, CHAT_CONTEXT_CHAR_BUDGET, ChatMessage, ChatRole, clip_text_chars,
    compact_memory_store, dedup_consecutive_ambient_pokes, format_ambient_reply_memory,
    format_chat_reply_memory, generate_opencode_session_id, unix_now_secs,
};
use crate::core::config::{
    AI_FORMAT_OPTIONS, AI_PROVIDERS, AiConfig, AppConfig, BUBBLE_FADE_IN_MS, BUBBLE_FADE_OUT_MS,
    DEFAULT_MARGIN_BOTTOM, DEFAULT_MARGIN_RIGHT, FLOAT_AMP_NORMAL, FLOAT_AMP_STEALTH,
    FLOAT_PERIOD_MUSIC, FLOAT_PERIOD_NORMAL, FLOAT_PERIOD_STEALTH, HW_ALERT_COOLDOWN_SEC,
    LATE_NIGHT_COOLDOWN_SEC, MANUAL_POSE_GRACE_SEC, TILT_PAD_X, local_hour_minute,
};
use crate::core::i18n::{
    self, Language, format_hw_summary, msg_ai_clipboard_invalid,
    msg_ai_diagnosing, msg_ai_key_pasted, msg_ai_memory_cleared, msg_ai_model_clipboard_invalid,
    msg_ai_model_pasted, msg_ai_not_configured_hint, msg_ai_test_failed, msg_ai_testing,
    msg_ai_thinking, msg_ai_toggled, msg_ai_url_pasted, msg_bubble_ask_ai_hint,
    msg_gpu_hot, msg_late_night, msg_now_playing, msg_pomo_cancel,
    msg_pomo_done, msg_pomo_start, msg_pomo_stop, msg_ram_high, msg_reset_pos,
    msg_update_available, msg_update_failed, msg_update_up_to_date, msg_wake,
    pick_drag_drop_reaction, ui_strings,
};
use crate::core::ipc::{FailedCmdContext, IpcRequest, StatusResponse};
use crate::core::mood::{AWAKE_IDLE_MOODS, ALL_MOODS, BubbleStyle, Mood};
use crate::core::quips::pick_short_click_quip;
use crate::core::update::{APP_RELEASES_URL, APP_REPO_URL, UpdateStatus};
use crate::platform::{HwStatus, TrackInfo};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub const fn contains(self, px: f64, py: f64) -> bool {
        px >= self.x as f64
            && px < (self.x + self.w) as f64
            && py >= self.y as f64
            && py < (self.y + self.h) as f64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuPage {
    QuickActions,
    Settings,
    AiSettings,
    AiProviders,
    AiFormats,
    AiModels,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SliderKind {
    Scale,
    NormalOpacity,
    StealthOpacity,
    AiPokeChance,
    AiCooldown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    EnterStealth,
    RandomPose,
    TogglePomodoro,
    OpenSettings,
    OpenAiSettings,
    OpenAiProviders,
    SelectAiProvider(usize),
    OpenAiFormats,
    SelectAiFormat(usize),
    OpenAiModels,
    SelectAiModel(usize),
    PasteAiModelFromClipboard,
    ToggleRoast,
    ResetPos,
    Quit,
    BackToQuickActions,
    ResetConfig,
    CycleLanguage,
    ToggleAutoHideFullscreen,
    ToggleMediaToast,
    ToggleLateNightCare,
    ToggleAnimations,
    ToggleAi,
    CycleAiProvider,
    CycleAiProviderPrev,
    CycleAiFormat,
    CycleAiFormatPrev,
    CycleAiModel,
    CycleAiModelPrev,
    CycleAiMemoryTurns,
    CycleAiMemoryTurnsPrev,
    ClearAiMemory,
    PasteAiFromClipboard,
    OpenConfigFile,
    TestAiConnection,
    ToggleAiReactPoke,
    ToggleAiReactMedia,
    ToggleAiReactAlerts,
    ToggleAiReactPomodoro,
    ToggleAiReactLateNight,
    OpenAbout,
    OpenRepoUrl,
    OpenReleaseUrl,
    CheckUpdate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiDialogAction {
    Copy,
    ToggleFollowUp,
    FollowUpExplain,
    FollowUpAlternative,
    FollowUpClipboard,
    CopyTerminalAsk,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AiDialogTurn {
    pub user_label: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiDialogState {
    pub title: String,
    pub summary: String,
    pub detail: String,
    pub turns: Vec<AiDialogTurn>,
    pub copy_text: String,
    pub copied: bool,
    pub cmd_copied: bool,
    pub follow_up_open: bool,
    pub loading: bool,
    pub status_hint: Option<String>,
    pub pending_user_label: Option<String>,
    pub dialog_session_id: String,
    pub dialog_history: Vec<ChatMessage>,
    pub scroll_y: i32,
    pub max_scroll_y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BubbleAction {
    Diagnose(FailedCmdContext),
    OpenUrl(String),
}

#[derive(Debug, Clone)]
pub struct BubbleState {
    pub text: String,
    pub style: BubbleStyle,
    pub shown_at: Instant,
    pub expires_at: Instant,
    pub fading_out_at: Option<Instant>,
    pub action: Option<BubbleAction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceLayout {
    pub surf_w: i32,
    pub surf_h: i32,
    pub avatar_rect: Rect,
    pub avatar_visual_x: i32,
    pub bubble_rect: Option<Rect>,
    pub bubble_above: bool,
    pub bubble_left_aligned: bool,
    pub bubble_tail_x_in_bubble: i32,
    pub menu_rect: Option<Rect>,
    pub dialog_rect: Option<Rect>,
    pub eff_margin_right: i32,
    pub eff_margin_bottom: i32,
    pub input_rects: Vec<Rect>,
}

#[derive(Debug, Clone, Default)]
pub struct StateOutcome {
    pub needs_redraw: bool,
    pub save_pos: Option<(i32, i32)>,
    pub save_config: bool,
    pub bubble_timeout: Option<Duration>,
    pub cancel_bubble_timer: bool,
    pub quit: bool,
    pub toggle_roast: bool,
    pub ai_request: Option<AiRequest>,
    pub save_ai_memory: bool,
    pub clear_ai_memory: bool,
    pub mark_ai_diagnose_hint_seen: bool,
    pub paste_ai_clipboard: bool,
    pub paste_ai_model_clipboard: bool,
    pub follow_up_ai_clipboard: bool,
    pub open_config_file: bool,
    pub copy_to_clipboard: Option<String>,
    pub check_update: bool,
    pub open_url: Option<String>,
}

pub struct PetState {
    pub started_at: Instant,
    pub config: AppConfig,
    pub current_mood: Mood,
    pub mood_variant_seed: u64,
    pub stealth: bool,
    pub dragging: bool,
    pub media_playing: bool,
    pub track: Option<TrackInfo>,
    pub fullscreen_active: bool,

    pub menu_open: bool,
    pub menu_page: MenuPage,
    pub menu_hover: Option<usize>,
    pub active_slider: Option<SliderKind>,
    pub roast_disabled: bool,

    pub margin_right: i32,
    pub margin_bottom: i32,
    pub screen_w: i32,
    pub screen_h: i32,

    pub bubble: Option<BubbleState>,
    pub last_interaction: Instant,
    pub manual_pose_until: Option<Instant>,
    pub last_gpu_alert: Option<Instant>,
    pub last_ram_alert: Option<Instant>,
    pub last_late_night_alert: Option<Instant>,
    pub pomodoro_end: Option<Instant>,

    pub poke_streak: u32,
    pub last_poke: Option<Instant>,
    pub daily_pokes: u32,

    pub hw_status: HwStatus,
    pub float_phase: f64,
    pub last_float_tick: Instant,
    pub bounce_started: Option<Instant>,
    pub drag_tilt_rad: f32,

    pub ai_seq: u64,
    pub ai_in_flight_id: Option<u64>,
    pub last_ai_call: Option<Instant>,
    pub ai_history: Vec<ChatMessage>,
    pub ai_summary: String,
    pub ai_updated_at: u64,
    pub ai_session_id: String,
    pub ai_diagnose_hint_seen: bool,
    pub ai_dialog: Option<AiDialogState>,
    pub ai_dialog_hover: Option<usize>,
    pub last_drag_quip: Option<&'static str>,
    pub last_poke_quip: Option<String>,
    pub last_toasted_track: Option<(String, Instant)>,
    pub update_status: UpdateStatus,
}

impl PetState {
    pub fn new(margin_right: i32, margin_bottom: i32, roast_disabled: bool, config: AppConfig) -> Self {
        let now = Instant::now();
        let mut cfg = config;
        cfg.clamp();
        let mut state = Self {
            started_at: now,
            config: cfg,
            current_mood: Mood::Wink,
            mood_variant_seed: fastrand::u64(..),
            stealth: false,
            dragging: false,
            media_playing: false,
            track: None,
            fullscreen_active: false,
            menu_open: false,
            menu_page: MenuPage::QuickActions,
            menu_hover: None,
            active_slider: None,
            roast_disabled,
            margin_right,
            margin_bottom,
            screen_w: 1600,
            screen_h: 1000,
            bubble: None,
            last_interaction: now,
            manual_pose_until: None,
            last_gpu_alert: None,
            last_ram_alert: None,
            last_late_night_alert: None,
            pomodoro_end: None,
            poke_streak: 0,
            last_poke: None,
            daily_pokes: 0,
            hw_status: HwStatus::default(),
            float_phase: 0.0,
            last_float_tick: now,
            bounce_started: None,
            drag_tilt_rad: 0.0,
            ai_seq: 0,
            ai_in_flight_id: None,
            last_ai_call: None,
            ai_history: Vec::new(),
            ai_summary: String::new(),
            ai_updated_at: 0,
            ai_session_id: generate_opencode_session_id(),
            ai_diagnose_hint_seen: false,
            ai_dialog: None,
            ai_dialog_hover: None,
            last_drag_quip: None,
            last_poke_quip: None,
            last_toasted_track: None,
            update_status: UpdateStatus::Idle,
        };
        state.clamp_margins();
        state
    }

    pub fn avatar_size(&self) -> i32 {
        self.config.avatar_size()
    }

    pub fn lang(&self) -> Language {
        self.config.resolved_language()
    }

    pub const fn is_hidden(&self) -> bool {
        self.fullscreen_active && self.config.auto_hide_fullscreen
    }

    pub fn pomodoro_remaining_secs(&self) -> Option<u64> {
        let end = self.pomodoro_end?;
        let now = Instant::now();
        if end > now {
            Some(end.duration_since(now).as_secs().max(1))
        } else {
            Some(0)
        }
    }

    pub fn trigger_bounce(&mut self) {
        if self.config.animations && !self.stealth {
            self.bounce_started = Some(Instant::now());
        }
    }

    pub fn update_screen_bounds(&mut self, width: i32, height: i32) -> bool {
        if width <= 0 || height <= 0 {
            return false;
        }
        let changed = self.screen_w != width || self.screen_h != height;
        self.screen_w = width;
        self.screen_h = height;
        self.clamp_margins();
        changed
    }

    pub fn clamp_margins(&mut self) {
        let av = self.avatar_size();
        let max_r = (self.screen_w - av - 16).max(20);
        let max_b = (self.screen_h - av - 40).max(20);
        self.margin_right = self.margin_right.clamp(0, max_r);
        self.margin_bottom = self.margin_bottom.clamp(0, max_b);
    }

    pub fn set_mood(&mut self, mood: Mood) {
        if self.stealth {
            self.current_mood = Mood::Sleepy;
            self.mood_variant_seed = 0;
        } else {
            if self.current_mood != mood {
                self.mood_variant_seed = fastrand::u64(..);
                self.trigger_bounce();
            } else {
                self.mood_variant_seed = self.mood_variant_seed.wrapping_add(1);
            }
            self.current_mood = mood;
        }
    }

    pub fn show_message(
        &mut self,
        text: impl Into<String>,
        mood: Mood,
        duration_secs: u64,
    ) -> StateOutcome {
        self.show_message_inner(text, mood, duration_secs, true)
    }

    pub fn bubble_is_actionable(&self) -> bool {
        self.bubble
            .as_ref()
            .is_some_and(|b| b.action.is_some() && b.fading_out_at.is_none())
    }

    pub fn on_bubble_click(&mut self) -> StateOutcome {
        if self.stealth {
            return StateOutcome::default();
        }
        let action = self.bubble.as_ref().and_then(|b| b.action.clone());
        match action {
            None => self.hide_bubble(),
            Some(BubbleAction::OpenUrl(url)) => {
                let mut out = self.hide_bubble();
                out.open_url = Some(url);
                out
            }
            Some(BubbleAction::Diagnose(ctx)) => {
                let lang = self.lang();
                let mark_seen = !self.ai_diagnose_hint_seen;
                if mark_seen {
                    self.ai_diagnose_hint_seen = true;
                }
                if !self.config.ai.is_configured() {
                    let mut out = self.show_message(msg_ai_not_configured_hint(lang), Mood::Think, 5);
                    out.mark_ai_diagnose_hint_seen = mark_seen;
                    return out;
                }
                self.cancel_pending_ai();
                let id = self.ai_seq;
                self.ai_in_flight_id = Some(id);
                let think_dur = (self.config.ai.timeout_ms / 1000 + 2).clamp(5, 60);
                let mut out =
                    self.show_message_inner(msg_ai_diagnosing(lang), Mood::Think, think_dur, false);
                out.mark_ai_diagnose_hint_seen = mark_seen;
                out.ai_request = Some(AiRequest {
                    id,
                    lang,
                    trigger: AiTrigger::DiagnoseBubble {
                        command: ctx.cmd,
                        exit_code: ctx.exit_code,
                        cwd: ctx.cwd,
                        local_hint: ctx.local_hint,
                    },
                    fallback_text: msg_ai_test_failed(lang),
                    fallback_mood: Mood::Sweat,
                    duration_secs: 12,
                    showed_thinking: true,
                    config: self.config.ai.clone(),
                    history: Vec::new(),
                    summary: String::new(),
                    session_id: generate_opencode_session_id(),
                });
                out
            }
        }
    }

    fn show_message_inner(
        &mut self,
        text: impl Into<String>,
        mood: Mood,
        duration_secs: u64,
        cancel_ai: bool,
    ) -> StateOutcome {
        self.show_message_with_action(text, mood, duration_secs, cancel_ai, None)
    }

    fn show_message_with_action(
        &mut self,
        text: impl Into<String>,
        mood: Mood,
        duration_secs: u64,
        cancel_ai: bool,
        action: Option<BubbleAction>,
    ) -> StateOutcome {
        let mut out = StateOutcome::default();
        if self.stealth {
            return out;
        }
        if cancel_ai {
            self.cancel_pending_ai();
        }
        let now = Instant::now();
        let dur = Duration::from_secs(duration_secs.max(2));
        self.last_interaction = now;
        self.manual_pose_until = None;
        self.set_mood(mood);
        self.trigger_bounce();
        self.bubble = Some(BubbleState {
            text: text.into(),
            style: mood.bubble_style(),
            shown_at: now,
            expires_at: now + dur,
            fading_out_at: None,
            action,
        });
        out.needs_redraw = true;
        out.bubble_timeout = Some(dur);
        out
    }

    fn cancel_pending_ai(&mut self) {
        self.ai_in_flight_id = None;
        self.ai_seq = self.ai_seq.wrapping_add(1);
    }

    pub fn load_ai_memory_store(&mut self, mut store: AiMemoryStore) {
        compact_memory_store(
            &mut store,
            self.config.ai.memory_turns,
            self.config.ai.memory_ttl_mins,
            unix_now_secs(),
            AMBIENT_CONTEXT_CHAR_BUDGET,
            AMBIENT_SUMMARY_MAX_CHARS,
        );
        self.ai_history = store.messages;
        self.ai_summary = store.summary;
        self.ai_updated_at = store.updated_at;
        self.ai_session_id = store.session_id;
    }

    pub fn ai_memory_store(&self) -> AiMemoryStore {
        let mut store = AiMemoryStore {
            session_id: self.ai_session_id.clone(),
            summary: self.ai_summary.clone(),
            updated_at: self.ai_updated_at,
            messages: self.ai_history.clone(),
        };
        compact_memory_store(
            &mut store,
            self.config.ai.memory_turns,
            self.config.ai.memory_ttl_mins,
            unix_now_secs(),
            AMBIENT_CONTEXT_CHAR_BUDGET,
            AMBIENT_SUMMARY_MAX_CHARS,
        );
        store
    }

    pub fn ai_memory_used_turns(&self) -> usize {
        self.ai_memory_store().messages.len() / 2
    }

    fn compact_ambient_state(&mut self) {
        let mut store = AiMemoryStore {
            session_id: self.ai_session_id.clone(),
            summary: self.ai_summary.clone(),
            updated_at: self.ai_updated_at,
            messages: std::mem::take(&mut self.ai_history),
        };
        compact_memory_store(
            &mut store,
            self.config.ai.memory_turns,
            self.config.ai.memory_ttl_mins,
            unix_now_secs(),
            AMBIENT_CONTEXT_CHAR_BUDGET,
            AMBIENT_SUMMARY_MAX_CHARS,
        );
        self.ai_history = store.messages;
        self.ai_summary = store.summary;
        self.ai_updated_at = store.updated_at;
        self.ai_session_id = store.session_id;
    }

    fn try_build_ambient_ai(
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
        let Some(dlg) = self.ai_dialog.as_mut() else {
            return StateOutcome::default();
        };
        if dlg.loading {
            return StateOutcome::default();
        }
        dlg.loading = true;
        dlg.copied = false;
        dlg.cmd_copied = false;
        dlg.status_hint = None;
        dlg.pending_user_label = Some(user_label);
        let dialog_history = dlg.dialog_history.clone();
        let dialog_sid = if dlg.dialog_session_id.trim().is_empty() {
            let sid = generate_opencode_session_id();
            dlg.dialog_session_id = sid.clone();
            sid
        } else {
            dlg.dialog_session_id.clone()
        };
        self.cancel_pending_ai();
        let id = self.ai_seq;
        self.ai_in_flight_id = Some(id);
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
                summary: String::new(),
                session_id: dialog_sid,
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
        if self.stealth || (!res.is_diagnose_bubble && (self.dragging || self.is_hidden())) {
            return StateOutcome::default();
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
                    summary: String::new(),
                    updated_at: ts,
                    messages: std::mem::take(&mut dlg.dialog_history),
                };
                compact_memory_store(&mut d_store, 12, 0, ts, CHAT_CONTEXT_CHAR_BUDGET, 0);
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
                if !self.dragging {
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
                if !self.dragging {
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
                if !self.dragging {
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
                if !res.is_test && self.config.ai.memory_turns > 0 {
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
                    save_mem = true;
                }
                let mut out =
                    self.show_message_inner(reply.bubble, reply.mood, res.duration_secs, false);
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
                self.show_message_inner(text, res.fallback_mood, dur, false)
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
            let preset_url = self.config.ai.preset().base_url.trim_end_matches('/');
            self.config.ai.base_url = clean_url.to_string();
            self.config.ai.api_format = "auto".to_string();
            if preset_url.is_empty() || !preset_url.eq_ignore_ascii_case(clean_url) {
                self.config.ai.provider = "custom".to_string();
            }
            self.config.clamp();
            msg_ai_url_pasted(lang, &self.config.ai.base_url)
        } else {
            self.config.ai.api_key = trimmed.to_string();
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

    pub fn hide_bubble(&mut self) -> StateOutcome {
        let mut out = StateOutcome::default();
        if let Some(b) = &mut self.bubble {
            if self.config.animations && !self.stealth && b.fading_out_at.is_none() {
                b.fading_out_at = Some(Instant::now());
                out.needs_redraw = true;
            } else {
                self.bubble = None;
                out.needs_redraw = true;
            }
        }
        let resting = self.resting_mood();
        if self.current_mood != resting {
            self.set_mood(resting);
            out.needs_redraw = true;
        }
        out.cancel_bubble_timer = true;
        out
    }

    pub const fn resting_mood(&self) -> Mood {
        if self.stealth {
            Mood::Sleepy
        } else if self.media_playing {
            Mood::Music
        } else {
            Mood::Wink
        }
    }

    pub fn enter_drag(&mut self) -> StateOutcome {
        let mut out = StateOutcome::default();
        if self.dragging {
            return out;
        }
        self.dragging = true;
        if self.ai_dialog.is_none() {
            self.cancel_pending_ai();
        }
        self.menu_open = false;
        self.menu_hover = None;
        self.active_slider = None;
        self.bubble = None;
        self.ai_dialog_hover = None;
        self.drag_tilt_rad = 0.0;
        out.cancel_bubble_timer = true;
        if self.stealth {
            self.set_mood(Mood::Sleepy);
        } else {
            self.set_mood(Mood::Drag);
        }
        out.needs_redraw = true;
        out
    }

    pub fn apply_drag_delta(&mut self, dx: i32, dy: i32) -> bool {
        if !self.dragging || (dx == 0 && dy == 0) {
            return false;
        }
        let old = (self.margin_right, self.margin_bottom);
        self.margin_right -= dx;
        self.margin_bottom -= dy;
        self.clamp_margins();
        self.update_drag_tilt(dx as f64);
        old != (self.margin_right, self.margin_bottom)
    }

    pub fn update_drag_tilt(&mut self, dx: f64) {
        if !self.config.animations || self.stealth {
            self.drag_tilt_rad = 0.0;
            return;
        }
        let target = (-(dx as f32) * 0.015).clamp(-0.16, 0.16);
        self.drag_tilt_rad = self.drag_tilt_rad * 0.65 + target * 0.35;
    }

    pub fn end_drag(&mut self) -> StateOutcome {
        let mut out = StateOutcome::default();
        if !self.dragging {
            return out;
        }
        self.dragging = false;
        out.save_pos = Some((self.margin_right, self.margin_bottom));
        if self.stealth {
            self.drag_tilt_rad = 0.0;
            self.set_mood(Mood::Sleepy);
            out.needs_redraw = true;
        } else if let Some(dlg) = self.ai_dialog.as_ref() {
            self.last_interaction = Instant::now();
            self.drag_tilt_rad = 0.0;
            let mood = if dlg.loading {
                Mood::Think
            } else {
                self.resting_mood()
            };
            self.set_mood(mood);
            out.needs_redraw = true;
        } else {
            self.last_interaction = Instant::now();
            let av = self.avatar_size();
            let near_top = self.margin_bottom > self.screen_h - av - 180;
            let near_left = self.margin_right > self.screen_w - av - 220;
            let near_home = self.margin_right <= 60 && self.margin_bottom <= 60;
            let (mood, text) = pick_drag_drop_reaction(
                self.lang(),
                near_top,
                near_left,
                near_home,
                self.last_drag_quip,
            );
            self.last_drag_quip = Some(text);
            let msg_out = self.show_message(text, mood, 4);
            out.needs_redraw = msg_out.needs_redraw;
            out.bubble_timeout = msg_out.bubble_timeout;
        }
        out
    }

    pub fn short_click(&mut self) -> StateOutcome {
        if self.stealth {
            return StateOutcome::default();
        }
        let now = Instant::now();
        self.last_interaction = now;
        self.daily_pokes = self.daily_pokes.saturating_add(1);
        if let Some(prev) = self.last_poke {
            if now.duration_since(prev) <= Duration::from_secs(5) {
                self.poke_streak = self.poke_streak.saturating_add(1);
            } else {
                self.poke_streak = 1;
            }
        } else {
            self.poke_streak = 1;
        }
        self.last_poke = Some(now);

        let (mood, msg) = pick_short_click_quip(
            &self.hw_status,
            &self.config,
            self.poke_streak,
            self.daily_pokes,
            self.media_playing,
            self.track.as_ref(),
            self.last_poke_quip.as_deref(),
        );
        self.last_poke_quip = Some(msg.clone());
        let streak_bonus = if matches!(self.poke_streak, 10 | 20 | 30 | 50 | 100) {
            0.45
        } else if self.poke_streak >= 12 {
            0.35
        } else if self.poke_streak >= 7 {
            0.25
        } else if self.poke_streak >= 4 {
            0.15
        } else {
            0.0
        };
        let effective_chance =
            (self.config.ai.poke_chance + streak_bonus).min(self.config.ai.poke_chance.max(0.88));
        if self.config.ai.react_to_poke
            && self.config.ai.is_ambient_ready()
            && self.config.ai.poke_chance > 0.0
            && fastrand::f32() < effective_chance
        {
            let hw_summary = format_hw_summary(self.lang(), &self.hw_status);
            let track = self.track.as_ref().map(|t| t.format_short());
            if let Some(req) = self.try_build_ambient_ai(
                AiTrigger::Poke {
                    streak: self.poke_streak,
                    daily_pokes: self.daily_pokes,
                    hw_summary,
                    media_playing: self.media_playing,
                    track,
                },
                msg.clone(),
                mood,
                6,
                true,
            ) {
                let think_dur = (req.config.timeout_ms / 1000 + 2).clamp(4, 60);
                let mut out = self.show_message_inner(
                    msg_ai_thinking(self.lang()),
                    Mood::Think,
                    think_dur,
                    false,
                );
                out.ai_request = Some(req);
                return out;
            }
        }
        self.show_message(msg, mood, 6)
    }

    pub fn right_click(&mut self) -> StateOutcome {
        if self.stealth {
            self.exit_stealth()
        } else {
            self.menu_open = !self.menu_open;
            if self.menu_open {
                self.menu_page = MenuPage::QuickActions;
                self.ai_dialog_hover = None;
            }
            self.menu_hover = None;
            self.active_slider = None;
            StateOutcome {
                needs_redraw: true,
                ..Default::default()
            }
        }
    }

    pub fn dismiss_menu(&mut self) -> StateOutcome {
        if !self.menu_open {
            return StateOutcome::default();
        }
        self.menu_open = false;
        self.menu_hover = None;
        self.active_slider = None;
        StateOutcome {
            needs_redraw: true,
            ..Default::default()
        }
    }

    pub fn enter_stealth(&mut self) -> StateOutcome {
        self.stealth = true;
        self.cancel_pending_ai();
        self.menu_open = false;
        self.menu_hover = None;
        self.active_slider = None;
        self.bubble = None;
        self.ai_dialog = None;
        self.ai_dialog_hover = None;
        self.manual_pose_until = None;
        self.bounce_started = None;
        self.drag_tilt_rad = 0.0;
        self.set_mood(Mood::Sleepy);
        StateOutcome {
            needs_redraw: true,
            cancel_bubble_timer: true,
            ..Default::default()
        }
    }

    pub fn exit_stealth(&mut self) -> StateOutcome {
        self.stealth = false;
        self.menu_open = false;
        self.menu_hover = None;
        self.active_slider = None;
        self.last_interaction = Instant::now();
        self.show_message(msg_wake(self.lang()), Mood::Paw, 3)
    }

    pub fn random_pose(&mut self) -> StateOutcome {
        if self.stealth {
            return StateOutcome::default();
        }
        let now = Instant::now();
        self.last_interaction = now;
        self.cancel_pending_ai();
        self.manual_pose_until = Some(now + Duration::from_secs(MANUAL_POSE_GRACE_SEC));
        let choices: Vec<Mood> = ALL_MOODS
            .iter()
            .copied()
            .filter(|&m| m != self.current_mood && m != Mood::Sleepy && m != Mood::Drag)
            .collect();
        let chosen = choices[fastrand::usize(..choices.len())];
        self.set_mood(chosen);
        StateOutcome {
            needs_redraw: true,
            ..Default::default()
        }
    }

    pub fn reset_position(&mut self) -> StateOutcome {
        self.margin_right = DEFAULT_MARGIN_RIGHT;
        self.margin_bottom = DEFAULT_MARGIN_BOTTOM;
        self.clamp_margins();
        let mut out = if !self.stealth {
            self.show_message(msg_reset_pos(self.lang()), Mood::Sparkle, 4)
        } else {
            StateOutcome {
                needs_redraw: true,
                ..Default::default()
            }
        };
        out.save_pos = Some((self.margin_right, self.margin_bottom));
        out
    }

    pub fn toggle_pomodoro(&mut self, custom_mins: Option<u64>) -> StateOutcome {
        let lang = self.lang();
        if self.pomodoro_end.is_some() {
            self.pomodoro_end = None;
            return self.show_message(msg_pomo_cancel(lang), Mood::Wink, 4);
        }
        let mins = custom_mins.unwrap_or(self.config.pomodoro_mins).clamp(1, 120);
        self.pomodoro_end = Some(Instant::now() + Duration::from_secs(mins * 60));
        self.show_message(msg_pomo_start(lang, mins), Mood::Sparkle, 4)
    }

    pub fn slider_ratio(&self, kind: SliderKind) -> f32 {
        match kind {
            SliderKind::Scale => (self.config.scale - 0.6) / (1.8 - 0.6),
            SliderKind::NormalOpacity => (self.config.normal_opacity - 0.40) / (1.0 - 0.40),
            SliderKind::StealthOpacity => (self.config.stealth_opacity - 0.15) / (0.70 - 0.15),
            SliderKind::AiPokeChance => self.config.ai.poke_chance,
            SliderKind::AiCooldown => ((self.config.ai.cooldown_sec as f32) - 10.0) / 290.0,
        }
        .clamp(0.0, 1.0)
    }

    pub fn apply_slider_value(&mut self, kind: SliderKind, ratio: f32) -> StateOutcome {
        let r = ratio.clamp(0.0, 1.0);
        match kind {
            SliderKind::Scale => {
                self.config.scale = 0.6 + r * (1.8 - 0.6);
            }
            SliderKind::NormalOpacity => {
                self.config.normal_opacity = 0.40 + r * (1.0 - 0.40);
            }
            SliderKind::StealthOpacity => {
                self.config.stealth_opacity = 0.15 + r * (0.70 - 0.15);
            }
            SliderKind::AiPokeChance => {
                self.config.ai.poke_chance = (r * 20.0).round() / 20.0;
            }
            SliderKind::AiCooldown => {
                self.config.ai.cooldown_sec =
                    (((10.0 + r * 290.0) / 5.0).round() as u64 * 5).clamp(10, 300);
            }
        }
        self.config.clamp();
        self.clamp_margins();
        StateOutcome {
            needs_redraw: true,
            ..Default::default()
        }
    }

    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub fn adjust_scale(&mut self, delta: f32) -> StateOutcome {
        let old = self.config.scale;
        self.config.scale += delta;
        self.config.clamp();
        if (self.config.scale - old).abs() < 0.001 {
            return StateOutcome::default();
        }
        self.clamp_margins();
        StateOutcome {
            needs_redraw: true,
            save_config: true,
            ..Default::default()
        }
    }

    pub fn execute_menu_action(&mut self, action: MenuAction) -> StateOutcome {
        match action {
            MenuAction::OpenSettings => {
                self.menu_page = MenuPage::Settings;
                self.menu_hover = None;
                self.active_slider = None;
                return StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                };
            }
            MenuAction::OpenAiSettings => {
                self.menu_page = MenuPage::AiSettings;
                self.menu_hover = None;
                self.active_slider = None;
                return StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                };
            }
            MenuAction::OpenAbout => {
                self.menu_page = MenuPage::About;
                self.menu_hover = None;
                self.active_slider = None;
                return StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                };
            }
            MenuAction::OpenRepoUrl => {
                return StateOutcome {
                    open_url: Some(APP_REPO_URL.to_string()),
                    ..Default::default()
                };
            }
            MenuAction::OpenReleaseUrl => {
                let url = match &self.update_status {
                    UpdateStatus::Available { url, .. } => url.clone(),
                    _ => APP_RELEASES_URL.to_string(),
                };
                return StateOutcome {
                    open_url: Some(url),
                    ..Default::default()
                };
            }
            MenuAction::CheckUpdate => {
                if matches!(self.update_status, UpdateStatus::Checking) {
                    return StateOutcome::default();
                }
                self.update_status = UpdateStatus::Checking;
                return StateOutcome {
                    needs_redraw: true,
                    check_update: true,
                    ..Default::default()
                };
            }
            MenuAction::OpenAiProviders => {
                self.menu_page = MenuPage::AiProviders;
                self.menu_hover = None;
                self.active_slider = None;
                return StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                };
            }
            MenuAction::SelectAiProvider(idx) => {
                if let Some(preset) = AI_PROVIDERS.get(idx) {
                    self.config.ai.apply_provider_preset(preset.id);
                    self.menu_page = MenuPage::AiSettings;
                    self.menu_hover = None;
                    self.active_slider = None;
                    return StateOutcome {
                        needs_redraw: true,
                        save_config: true,
                        ..Default::default()
                    };
                }
                return StateOutcome::default();
            }
            MenuAction::OpenAiFormats => {
                self.menu_page = MenuPage::AiFormats;
                self.menu_hover = None;
                self.active_slider = None;
                return StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                };
            }
            MenuAction::SelectAiFormat(idx) => {
                if let Some(&fmt) = AI_FORMAT_OPTIONS.get(idx) {
                    self.config.ai.api_format = fmt.to_string();
                    self.config.clamp();
                    self.menu_page = MenuPage::AiSettings;
                    self.menu_hover = None;
                    self.active_slider = None;
                    return StateOutcome {
                        needs_redraw: true,
                        save_config: true,
                        ..Default::default()
                    };
                }
                return StateOutcome::default();
            }
            MenuAction::OpenAiModels => {
                self.menu_page = MenuPage::AiModels;
                self.menu_hover = None;
                self.active_slider = None;
                return StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                };
            }
            MenuAction::SelectAiModel(idx) => {
                if let Some(m) = self.config.ai.selectable_models().get(idx).cloned() {
                    self.config.ai.set_model(m);
                    self.menu_page = MenuPage::AiSettings;
                    self.menu_hover = None;
                    self.active_slider = None;
                    return StateOutcome {
                        needs_redraw: true,
                        save_config: true,
                        ..Default::default()
                    };
                }
                return StateOutcome::default();
            }
            MenuAction::PasteAiModelFromClipboard => {
                return StateOutcome {
                    paste_ai_model_clipboard: true,
                    ..Default::default()
                };
            }
            MenuAction::BackToQuickActions => {
                self.menu_page = MenuPage::QuickActions;
                self.menu_hover = None;
                self.active_slider = None;
                return StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                };
            }
            MenuAction::ResetConfig => {
                self.config = AppConfig::default();
                self.cancel_pending_ai();
                self.clamp_margins();
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::CycleLanguage => {
                self.config.language = self.lang().next().code().to_string();
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::ToggleAutoHideFullscreen => {
                self.config.auto_hide_fullscreen = !self.config.auto_hide_fullscreen;
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::ToggleMediaToast => {
                self.config.media_toast = !self.config.media_toast;
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::ToggleLateNightCare => {
                self.config.late_night_care = !self.config.late_night_care;
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::ToggleAnimations => {
                self.config.animations = !self.config.animations;
                if !self.config.animations {
                    self.bounce_started = None;
                    self.drag_tilt_rad = 0.0;
                }
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::ToggleAi => {
                self.config.ai.enabled = !self.config.ai.enabled;
                if !self.config.ai.enabled {
                    self.cancel_pending_ai();
                }
                let msg = msg_ai_toggled(
                    self.lang(),
                    self.config.ai.enabled,
                    self.config.ai.is_configured(),
                );
                let mood = if !self.config.ai.enabled {
                    Mood::Sleepy
                } else if self.config.ai.is_configured() {
                    Mood::Sparkle
                } else {
                    Mood::Think
                };
                let mut out = self.show_message(msg, mood, 5);
                out.save_config = true;
                return out;
            }
            MenuAction::CycleAiProvider => {
                self.config.ai.cycle_provider(true);
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::CycleAiProviderPrev => {
                self.config.ai.cycle_provider(false);
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::CycleAiFormat => {
                self.config.ai.cycle_api_format(true);
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::CycleAiFormatPrev => {
                self.config.ai.cycle_api_format(false);
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::CycleAiModel => {
                let changed = self.config.ai.cycle_model(true);
                return StateOutcome {
                    needs_redraw: changed,
                    save_config: changed,
                    ..Default::default()
                };
            }
            MenuAction::CycleAiModelPrev => {
                let changed = self.config.ai.cycle_model(false);
                return StateOutcome {
                    needs_redraw: changed,
                    save_config: changed,
                    ..Default::default()
                };
            }
            MenuAction::CycleAiMemoryTurns => {
                self.config.ai.cycle_memory_turns(true);
                self.compact_ambient_state();
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::CycleAiMemoryTurnsPrev => {
                self.config.ai.cycle_memory_turns(false);
                self.compact_ambient_state();
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::ClearAiMemory => {
                self.ai_history.clear();
                self.ai_summary.clear();
                self.ai_updated_at = 0;
                self.ai_session_id = generate_opencode_session_id();
                let mut out = self.show_message(msg_ai_memory_cleared(self.lang()), Mood::Sparkle, 4);
                out.clear_ai_memory = true;
                return out;
            }
            MenuAction::PasteAiFromClipboard => {
                return StateOutcome {
                    paste_ai_clipboard: true,
                    ..Default::default()
                };
            }
            MenuAction::OpenConfigFile => {
                return StateOutcome {
                    open_config_file: true,
                    ..Default::default()
                };
            }
            MenuAction::TestAiConnection => {
                let lang = self.lang();
                if !self.config.ai.is_configured() {
                    return self.show_message(msg_ai_not_configured_hint(lang), Mood::Think, 5);
                }
                self.cancel_pending_ai();
                let id = self.ai_seq;
                self.ai_in_flight_id = Some(id);
                let think_dur = (self.config.ai.timeout_ms / 1000 + 2).clamp(5, 60);
                let label = self.config.ai.provider_label(lang);
                let mut out =
                    self.show_message_inner(msg_ai_testing(lang, label), Mood::Think, think_dur, false);
                out.ai_request = Some(AiRequest {
                    id,
                    lang,
                    trigger: AiTrigger::ConnectionTest,
                    fallback_text: msg_ai_test_failed(lang),
                    fallback_mood: Mood::Sweat,
                    duration_secs: 6,
                    showed_thinking: true,
                    config: self.config.ai.clone(),
                    history: Vec::new(),
                    summary: String::new(),
                    session_id: generate_opencode_session_id(),
                });
                return out;
            }
            MenuAction::ToggleAiReactPoke => {
                self.config.ai.react_to_poke = !self.config.ai.react_to_poke;
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::ToggleAiReactMedia => {
                self.config.ai.react_to_media = !self.config.ai.react_to_media;
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::ToggleAiReactAlerts => {
                self.config.ai.react_to_alerts = !self.config.ai.react_to_alerts;
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::ToggleAiReactPomodoro => {
                self.config.ai.react_to_pomodoro = !self.config.ai.react_to_pomodoro;
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::ToggleAiReactLateNight => {
                self.config.ai.react_to_late_night = !self.config.ai.react_to_late_night;
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::ToggleRoast => {
                return StateOutcome {
                    needs_redraw: true,
                    toggle_roast: true,
                    ..Default::default()
                };
            }
            _ => {}
        }

        self.menu_open = false;
        self.menu_hover = None;
        self.active_slider = None;
        match action {
            MenuAction::EnterStealth => self.enter_stealth(),
            MenuAction::RandomPose => self.random_pose(),
            MenuAction::TogglePomodoro => self.toggle_pomodoro(None),
            MenuAction::ResetPos => self.reset_position(),
            MenuAction::Quit => StateOutcome {
                quit: true,
                ..Default::default()
            },
            _ => StateOutcome::default(),
        }
    }

    pub fn on_update_checked(&mut self, status: UpdateStatus) -> StateOutcome {
        self.update_status = status.clone();
        if self.stealth || self.is_hidden() {
            return StateOutcome {
                needs_redraw: self.menu_open,
                ..Default::default()
            };
        }
        let lang = self.lang();
        match status {
            UpdateStatus::UpToDate { latest } => {
                self.show_message(msg_update_up_to_date(lang, &latest), Mood::Sparkle, 5)
            }
            UpdateStatus::Available { latest, url } => self.show_message_with_action(
                msg_update_available(lang, &latest),
                Mood::Sparkle,
                10,
                true,
                Some(BubbleAction::OpenUrl(url)),
            ),
            UpdateStatus::Error(_) => self.show_message(msg_update_failed(lang), Mood::Sweat, 5),
            _ => StateOutcome {
                needs_redraw: true,
                ..Default::default()
            },
        }
    }

    pub fn on_media_state(&mut self, playing: bool, track: Option<TrackInfo>) -> StateOutcome {
        let track_changed = track.is_some()
            && track.as_ref().map(|t| &t.title) != self.track.as_ref().map(|t| &t.title);
        let state_changed = self.media_playing != playing;
        self.media_playing = playing;
        if playing {
            if track.is_some() {
                self.track = track;
            }
        } else {
            self.track = None;
        }

        if self.stealth || self.dragging {
            return StateOutcome::default();
        }

        if playing
            && track_changed
            && self.config.media_toast
            && !self.menu_open
            && !self.is_hidden()
        {
            if let Some(tr) = self.track.clone() {
                let recently_toasted = self.last_toasted_track.as_ref().is_some_and(|(t, at)| {
                    t == &tr.title && at.elapsed() < Duration::from_secs(45)
                });
                if !recently_toasted {
                    self.last_toasted_track = Some((tr.title.clone(), Instant::now()));
                    let fallback = msg_now_playing(self.lang(), &tr);
                    if self.config.ai.react_to_media {
                        if let Some(req) = self.try_build_ambient_ai(
                            AiTrigger::MediaChanged {
                                track: tr.format_short(),
                            },
                            fallback.clone(),
                            Mood::Music,
                            5,
                            false,
                        ) {
                            let mut mood_changed = false;
                            if state_changed && self.bubble.is_none() {
                                self.set_mood(Mood::Music);
                                mood_changed = true;
                            }
                            return StateOutcome {
                                needs_redraw: mood_changed,
                                ai_request: Some(req),
                                ..Default::default()
                            };
                        }
                    }
                    return self.show_message(fallback, Mood::Music, 4);
                }
            }
        }

        if state_changed && self.bubble.is_none() {
            self.set_mood(if playing { Mood::Music } else { Mood::Wink });
            return StateOutcome {
                needs_redraw: true,
                ..Default::default()
            };
        }
        StateOutcome::default()
    }

    pub fn on_fullscreen_changed(&mut self, fullscreen: bool) -> StateOutcome {
        if self.fullscreen_active == fullscreen {
            return StateOutcome::default();
        }
        self.fullscreen_active = fullscreen;
        if self.config.auto_hide_fullscreen {
            if fullscreen {
                self.menu_open = false;
                self.menu_hover = None;
                self.active_slider = None;
                self.ai_dialog_hover = None;
            }
            return StateOutcome {
                needs_redraw: true,
                ..Default::default()
            };
        }
        StateOutcome::default()
    }

    pub fn on_hw_updated(&mut self, hw: HwStatus) -> StateOutcome {
        self.hw_status = hw;
        if self.stealth || self.dragging || self.is_hidden() {
            return StateOutcome::default();
        }
        let now = Instant::now();
        let cooldown = Duration::from_secs(HW_ALERT_COOLDOWN_SEC);

        if let Some(gpu) = hw.gpu_temp {
            let ready = self
                .last_gpu_alert
                .is_none_or(|t| now.duration_since(t) >= cooldown);
            if gpu >= self.config.gpu_alert_temp && ready {
                self.last_gpu_alert = Some(now);
                let fallback = msg_gpu_hot(self.lang(), gpu);
                if self.config.ai.react_to_alerts {
                    if let Some(req) = self.try_build_ambient_ai(
                        AiTrigger::GpuHot { temp_c: gpu },
                        fallback.clone(),
                        Mood::Angry,
                        7,
                        false,
                    ) {
                        return StateOutcome {
                            ai_request: Some(req),
                            ..Default::default()
                        };
                    }
                }
                return self.show_message(fallback, Mood::Angry, 7);
            }
        }

        if let Some(ram) = hw.ram_pct {
            let ready = self
                .last_ram_alert
                .is_none_or(|t| now.duration_since(t) >= cooldown);
            if ram >= self.config.ram_alert_pct && ready {
                self.last_ram_alert = Some(now);
                let fallback = msg_ram_high(self.lang(), ram);
                if self.config.ai.react_to_alerts {
                    if let Some(req) = self.try_build_ambient_ai(
                        AiTrigger::RamHigh { ram_pct: ram },
                        fallback.clone(),
                        Mood::Sweat,
                        7,
                        false,
                    ) {
                        return StateOutcome {
                            ai_request: Some(req),
                            ..Default::default()
                        };
                    }
                }
                return self.show_message(fallback, Mood::Sweat, 7);
            }
        }

        StateOutcome::default()
    }

    pub fn check_timers_tick(&mut self) -> StateOutcome {
        let now = Instant::now();
        if let Some(end) = self.pomodoro_end {
            if now >= end {
                let mins = self.config.pomodoro_mins;
                self.pomodoro_end = None;
                if !self.stealth {
                    let done_moods = [Mood::Sparkle, Mood::Coffee, Mood::Love];
                    let mood = done_moods[fastrand::usize(..done_moods.len())];
                    let fallback = msg_pomo_done(self.lang()).to_string();
                    if self.config.ai.react_to_pomodoro {
                        if let Some(req) = self.try_build_ambient_ai(
                            AiTrigger::PomodoroDone { mins },
                            fallback.clone(),
                            mood,
                            8,
                            false,
                        ) {
                            return StateOutcome {
                                ai_request: Some(req),
                                ..Default::default()
                            };
                        }
                    }
                    return self.show_message(fallback, mood, 8);
                }
            }
        }

        if self.config.late_night_care
            && !self.stealth
            && !self.dragging
            && !self.is_hidden()
            && self.bubble.is_none()
        {
            let (hour, min) = local_hour_minute();
            let late_night = (hour == 0 && min >= 30) || (1..=4).contains(&hour);
            if late_night {
                let ready = self.last_late_night_alert.is_none_or(|t| {
                    now.duration_since(t) >= Duration::from_secs(LATE_NIGHT_COOLDOWN_SEC)
                });
                if ready {
                    self.last_late_night_alert = Some(now);
                    let night_mood = if fastrand::bool() {
                        Mood::Sleepy
                    } else {
                        Mood::Yawn
                    };
                    let fallback = msg_late_night(self.lang(), hour, min);
                    if self.config.ai.react_to_late_night {
                        if let Some(req) = self.try_build_ambient_ai(
                            AiTrigger::LateNight { hour, min },
                            fallback.clone(),
                            night_mood,
                            7,
                            false,
                        ) {
                            return StateOutcome {
                                ai_request: Some(req),
                                ..Default::default()
                            };
                        }
                    }
                    return self.show_message(fallback, night_mood, 7);
                }
            }
        }

        StateOutcome::default()
    }

    pub fn on_idle_tick(&mut self) -> StateOutcome {
        if self.stealth || self.dragging || self.bubble.is_some() || self.is_hidden() {
            return StateOutcome::default();
        }
        let now = Instant::now();
        if let Some(until) = self.manual_pose_until {
            if now < until {
                return StateOutcome::default();
            }
            self.manual_pose_until = None;
        }
        if self.media_playing {
            if self.current_mood != Mood::Music {
                self.set_mood(Mood::Music);
                return StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                };
            }
            return StateOutcome::default();
        }
        let idle_s = now.duration_since(self.last_interaction).as_secs();
        if idle_s >= self.config.idle_sleep_sec {
            if self.current_mood != Mood::Sleepy {
                self.set_mood(Mood::Sleepy);
                return StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                };
            }
        } else if idle_s >= 25 && fastrand::f64() < 0.45 {
            let next = AWAKE_IDLE_MOODS[fastrand::usize(..AWAKE_IDLE_MOODS.len())];
            if next != self.current_mood {
                self.set_mood(next);
                return StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                };
            }
        }
        StateOutcome::default()
    }

    pub fn on_bubble_timeout(&mut self) -> StateOutcome {
        if let Some(b) = &self.bubble {
            if Instant::now() + Duration::from_millis(30) >= b.expires_at {
                return self.hide_bubble();
            }
        }
        StateOutcome::default()
    }

    pub fn float_period(&self) -> f64 {
        if self.stealth {
            FLOAT_PERIOD_STEALTH
        } else if self.media_playing {
            FLOAT_PERIOD_MUSIC
        } else {
            FLOAT_PERIOD_NORMAL
        }
    }

    pub fn float_amp(&self) -> f64 {
        if self.stealth {
            FLOAT_AMP_STEALTH
        } else {
            FLOAT_AMP_NORMAL
        }
    }

    fn float_px_at(&self, phase: f64) -> i32 {
        if self.dragging || !self.config.animations {
            return 0;
        }
        let amp = self.float_amp();
        ((amp * 0.5) * (1.0 - (2.0 * std::f64::consts::PI * phase).cos())).round() as i32
    }

    pub fn current_float_px(&self) -> i32 {
        self.float_px_at(self.float_phase)
    }

    pub fn avatar_transform_params(&self) -> (f32, f32, f32) {
        if !self.config.animations || self.stealth {
            return (1.0, 1.0, 0.0);
        }

        let mut sx = 1.0f32;
        let mut sy = 1.0f32;
        if let Some(t0) = self.bounce_started {
            let t = Instant::now().duration_since(t0).as_secs_f32();
            if t < 0.28 {
                let env = (-t * 11.0).exp() * (t * 28.0).sin();
                sy = 1.0 + 0.075 * env;
                sx = 1.0 - 0.055 * env;
            }
        }

        let mut angle = self.drag_tilt_rad;
        if !self.dragging && self.media_playing && self.current_mood == Mood::Music {
            angle += (2.0 * std::f32::consts::PI * (self.float_phase as f32)).sin() * 0.045;
        }
        (sx, sy, angle)
    }

    pub fn bubble_alpha(&self) -> f32 {
        let Some(b) = &self.bubble else {
            return 0.0;
        };
        let now = Instant::now();
        if let Some(fade_out) = b.fading_out_at {
            let t = (now.duration_since(fade_out).as_millis() as f32 / BUBBLE_FADE_OUT_MS as f32)
                .clamp(0.0, 1.0);
            let inv = 1.0 - t;
            return inv * inv;
        }
        if !self.config.animations {
            return 1.0;
        }
        let t = (now.duration_since(b.shown_at).as_millis() as f32 / BUBBLE_FADE_IN_MS as f32)
            .clamp(0.0, 1.0);
        1.0 - (1.0 - t).powi(3)
    }

    pub fn advance_animation(&mut self) -> bool {
        let now = Instant::now();
        let dt = now.duration_since(self.last_float_tick).as_secs_f64().min(0.5);
        self.last_float_tick = now;

        let mut changed = false;

        // 1. Bubble fade-in / fade-out progression
        if let Some(b) = &self.bubble {
            if let Some(fade_out) = b.fading_out_at {
                if now.duration_since(fade_out).as_millis() >= BUBBLE_FADE_OUT_MS as u128 {
                    self.bubble = None;
                    changed = true;
                } else {
                    changed = true;
                }
            } else if self.config.animations
                && now.duration_since(b.shown_at).as_millis() <= BUBBLE_FADE_IN_MS as u128 + 20
            {
                changed = true;
            }
        }

        // 2. Bounce spring progression
        if let Some(t0) = self.bounce_started {
            if now.duration_since(t0).as_millis() <= 290 {
                changed = true;
            } else {
                self.bounce_started = None;
                changed = true;
            }
        }

        // 3. Drag tilt decay when released
        if !self.dragging && self.drag_tilt_rad.abs() > 0.002 {
            self.drag_tilt_rad *= 0.72;
            if self.drag_tilt_rad.abs() <= 0.002 {
                self.drag_tilt_rad = 0.0;
            }
            changed = true;
        }

        // 4. Float sine wave
        if !self.dragging && self.config.animations && !self.is_hidden() {
            let old_px = self.float_px_at(self.float_phase);
            self.float_phase = (self.float_phase + dt / self.float_period()) % 1.0;
            let new_px = self.float_px_at(self.float_phase);
            if new_px != old_px || (self.media_playing && self.current_mood == Mood::Music) {
                changed = true;
            }
        }

        changed
    }

    /// Computes optimal sleep until the next visible animation frame (~16ms during bursts,
    /// ~120-420ms during calm idle float) to keep idle CPU near zero.
    pub fn next_animation_delay(&self) -> Duration {
        if self.is_hidden() || self.dragging {
            return Duration::from_millis(250);
        }
        let now = Instant::now();
        if self.bounce_started.is_some() || self.drag_tilt_rad.abs() > 0.002 {
            return Duration::from_millis(16);
        }
        if let Some(b) = &self.bubble {
            if b.fading_out_at.is_some()
                || (self.config.animations
                    && now.duration_since(b.shown_at).as_millis() <= BUBBLE_FADE_IN_MS as u128 + 20)
            {
                return Duration::from_millis(16);
            }
        }
        if !self.config.animations {
            return Duration::from_millis(500);
        }
        if self.media_playing && !self.stealth && self.current_mood == Mood::Music {
            return Duration::from_millis(33);
        }

        let cur_px = self.float_px_at(self.float_phase);
        let period = self.float_period();
        for step in 2..=18 {
            let dt = (step as f64) * 0.025;
            let next_phase = (self.float_phase + dt / period) % 1.0;
            if self.float_px_at(next_phase) != cur_px {
                return Duration::from_millis((step * 25).clamp(40, 450));
            }
        }
        Duration::from_millis(450)
    }

    pub fn handle_ipc(&mut self, req: IpcRequest) -> (StateOutcome, Option<String>) {
        match req {
            IpcRequest::Quit => (
                StateOutcome {
                    quit: true,
                    ..Default::default()
                },
                None,
            ),
            IpcRequest::ResetPos => (self.reset_position(), None),
            IpcRequest::ReloadConfig => {
                self.config = crate::core::config::load_config();
                self.compact_ambient_state();
                self.clamp_margins();
                (
                    StateOutcome {
                        needs_redraw: true,
                        ..Default::default()
                    },
                    None,
                )
            }
            IpcRequest::ClearAiMemory => {
                self.ai_history.clear();
                self.ai_summary.clear();
                self.ai_updated_at = 0;
                self.ai_session_id = generate_opencode_session_id();
                (
                    StateOutcome {
                        clear_ai_memory: true,
                        needs_redraw: self.menu_open,
                        ..Default::default()
                    },
                    None,
                )
            }
            IpcRequest::SetScale(s) => {
                self.config.scale = s;
                self.config.clamp();
                self.clamp_margins();
                (
                    StateOutcome {
                        needs_redraw: true,
                        save_config: true,
                        ..Default::default()
                    },
                    None,
                )
            }
            IpcRequest::SetLanguage(lang_spec) => {
                self.config.language = i18n::Language::normalize_config_spec(&lang_spec);
                self.config.clamp();
                (
                    StateOutcome {
                        needs_redraw: true,
                        save_config: true,
                        ..Default::default()
                    },
                    None,
                )
            }
            IpcRequest::Pomodoro { action, mins } => {
                let out = match action.as_str() {
                    "stop" => {
                        self.pomodoro_end = None;
                        self.show_message(msg_pomo_stop(self.lang()), Mood::Wink, 4)
                    }
                    "start" => {
                        self.pomodoro_end = None;
                        self.toggle_pomodoro(mins)
                    }
                    _ => self.toggle_pomodoro(mins),
                };
                let rem = self.pomodoro_remaining_secs();
                let reply = serde_json::json!({
                    "ok": true,
                    "pomodoro_remaining_secs": rem,
                })
                .to_string();
                (out, Some(reply))
            }
            IpcRequest::Mood(m) => {
                if self.stealth {
                    return (StateOutcome::default(), None);
                }
                let now = Instant::now();
                self.last_interaction = now;
                self.cancel_pending_ai();
                self.manual_pose_until = Some(now + Duration::from_secs(MANUAL_POSE_GRACE_SEC));
                self.set_mood(m);
                (
                    StateOutcome {
                        needs_redraw: true,
                        ..Default::default()
                    },
                    None,
                )
            }
            IpcRequest::Say {
                text,
                mood,
                duration,
                err_ctx,
            } => {
                let out = if let Some(ctx) = err_ctx {
                    let show_hint = self.config.ai.is_configured()
                        && !self.ai_diagnose_hint_seen
                        && !self.stealth
                        && !self.is_hidden();
                    let display = if show_hint {
                        format!("{text}\n{}", msg_bubble_ask_ai_hint(self.lang()))
                    } else {
                        text
                    };
                    let mut out = self.show_message_with_action(
                        display,
                        mood,
                        duration.max(10),
                        true,
                        Some(BubbleAction::Diagnose(ctx)),
                    );
                    if show_hint {
                        self.ai_diagnose_hint_seen = true;
                        out.mark_ai_diagnose_hint_seen = true;
                    }
                    out
                } else {
                    self.show_message(text, mood, duration)
                };
                (out, None)
            }
            IpcRequest::Stealth(opt) => {
                let target = opt.unwrap_or(!self.stealth);
                let out = if target {
                    if self.stealth {
                        StateOutcome::default()
                    } else {
                        self.enter_stealth()
                    }
                } else if self.stealth {
                    self.exit_stealth()
                } else {
                    StateOutcome::default()
                };
                (out, None)
            }
            IpcRequest::Ping => (
                StateOutcome::default(),
                Some(r#"{"ok":true,"pong":true}"#.to_string()),
            ),
            IpcRequest::Status => {
                let status = StatusResponse {
                    running: true,
                    pid: std::process::id(),
                    uptime_secs: self.started_at.elapsed().as_secs(),
                    mood: self.current_mood.as_str().to_string(),
                    stealth: self.stealth,
                    media_playing: self.media_playing,
                    right: self.margin_right,
                    bottom: self.margin_bottom,
                    gpu_temp: self.hw_status.gpu_temp,
                    cpu_temp: self.hw_status.cpu_temp,
                    ram_pct: self.hw_status.ram_pct,
                    dgpu_asleep: self.hw_status.dgpu_asleep,
                    scale: self.config.scale,
                    normal_opacity: self.config.normal_opacity,
                    stealth_opacity: self.config.stealth_opacity,
                    track_title: self.track.as_ref().map(|t| t.format_short()),
                    pomodoro_remaining_secs: self.pomodoro_remaining_secs(),
                    daily_pokes: self.daily_pokes,
                    fullscreen_hidden: self.is_hidden(),
                    language: self.lang().code().to_string(),
                    ai_enabled: self.config.ai.enabled,
                    ai_ready: self.config.ai.is_ambient_ready(),
                };
                let json = serde_json::to_string(&status).unwrap_or_else(|_| "{}".to_string());
                (StateOutcome::default(), Some(json))
            }
        }
    }

    pub fn compute_layout(
        &self,
        bubble_size: Option<(i32, i32)>,
        menu_size: Option<(i32, i32)>,
        dialog_size: Option<(i32, i32)>,
    ) -> SurfaceLayout {
        const GAP: i32 = 6;
        const FLOAT_HEADROOM: i32 = 6;
        let av = self.avatar_size();
        let slot_w = av + TILT_PAD_X * 2;
        let slot_h = av + FLOAT_HEADROOM;

        let near_top = self.margin_bottom > (self.screen_h - av - 160);
        let near_left = self.margin_right > (self.screen_w - 300);

        // Visual avatar sits at (TILT_PAD_X, 0) inside the avatar slot at virtual (0, 0).
        let mut ax = 0;
        let mut ay = 0;

        let mut b_rect: Option<Rect> = None;
        if let Some((bw, bh)) = bubble_size {
            let bx = if near_left {
                ax + TILT_PAD_X
            } else {
                ax + TILT_PAD_X + av - bw
            };
            let by = if near_top {
                ay + slot_h + GAP
            } else {
                ay - GAP - bh
            };
            b_rect = Some(Rect::new(bx, by, bw, bh));
        }

        let mut m_rect: Option<Rect> = None;
        if let Some((mw, mh)) = menu_size {
            let left_space = self.screen_w - self.margin_right - av;
            let mx = if !near_left && left_space >= mw + GAP {
                ax + TILT_PAD_X - GAP - mw
            } else if self.margin_right >= mw + GAP {
                ax + TILT_PAD_X + av + GAP
            } else if near_left {
                ax + TILT_PAD_X
            } else {
                ax + TILT_PAD_X + av - mw
            };
            let my = if near_top { ay } else { ay + slot_h - mh };
            m_rect = Some(Rect::new(mx, my, mw, mh));
        }

        let mut d_rect: Option<Rect> = None;
        if let Some((dw, dh)) = dialog_size {
            let top_space = self.screen_h - self.margin_bottom - slot_h;
            let left_space = self.screen_w - self.margin_right - av;
            let (dx, dy) = if !near_top && top_space >= dh + GAP {
                let x = if near_left {
                    ax + TILT_PAD_X
                } else {
                    ax + TILT_PAD_X + av - dw
                };
                (x, ay - GAP - dh)
            } else if !near_left && left_space >= dw + GAP {
                (ax + TILT_PAD_X - GAP - dw, ay + slot_h - dh)
            } else if self.margin_right >= dw + GAP {
                (
                    ax + TILT_PAD_X + av + GAP,
                    if near_top { ay } else { ay + slot_h - dh },
                )
            } else {
                let x = if near_left {
                    ax + TILT_PAD_X
                } else {
                    ax + TILT_PAD_X + av - dw
                };
                let y = if near_top {
                    ay + slot_h + GAP
                } else {
                    ay - GAP - dh
                };
                (x, y)
            };
            d_rect = Some(Rect::new(dx, dy, dw, dh));
        }

        let mut min_x = ax;
        let mut min_y = ay;
        let mut max_x = ax + slot_w;
        let mut max_y = ay + slot_h;

        if let Some(r) = b_rect {
            min_x = min_x.min(r.x);
            min_y = min_y.min(r.y);
            max_x = max_x.max(r.x + r.w);
            max_y = max_y.max(r.y + r.h);
        }
        if let Some(r) = m_rect {
            min_x = min_x.min(r.x);
            min_y = min_y.min(r.y);
            max_x = max_x.max(r.x + r.w);
            max_y = max_y.max(r.y + r.h);
        }
        if let Some(r) = d_rect {
            min_x = min_x.min(r.x);
            min_y = min_y.min(r.y);
            max_x = max_x.max(r.x + r.w);
            max_y = max_y.max(r.y + r.h);
        }

        ax -= min_x;
        ay -= min_y;
        let avatar_rect = Rect::new(ax, ay, slot_w, slot_h);
        let avatar_visual_x = ax + TILT_PAD_X;
        let bubble_rect = b_rect.map(|r| Rect::new(r.x - min_x, r.y - min_y, r.w, r.h));
        let menu_rect = m_rect.map(|r| Rect::new(r.x - min_x, r.y - min_y, r.w, r.h));
        let dialog_rect = d_rect.map(|r| Rect::new(r.x - min_x, r.y - min_y, r.w, r.h));

        let bubble_tail_x_in_bubble = bubble_rect
            .map(|br| {
                let target_cx = avatar_visual_x + av / 2;
                (target_cx - br.x).clamp(24, (br.w - 24).max(24))
            })
            .unwrap_or(40);

        let surf_w = max_x - min_x;
        let surf_h = max_y - min_y;

        // Pin the visual avatar edge `(avatar_visual_x + av, ay + slot_h)` at `(margin_right, margin_bottom)`.
        let extra_right = surf_w - (avatar_visual_x + av);
        let extra_bottom = surf_h - (ay + slot_h);
        let eff_margin_right = (self.margin_right - extra_right).max(0);
        let eff_margin_bottom = (self.margin_bottom - extra_bottom).max(0);

        let mut input_rects = vec![Rect::new(avatar_visual_x, ay, av, slot_h)];
        if let Some(r) = bubble_rect {
            input_rects.push(r);
        }
        if let Some(r) = menu_rect {
            input_rects.push(r);
        }
        if let Some(r) = dialog_rect {
            input_rects.push(r);
        }

        SurfaceLayout {
            surf_w,
            surf_h,
            avatar_rect,
            avatar_visual_x,
            bubble_rect,
            bubble_above: !near_top,
            bubble_left_aligned: near_left,
            bubble_tail_x_in_bubble,
            menu_rect,
            dialog_rect,
            eff_margin_right,
            eff_margin_bottom,
            input_rects,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stealth_invariants_hold() {
        let mut pet = PetState::new(16, 12, false, AppConfig::default());
        pet.enter_stealth();
        assert!(pet.stealth);
        assert_eq!(pet.current_mood, Mood::Sleepy);
        assert!(pet.bubble.is_none());

        assert!(!pet.short_click().needs_redraw);
        assert!(pet.bubble.is_none());
        let (out, _) = pet.handle_ipc(IpcRequest::Say {
            text: "hi".into(),
            mood: Mood::Angry,
            duration: 5,
            err_ctx: None,
        });
        assert!(!out.needs_redraw);
        assert_eq!(pet.current_mood, Mood::Sleepy);

        pet.on_media_state(true, None);
        assert!(pet.media_playing);
        assert_eq!(pet.current_mood, Mood::Sleepy);

        pet.enter_drag();
        assert_eq!(pet.current_mood, Mood::Sleepy);
        pet.apply_drag_delta(-20, -30);
        let drag_out = pet.end_drag();
        assert!(drag_out.save_pos.is_some());
        assert!(pet.bubble.is_none());
        assert_eq!(pet.current_mood, Mood::Sleepy);

        let wake = pet.right_click();
        assert!(!pet.stealth);
        assert!(wake.needs_redraw);
        assert!(pet.bubble.is_some());
        pet.config.animations = false;
        pet.hide_bubble();
        assert_eq!(pet.current_mood, Mood::Music);
    }

    #[test]
    fn avatar_screen_position_stays_pinned_in_all_corners() {
        let mut pet = PetState::new(16, 12, false, AppConfig::default());
        pet.update_screen_bounds(1600, 1000);
        let av = pet.avatar_size();

        let corners = [(16, 12), (1400, 12), (16, 820), (1400, 820)];
        for (mr, mb) in corners {
            pet.margin_right = mr;
            pet.margin_bottom = mb;
            pet.clamp_margins();
            let expected_right = pet.margin_right;
            let expected_bottom = pet.margin_bottom;

            for (b, m, d) in [
                (None, None, None),
                (Some((240, 64)), None, None),
                (Some((240, 64)), Some((264, 320)), None),
                (None, Some((264, 320)), None),
                (None, None, Some((392, 260))),
            ] {
                let lay = pet.compute_layout(b, m, d);
                let avatar_screen_right =
                    lay.eff_margin_right + (lay.surf_w - (lay.avatar_visual_x + av));
                let avatar_screen_bottom =
                    lay.eff_margin_bottom + (lay.surf_h - (lay.avatar_rect.y + lay.avatar_rect.h));
                assert_eq!(avatar_screen_right, expected_right);
                assert_eq!(avatar_screen_bottom, expected_bottom);
            }
        }
    }

    #[test]
    fn poke_combo_and_pomodoro_and_fullscreen_preserve_state() {
        let mut pet = PetState::new(16, 12, false, AppConfig::default());
        for _ in 0..6 {
            pet.short_click();
        }
        assert_eq!(pet.poke_streak, 6);
        assert!(pet.bubble.is_some());

        pet.toggle_pomodoro(Some(25));
        assert!(pet.pomodoro_remaining_secs().is_some());
        pet.pomodoro_end = Some(Instant::now() - Duration::from_secs(1));
        let done = pet.check_timers_tick();
        assert!(done.needs_redraw);
        assert!(pet.pomodoro_end.is_none());

        pet.enter_stealth();
        pet.on_fullscreen_changed(true);
        assert!(pet.is_hidden());
        pet.on_fullscreen_changed(false);
        assert!(!pet.is_hidden());
        assert!(pet.stealth);
        assert_eq!(pet.current_mood, Mood::Sleepy);
    }

    #[test]
    fn dynamic_animation_delay_sleeps_longer_when_idle() {
        let mut pet = PetState::new(16, 12, false, AppConfig::default());
        pet.bounce_started = None;
        pet.bubble = None;
        let idle_delay = pet.next_animation_delay();
        assert!(idle_delay >= Duration::from_millis(40));

        pet.trigger_bounce();
        assert_eq!(pet.next_animation_delay(), Duration::from_millis(16));
    }

    #[test]
    fn mood_variant_seed_cycles_and_stealth_pins_zero() {
        let mut pet = PetState::new(16, 12, false, AppConfig::default());
        pet.set_mood(Mood::Sweat);
        let first = pet.mood_variant_seed;
        pet.set_mood(Mood::Sweat);
        let second = pet.mood_variant_seed;
        assert_ne!(first % 2, second % 2);

        pet.enter_stealth();
        assert_eq!(pet.current_mood, Mood::Sleepy);
        assert_eq!(pet.mood_variant_seed, 0);
    }

    #[test]
    fn ambient_ai_scheduling_cooldown_stale_drop_and_fallback() {
        use crate::core::ai::AiReply;

        let mut cfg = AppConfig::default();
        cfg.ai.enabled = true;
        cfg.ai.base_url = "http://127.0.0.1:11434/v1".to_string();
        cfg.ai.model = "qwen2.5:7b".to_string();
        cfg.ai.poke_chance = 1.0;
        cfg.ai.cooldown_sec = 45;

        let mut pet = PetState::new(16, 12, false, cfg);
        let click_out = pet.short_click();
        let req = click_out.ai_request.expect("expected AI request on poke");
        assert_eq!(pet.current_mood, Mood::Think);
        assert!(req.showed_thinking);

        // Stale result ID is ignored cleanly.
        let stale = pet.on_ai_result(AiResult {
            id: req.id + 99,
            reply: Ok(AiReply {
                mood: Mood::Love,
                bubble: "stale".to_string(),
                detail: None,
            }),
            fallback_text: "fb".to_string(),
            fallback_mood: Mood::Wink,
            duration_secs: 6,
            showed_thinking: true,
            is_test: false,
            is_diagnose_bubble: false,
            is_dialog_followup: false,
            user_prompt: "stale prompt".to_string(),
            session_id: String::new(),
        });
        assert!(!stale.needs_redraw);
        assert_eq!(pet.ai_in_flight_id, Some(req.id));

        // Valid error falls back to local quip without leaving "Thinking..." stuck.
        let fb_out = pet.on_ai_result(AiResult {
            id: req.id,
            reply: Err("timeout".to_string()),
            fallback_text: req.fallback_text.clone(),
            fallback_mood: req.fallback_mood,
            duration_secs: req.duration_secs,
            showed_thinking: true,
            is_test: false,
            is_diagnose_bubble: false,
            is_dialog_followup: false,
            user_prompt: "failed prompt".to_string(),
            session_id: String::new(),
        });
        assert!(fb_out.needs_redraw);
        assert!(pet.ai_in_flight_id.is_none());
        assert_eq!(pet.current_mood, req.fallback_mood);
        assert_eq!(
            pet.bubble.as_ref().map(|b| b.text.as_str()),
            Some(req.fallback_text.as_str())
        );
        assert_eq!(pet.ai_memory_used_turns(), 0);

        // Cooldown prevents spamming another GPU alert AI call right away; shows instant local alert.
        pet.hw_status.gpu_temp = Some(95);
        let hw_out = pet.on_hw_updated(pet.hw_status);
        assert!(hw_out.ai_request.is_none());
        assert!(hw_out.needs_redraw);
        assert_eq!(pet.current_mood, Mood::Angry);

        // Multi-turn memory records successful replies and sends history on next turn.
        pet.last_ai_call = None;
        let req2 = pet.short_click().ai_request.expect("expected second AI request");
        assert!(req2.history.is_empty());
        let ok_out = pet.on_ai_result(AiResult {
            id: req2.id,
            reply: Ok(AiReply {
                mood: Mood::Sparkle,
                bubble: "记住啦喵~".to_string(),
                detail: None,
            }),
            fallback_text: req2.fallback_text.clone(),
            fallback_mood: req2.fallback_mood,
            duration_secs: 6,
            showed_thinking: true,
            is_test: false,
            is_diagnose_bubble: false,
            is_dialog_followup: false,
            user_prompt: "first poke".to_string(),
            session_id: String::new(),
        });
        assert!(ok_out.save_ai_memory);
        assert_eq!(pet.ai_memory_used_turns(), 1);
        let first_sid = pet.ai_session_id.clone();

        pet.last_ai_call = None;
        let req3 = pet.short_click().ai_request.expect("expected third AI request");
        assert_eq!(req3.history.len(), 2);
        assert_eq!(req3.session_id, first_sid);

        let clear_out = pet.execute_menu_action(MenuAction::ClearAiMemory);
        assert!(clear_out.clear_ai_memory);
        assert_eq!(pet.ai_memory_used_turns(), 0);
        assert!(pet.ai_in_flight_id.is_none());

        // Reset cooldown to test stealth suppression.
        pet.last_ai_call = None;
        pet.enter_stealth();
        assert!(pet.short_click().ai_request.is_none());
    }

    #[test]
    fn ai_settings_page_clipboard_and_connection_test_work() {
        let mut pet = PetState::new(16, 12, false, AppConfig::default());
        pet.menu_open = true;
        pet.execute_menu_action(MenuAction::OpenAiSettings);
        assert_eq!(pet.menu_page, MenuPage::AiSettings);

        // Clipboard API key
        let k_out = pet.apply_clipboard_ai_text(Ok("sk-testkey123456".to_string()));
        assert!(k_out.save_config);
        assert_eq!(pet.config.ai.api_key, "sk-testkey123456");

        // Clipboard URL switches to custom & auto
        let u_out = pet.apply_clipboard_ai_text(Ok("https://my-proxy.example/v1/".to_string()));
        assert!(u_out.save_config);
        assert_eq!(pet.config.ai.provider, "custom");
        assert_eq!(pet.config.ai.api_format, "auto");
        assert_eq!(pet.config.ai.base_url, "https://my-proxy.example/v1");

        // Invalid multiline clipboard rejected
        let bad_out = pet.apply_clipboard_ai_text(Ok("line1\nline2".to_string()));
        assert!(!bad_out.save_config);
        assert_eq!(pet.config.ai.base_url, "https://my-proxy.example/v1");

        // Provider picker page selection (index 0 = opencode-go, 7 = deepseek)
        pet.execute_menu_action(MenuAction::OpenAiProviders);
        assert_eq!(pet.menu_page, MenuPage::AiProviders);
        let pick_out = pet.execute_menu_action(MenuAction::SelectAiProvider(0));
        assert!(pick_out.save_config);
        assert_eq!(pet.menu_page, MenuPage::AiSettings);
        assert_eq!(pet.config.ai.provider, "opencode-go");

        // Format picker page selection
        pet.execute_menu_action(MenuAction::OpenAiFormats);
        assert_eq!(pet.menu_page, MenuPage::AiFormats);
        let fmt_out = pet.execute_menu_action(MenuAction::SelectAiFormat(2));
        assert!(fmt_out.save_config);
        assert_eq!(pet.menu_page, MenuPage::AiSettings);
        assert_eq!(pet.config.ai.api_format, "openai-responses");

        // Model picker page selection + clipboard paste
        pet.execute_menu_action(MenuAction::OpenAiModels);
        assert_eq!(pet.menu_page, MenuPage::AiModels);
        let mdl_out = pet.execute_menu_action(MenuAction::SelectAiModel(1));
        assert!(mdl_out.save_config);
        assert_eq!(pet.menu_page, MenuPage::AiSettings);
        assert_eq!(pet.config.ai.model, "glm-5.3-flash");

        let bad_mdl = pet.apply_clipboard_ai_model(Ok("https://example.com".to_string()));
        assert!(!bad_mdl.save_config);
        assert_eq!(pet.config.ai.model, "glm-5.3-flash");
        let good_mdl = pet.apply_clipboard_ai_model(Ok("deepseek-v4-pro".to_string()));
        assert!(good_mdl.save_config);
        assert_eq!(pet.config.ai.model, "deepseek-v4-pro");

        // Cycling provider, format, model & sliders
        pet.execute_menu_action(MenuAction::SelectAiProvider(6));
        assert_eq!(pet.config.ai.provider, "openai");
        pet.execute_menu_action(MenuAction::CycleAiFormat);
        assert_eq!(pet.config.ai.api_format, "openai-responses");
        pet.execute_menu_action(MenuAction::CycleAiModel);
        assert_eq!(pet.config.ai.model, "gpt-4.1-mini");

        pet.apply_slider_value(SliderKind::AiPokeChance, 0.5);
        assert!((pet.config.ai.poke_chance - 0.5).abs() < 0.001);
        pet.apply_slider_value(SliderKind::AiCooldown, 0.5);
        assert!((150..=160).contains(&pet.config.ai.cooldown_sec));

        // Explicit test bypasses ai.enabled == false and cooldown
        assert!(!pet.config.ai.enabled);
        let test_out = pet.execute_menu_action(MenuAction::TestAiConnection);
        let test_req = test_out.ai_request.expect("expected ConnectionTest request");
        assert!(matches!(
            test_req.trigger,
            crate::core::ai::AiTrigger::ConnectionTest
        ));

        // Error surfaces detail on explicit test
        pet.on_ai_result(AiResult {
            id: test_req.id,
            reply: Err("HTTP 401: invalid key".to_string()),
            fallback_text: "fail".to_string(),
            fallback_mood: Mood::Sweat,
            duration_secs: 6,
            showed_thinking: true,
            is_test: true,
            is_diagnose_bubble: false,
            is_dialog_followup: false,
            user_prompt: "test".to_string(),
            session_id: String::new(),
        });
        assert!(
            pet.bubble
                .as_ref()
                .is_some_and(|b| b.text.contains("HTTP 401"))
        );
    }

    #[test]
    fn drag_drop_reactions_vary_without_immediate_repeat() {
        let mut pet = PetState::new(20, 20, false, AppConfig::default());
        let mut prev: Option<String> = None;
        let mut seen = std::collections::HashSet::new();
        for _ in 0..16 {
            pet.enter_drag();
            pet.end_drag();
            let cur = pet.bubble.as_ref().unwrap().text.clone();
            if let Some(p) = &prev {
                assert_ne!(p, &cur, "drag-drop reaction repeated back-to-back: {cur}");
            }
            seen.insert(cur.clone());
            prev = Some(cur);
        }
        assert!(seen.len() >= 4, "expected varied drag-drop reactions, got {seen:?}");
    }

    #[test]
    fn clicking_error_bubble_triggers_llm_diagnose_and_result_copies_fix() {
        use crate::core::ai::AiReply;

        let mut cfg = AppConfig {
            auto_hide_fullscreen: true,
            ..Default::default()
        };
        cfg.ai.enabled = false; // on-demand click still works even when ambient AI is off
        cfg.ai.base_url = "http://127.0.0.1:11434/v1".to_string();
        cfg.ai.model = "qwen2.5:7b".to_string();

        let err_ctx = || FailedCmdContext {
            cmd: "cargo test".to_string(),
            exit_code: 101,
            cwd: "/tmp/proj".to_string(),
            local_hint: Some("assertion failed".to_string()),
        };

        let mut pet = PetState::new(16, 12, false, cfg);
        let hint = msg_bubble_ask_ai_hint(pet.lang());

        // Hidden by fullscreen: must not consume the one-time onboarding hint
        pet.fullscreen_active = true;
        let (hidden_out, _) = pet.handle_ipc(IpcRequest::Say {
            text: "cargo test 翻车啦".to_string(),
            mood: Mood::Cry,
            duration: 7,
            err_ctx: Some(err_ctx()),
        });
        assert!(!pet.ai_diagnose_hint_seen);
        assert!(!hidden_out.mark_ai_diagnose_hint_seen);

        // First visible error bubble shows the one-time hint and persists seen state
        pet.fullscreen_active = false;
        let (say_out, _) = pet.handle_ipc(IpcRequest::Say {
            text: "cargo test 翻车啦".to_string(),
            mood: Mood::Cry,
            duration: 7,
            err_ctx: Some(err_ctx()),
        });
        assert!(say_out.needs_redraw);
        assert!(pet.bubble_is_actionable());
        assert!(pet.bubble.as_ref().unwrap().text.contains(hint));
        assert!(say_out.mark_ai_diagnose_hint_seen);
        assert!(pet.ai_diagnose_hint_seen);

        // Subsequent error bubbles stay clean without the hint, while remaining clickable
        let (say_out2, _) = pet.handle_ipc(IpcRequest::Say {
            text: "cargo test 翻车啦".to_string(),
            mood: Mood::Cry,
            duration: 7,
            err_ctx: Some(err_ctx()),
        });
        assert!(say_out2.needs_redraw);
        assert!(!say_out2.mark_ai_diagnose_hint_seen);
        assert!(pet.bubble_is_actionable());
        assert_eq!(pet.bubble.as_ref().unwrap().text, "cargo test 翻车啦");
        assert!(!pet.bubble.as_ref().unwrap().text.contains(hint));

        let click_out = pet.on_bubble_click();
        let req = click_out.ai_request.expect("expected DiagnoseBubble AI request");
        assert!(matches!(req.trigger, AiTrigger::DiagnoseBubble { .. }));
        assert_eq!(pet.current_mood, Mood::Think);

        let done_out = pet.on_ai_result(AiResult {
            id: req.id,
            reply: Ok(AiReply {
                mood: Mood::Sparkle,
                bubble: "断言挂了，喵~".to_string(),
                detail: Some("Run `cargo test -- --nocapture` to inspect.".to_string()),
            }),
            fallback_text: "fail".to_string(),
            fallback_mood: Mood::Sweat,
            duration_secs: 12,
            showed_thinking: true,
            is_test: false,
            is_diagnose_bubble: true,
            is_dialog_followup: false,
            user_prompt: "diag".to_string(),
            session_id: "ses_diag_1".to_string(),
        });
        assert!(done_out.needs_redraw);
        assert!(done_out.cancel_bubble_timer);
        assert!(pet.bubble.is_none());
        let dlg = pet.ai_dialog.as_ref().expect("expected AI diagnosis dialog");
        assert_eq!(dlg.detail, "Run `cargo test -- --nocapture` to inspect.");
        assert_eq!(dlg.summary, "断言挂了，喵~");
        assert!(!dlg.copied);

        // Scroll clamps properly
        if let Some(d) = pet.ai_dialog.as_mut() {
            d.max_scroll_y = 80;
        }
        assert!(pet.scroll_ai_dialog(50));
        assert_eq!(pet.ai_dialog.as_ref().unwrap().scroll_y, 50);
        assert!(pet.scroll_ai_dialog(999));
        assert_eq!(pet.ai_dialog.as_ref().unwrap().scroll_y, 80);
        assert!(pet.scroll_ai_dialog(-999));
        assert_eq!(pet.ai_dialog.as_ref().unwrap().scroll_y, 0);
        assert!(!pet.scroll_ai_dialog(-10));

        // Copy keeps dialog open and marks copied = true
        let copy_out = pet.execute_ai_dialog_action(AiDialogAction::Copy);
        assert_eq!(
            copy_out.copy_to_clipboard.as_deref(),
            Some("Run `cargo test -- --nocapture` to inspect.")
        );
        assert!(pet.ai_dialog.as_ref().unwrap().copied);

        // Dragging pet moves dialog along instead of closing it
        pet.enter_drag();
        assert!(pet.ai_dialog.is_some());
        pet.apply_drag_delta(-30, -20);
        let end_drag_out = pet.end_drag();
        assert!(end_drag_out.needs_redraw);
        assert!(pet.ai_dialog.is_some());
        assert!(pet.bubble.is_none());

        // Right-click menu keeps dialog alive (hidden only while menu is open)
        pet.right_click();
        assert!(pet.menu_open);
        assert!(pet.ai_dialog.is_some());
        pet.dismiss_menu();
        assert!(!pet.menu_open);
        assert!(pet.ai_dialog.is_some());

        // Follow-up drawer & multi-turn actions
        pet.execute_ai_dialog_action(AiDialogAction::ToggleFollowUp);
        assert!(pet.ai_dialog.as_ref().unwrap().follow_up_open);

        let cli_out = pet.execute_ai_dialog_action(AiDialogAction::CopyTerminalAsk);
        assert_eq!(cli_out.copy_to_clipboard.as_deref(), Some("hakimi-pet ask "));
        assert!(pet.ai_dialog.as_ref().unwrap().cmd_copied);
        assert!(pet.ai_dialog.as_ref().unwrap().status_hint.is_some());

        let clip_req = pet.execute_ai_dialog_action(AiDialogAction::FollowUpClipboard);
        assert!(clip_req.follow_up_ai_clipboard);
        let empty_out = pet.apply_clipboard_ai_followup(Ok("   ".to_string()));
        assert!(empty_out.needs_redraw);
        assert!(!pet.ai_dialog.as_ref().unwrap().loading);
        assert!(pet.ai_dialog.as_ref().unwrap().status_hint.is_some());

        let exp_out = pet.execute_ai_dialog_action(AiDialogAction::FollowUpExplain);
        let fu_req = exp_out.ai_request.expect("expected follow-up request");
        assert!(matches!(fu_req.trigger, AiTrigger::DiagnoseFollowUp { .. }));
        assert!(pet.ai_dialog.as_ref().unwrap().loading);

        // Error preserves existing turns and surfaces hint
        let err_out = pet.on_ai_result(AiResult {
            id: fu_req.id,
            reply: Err("rate limited".to_string()),
            fallback_text: "fail".to_string(),
            fallback_mood: Mood::Sweat,
            duration_secs: 12,
            showed_thinking: true,
            is_test: false,
            is_diagnose_bubble: true,
            is_dialog_followup: true,
            user_prompt: "explain".to_string(),
            session_id: "ses_diag_1".to_string(),
        });
        assert!(err_out.needs_redraw);
        assert!(!pet.ai_dialog.as_ref().unwrap().loading);
        assert_eq!(pet.ai_dialog.as_ref().unwrap().turns.len(), 1);
        assert!(pet.ai_dialog.as_ref().unwrap().status_hint.is_some());

        // Successful clipboard follow-up appends Turn 2 and scrolls to bottom
        let clip_fu = pet.apply_clipboard_ai_followup(Ok("error[E0382]: use of moved value".to_string()));
        let fu_req2 = clip_fu.ai_request.expect("expected clipboard follow-up request");
        let ok_fu = pet.on_ai_result(AiResult {
            id: fu_req2.id,
            reply: Ok(AiReply {
                mood: Mood::Peace,
                bubble: "所有权移动啦".to_string(),
                detail: Some("## 原因\n- 值已被 move，改用借用 `&` 或 `.clone()`。".to_string()),
            }),
            fallback_text: "fail".to_string(),
            fallback_mood: Mood::Sweat,
            duration_secs: 12,
            showed_thinking: true,
            is_test: false,
            is_diagnose_bubble: true,
            is_dialog_followup: true,
            user_prompt: "clip".to_string(),
            session_id: "ses_diag_1".to_string(),
        });
        assert!(ok_fu.needs_redraw);
        let dlg2 = pet.ai_dialog.as_ref().unwrap();
        assert_eq!(dlg2.turns.len(), 2);
        assert_eq!(dlg2.dialog_session_id, "ses_diag_1");
        assert_eq!(dlg2.dialog_history.len(), 4);
        assert!(dlg2.turns[1].user_label.as_deref().unwrap().contains("E0382"));
        assert!(dlg2.scroll_y > 0);

        // Follow-up still carries dedicated dialog_history even when global memory_turns == 0
        pet.config.ai.memory_turns = 0;
        let fu_zero = pet
            .execute_ai_dialog_action(AiDialogAction::FollowUpAlternative)
            .ai_request
            .expect("expected follow-up request with memory_turns=0");
        assert_eq!(fu_zero.history.len(), 4);
        assert_eq!(fu_zero.session_id, "ses_diag_1");

        // Close dismisses dialog
        let close_out = pet.execute_ai_dialog_action(AiDialogAction::Close);
        assert!(close_out.needs_redraw);
        assert!(pet.ai_dialog.is_none());

        // Stealth still clears dialog cleanly
        pet.ai_dialog = Some(AiDialogState {
            title: "t".to_string(),
            summary: "s".to_string(),
            detail: "d".to_string(),
            turns: vec![AiDialogTurn {
                user_label: None,
                detail: "d".to_string(),
            }],
            copy_text: "d".to_string(),
            copied: false,
            cmd_copied: false,
            follow_up_open: false,
            loading: false,
            status_hint: None,
            pending_user_label: None,
            dialog_session_id: String::new(),
            dialog_history: Vec::new(),
            scroll_y: 0,
            max_scroll_y: 0,
        });
        pet.enter_stealth();
        assert!(pet.ai_dialog.is_none());
    }

    #[test]
    fn media_playing_pokes_use_media_quips_without_repeats() {
        let mut pet = PetState::new(16, 12, false, AppConfig::default());
        pet.media_playing = true;
        pet.track = Some(TrackInfo {
            title: "Night Sky".to_string(),
            artist: Some("Kaito".to_string()),
        });
        let mut prev: Option<String> = None;
        for _ in 0..8 {
            pet.short_click();
            let txt = pet.bubble.as_ref().unwrap().text.clone();
            if let Some(ref p) = prev {
                assert_ne!(&txt, p);
            }
            prev = Some(txt);
        }
    }

    #[test]
    fn poke_streak_varies_moods_and_never_repeats_consecutive_quips() {
        use std::collections::HashSet;
        let mut pet = PetState::new(16, 12, false, AppConfig::default());
        let mut moods = HashSet::new();
        let mut prev_text: Option<String> = None;
        for i in 1..=25 {
            pet.short_click();
            assert_eq!(pet.poke_streak, i);
            let txt = pet.bubble.as_ref().unwrap().text.clone();
            if let Some(ref p) = prev_text {
                assert_ne!(&txt, p, "repeated consecutive quip at streak {i}: {txt}");
            }
            prev_text = Some(txt);
            moods.insert(pet.current_mood);
        }
        assert!(moods.len() >= 4, "expected varied moods across 25 pokes, got {moods:?}");
    }

    #[test]
    fn media_toast_suppresses_duplicate_track_within_45s() {
        let mut pet = PetState::new(16, 12, false, AppConfig::default());
        let tr = TrackInfo {
            title: "Test Song".to_string(),
            artist: Some("Artist".to_string()),
        };
        let out1 = pet.on_media_state(true, Some(tr.clone()));
        assert!(out1.needs_redraw);
        assert!(pet.bubble.is_some());
        assert_eq!(pet.current_mood, Mood::Music);

        // Pause and resume same song quickly: mood returns to Music, toast suppressed
        pet.bubble = None;
        let _ = pet.on_media_state(false, None);
        assert_eq!(pet.current_mood, Mood::Wink);
        let out2 = pet.on_media_state(true, Some(tr));
        assert!(out2.needs_redraw);
        assert_eq!(pet.current_mood, Mood::Music);
        assert!(pet.bubble.is_none(), "expected duplicate toast suppressed");
    }

    #[test]
    fn about_page_and_update_flow_work() {
        let mut pet = PetState::new(16, 12, false, AppConfig::default());
        pet.menu_open = true;
        pet.execute_menu_action(MenuAction::OpenAbout);
        assert_eq!(pet.menu_page, MenuPage::About);

        let chk = pet.execute_menu_action(MenuAction::CheckUpdate);
        assert!(chk.check_update);
        assert_eq!(pet.update_status, UpdateStatus::Checking);
        // Duplicate check while already checking is ignored
        assert!(!pet.execute_menu_action(MenuAction::CheckUpdate).check_update);

        let avail = UpdateStatus::Available {
            latest: "v9.9.9".to_string(),
            url: "https://github.com/DDG667/hakimi-pet/releases/tag/v9.9.9".to_string(),
        };
        let upd_out = pet.on_update_checked(avail.clone());
        assert!(upd_out.needs_redraw);
        assert_eq!(pet.update_status, avail);
        assert!(pet.bubble_is_actionable());

        let click_out = pet.on_bubble_click();
        assert_eq!(
            click_out.open_url.as_deref(),
            Some("https://github.com/DDG667/hakimi-pet/releases/tag/v9.9.9")
        );

        let repo_out = pet.execute_menu_action(MenuAction::OpenRepoUrl);
        assert_eq!(repo_out.open_url.as_deref(), Some(APP_REPO_URL));
    }
}
