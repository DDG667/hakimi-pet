mod actions;
mod ai_flow;
mod ipc_layout;
mod runtime;
#[cfg(test)]
mod tests;

use crate::core::ai::{generate_opencode_session_id, AiRequest, AiTrigger, ChatMessage};
use crate::core::config::AppConfig;
use crate::core::i18n::{
    msg_ai_diagnosing, msg_ai_not_configured_hint, msg_ai_test_failed, Language,
};
use crate::core::ipc::FailedCmdContext;
use crate::core::mood::{BubbleStyle, Mood};
use crate::core::status::{HwStatus, TrackInfo};
use crate::core::update::UpdateStatus;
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
    HwSettings,
    AiSettings,
    AiProviders,
    AiFormats,
    AiModels,
    AiMemory,
    Packs,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SliderKind {
    Scale,
    NormalOpacity,
    StealthOpacity,
    GpuAlertTemp,
    RamAlertPct,
    HwPollSec,
    HwAlertCooldown,
    AiPokeChance,
    AiCooldown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    EnterStealth,
    RandomPose,
    TogglePomodoro,
    OpenSettings,
    OpenHwSettings,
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
    ResetHwConfig,
    CycleLanguage,
    ToggleAutoHideFullscreen,
    ToggleMediaToast,
    ToggleLateNightCare,
    ToggleAnimations,
    ToggleAutostart,
    ToggleHwMonitor,
    ToggleHwGpuAlert,
    ToggleHwRamAlert,
    ToggleAi,
    CycleAiProvider,
    CycleAiProviderPrev,
    CycleAiFormat,
    CycleAiFormatPrev,
    CycleAiModel,
    CycleAiModelPrev,
    OpenAiMemory,
    SelectAiMemoryTurns(Option<usize>),
    SelectAiMemoryContext(usize),
    SelectAiMemorySummary(usize),
    SelectAiMemoryCompactRatio(u8),
    CycleAiMemoryTurns,
    CycleAiMemoryTurnsPrev,
    ClearAiMemory,
    CancelClearAiMemory,
    PasteAiFromClipboard,
    OpenConfigFile,
    TestAiConnection,
    ToggleAiReactPoke,
    ToggleAiReactMedia,
    ToggleAiReactAlerts,
    ToggleAiReactPomodoro,
    ToggleAiReactLateNight,
    OpenAbout,
    OpenPacks,
    SelectPack(usize),
    ReloadPacks,
    ImportPackZip,
    ClearPackMemory,
    CancelClearPackMemory,
    OpenRepoUrl,
    OpenReleaseUrl,
    CheckUpdate,
    InstallUpdate,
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
    pub dialog_summary: String,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiMemoryClearScope {
    Ambient,
    Chat,
    All,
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
    pub refresh_autostart: bool,
    pub set_autostart: Option<bool>,
    pub ai_request: Option<AiRequest>,
    pub save_ai_memory: bool,
    pub reload_ai_memory: bool,
    pub reload_pack: bool,
    pub import_pack_zip: bool,
    pub clear_ai_memory: Option<AiMemoryClearScope>,
    pub mark_ai_diagnose_hint_seen: bool,
    pub paste_ai_clipboard: bool,
    pub paste_ai_model_clipboard: bool,
    pub follow_up_ai_clipboard: bool,
    pub open_config_file: bool,
    pub copy_to_clipboard: Option<String>,
    pub check_update: bool,
    pub install_update: bool,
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
    pub confirm_clear_memory: bool,
    pub confirm_clear_pack_memory: bool,
    pub discovered_packs: Vec<crate::core::packs::PackSummary>,
    pub pack_status_hint: Option<String>,
    pub roast_disabled: bool,
    pub autostart_enabled: bool,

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
    pub pomodoro_total_mins: u64,
    pub pomodoro_pending_done_mins: Option<u64>,

    pub poke_streak: u32,
    pub last_poke: Option<Instant>,
    pub daily_pokes: u32,
    pub daily_pokes_day: u32,

    pub hw_status: HwStatus,
    pub float_phase: f64,
    pub last_float_tick: Instant,
    pub bounce_started: Option<Instant>,
    pub drag_tilt_rad: f32,

    pub ai_seq: u64,
    pub ai_in_flight_id: Option<u64>,
    pub ai_in_flight_thinking: bool,
    pub ai_result_during_drag: Option<Mood>,
    pub last_ai_call: Option<Instant>,
    pub ai_history: Vec<ChatMessage>,
    pub ai_summary: String,
    pub ai_updated_at: u64,
    pub ai_ambient_gen: u64,
    pub ai_session_id: String,
    pub ai_diagnose_hint_seen: bool,
    pub ai_dialog: Option<AiDialogState>,
    pub ai_dialog_hover: Option<usize>,
    pub last_drag_quip: Option<String>,
    pub last_poke_quip: Option<String>,
    pub last_toasted_track: Option<((String, Option<String>), Instant)>,
    pub update_status: UpdateStatus,
}

impl PetState {
    pub fn new(
        margin_right: i32,
        margin_bottom: i32,
        roast_disabled: bool,
        config: AppConfig,
    ) -> Self {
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
            confirm_clear_memory: false,
            confirm_clear_pack_memory: false,
            discovered_packs: Vec::new(),
            pack_status_hint: None,
            roast_disabled,
            autostart_enabled: false,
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
            pomodoro_total_mins: 25,
            pomodoro_pending_done_mins: None,
            poke_streak: 0,
            last_poke: None,
            daily_pokes: 0,
            daily_pokes_day: crate::core::config::local_date_key(),
            hw_status: HwStatus::default(),
            float_phase: 0.0,
            last_float_tick: now,
            bounce_started: None,
            drag_tilt_rad: 0.0,
            ai_seq: 0,
            ai_in_flight_id: None,
            ai_in_flight_thinking: false,
            ai_result_during_drag: None,
            last_ai_call: None,
            ai_history: Vec::new(),
            ai_summary: String::new(),
            ai_updated_at: 0,
            ai_ambient_gen: 0,
            ai_session_id: generate_opencode_session_id(),
            ai_diagnose_hint_seen: false,
            ai_dialog: None,
            ai_dialog_hover: None,
            last_drag_quip: None,
            last_poke_quip: None,
            last_toasted_track: None,
            update_status: UpdateStatus::Idle,
        };
        state.margin_right = state.margin_right.max(0);
        state.margin_bottom = state.margin_bottom.max(0);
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

    pub fn is_ai_thinking(&self) -> bool {
        (self.ai_in_flight_id.is_some() && self.ai_in_flight_thinking)
            || self.ai_dialog.as_ref().is_some_and(|dlg| dlg.loading)
    }

    pub const fn select_sprite_mood(
        stealth: bool,
        is_dragging: bool,
        is_thinking: bool,
        current_mood: Mood,
    ) -> Mood {
        if stealth {
            return Mood::Sleepy;
        }
        match (is_dragging, is_thinking) {
            (true, true) => Mood::ThinkingDrag,
            (false, true) => Mood::Think,
            (true, false) => Mood::Drag,
            (false, false) => current_mood,
        }
    }

    pub fn effective_sprite_mood(&self) -> Mood {
        Self::select_sprite_mood(
            self.stealth,
            self.dragging,
            self.is_ai_thinking(),
            self.current_mood,
        )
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
        if self.stealth
            || self
                .bubble
                .as_ref()
                .is_none_or(|b| b.fading_out_at.is_some())
        {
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
                    let mut out =
                        self.show_message(msg_ai_not_configured_hint(lang), Mood::Think, 5);
                    out.mark_ai_diagnose_hint_seen = mark_seen;
                    return out;
                }
                self.cancel_pending_ai();
                let id = self.ai_seq;
                self.ai_in_flight_id = Some(id);
                self.ai_in_flight_thinking = true;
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
                    memory_gen: 0,
                });
                out
            }
        }
    }

    pub(super) fn show_message_inner(
        &mut self,
        text: impl Into<String>,
        mood: Mood,
        duration_secs: u64,
        cancel_ai: bool,
    ) -> StateOutcome {
        self.show_message_with_action(text, mood, duration_secs, cancel_ai, None)
    }

    pub(super) fn show_message_with_action(
        &mut self,
        text: impl Into<String>,
        mood: Mood,
        duration_secs: u64,
        cancel_ai: bool,
        action: Option<BubbleAction>,
    ) -> StateOutcome {
        let mut out = StateOutcome::default();
        if self.stealth || self.is_hidden() {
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
}
