use crate::core::config::{
    AppConfig, BUBBLE_FADE_IN_MS, BUBBLE_FADE_OUT_MS, DEFAULT_MARGIN_BOTTOM, DEFAULT_MARGIN_RIGHT,
    FLOAT_AMP_NORMAL, FLOAT_AMP_STEALTH, FLOAT_PERIOD_MUSIC, FLOAT_PERIOD_NORMAL,
    FLOAT_PERIOD_STEALTH, HW_ALERT_COOLDOWN_SEC, LATE_NIGHT_COOLDOWN_SEC, MANUAL_POSE_GRACE_SEC,
    TILT_PAD_X, local_hour_minute,
};
use crate::core::i18n::{
    self, Language, msg_drag_drop, msg_gpu_hot, msg_late_night, msg_now_playing, msg_pomo_cancel,
    msg_pomo_done, msg_pomo_start, msg_pomo_stop, msg_ram_high, msg_reset_pos, msg_wake,
};
use crate::core::ipc::{IpcRequest, StatusResponse};
use crate::core::mood::{AWAKE_IDLE_MOODS, ALL_MOODS, BubbleStyle, Mood};
use crate::core::quips::pick_short_click_quip;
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SliderKind {
    Scale,
    NormalOpacity,
    StealthOpacity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    EnterStealth,
    RandomPose,
    TogglePomodoro,
    OpenSettings,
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
}

#[derive(Debug, Clone)]
pub struct BubbleState {
    pub text: String,
    pub style: BubbleStyle,
    pub shown_at: Instant,
    pub expires_at: Instant,
    pub fading_out_at: Option<Instant>,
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
        let mut out = StateOutcome::default();
        if self.stealth {
            return out;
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
        });
        out.needs_redraw = true;
        out.bubble_timeout = Some(dur);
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
        self.menu_open = false;
        self.menu_hover = None;
        self.active_slider = None;
        self.bubble = None;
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
        } else {
            self.last_interaction = Instant::now();
            let msg_out = self.show_message(msg_drag_drop(self.lang()), Mood::Peace, 4);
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
            if now.duration_since(prev) <= Duration::from_secs(4) {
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
            self.track.as_ref(),
        );
        self.show_message(msg, mood, 6)
    }

    pub fn right_click(&mut self) -> StateOutcome {
        if self.stealth {
            self.exit_stealth()
        } else {
            self.menu_open = !self.menu_open;
            if self.menu_open {
                self.menu_page = MenuPage::QuickActions;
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
        self.menu_open = false;
        self.menu_hover = None;
        self.active_slider = None;
        self.bubble = None;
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
                return StateOutcome {
                    needs_redraw: true,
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

        if playing && track_changed && self.config.media_toast && !self.menu_open {
            if let Some(tr) = self.track.clone() {
                return self.show_message(msg_now_playing(self.lang(), &tr), Mood::Music, 4);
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
                return self.show_message(msg_gpu_hot(self.lang(), gpu), Mood::Angry, 7);
            }
        }

        if let Some(ram) = hw.ram_pct {
            let ready = self
                .last_ram_alert
                .is_none_or(|t| now.duration_since(t) >= cooldown);
            if ram >= self.config.ram_alert_pct && ready {
                self.last_ram_alert = Some(now);
                return self.show_message(msg_ram_high(self.lang(), ram), Mood::Sweat, 7);
            }
        }

        StateOutcome::default()
    }

    pub fn check_timers_tick(&mut self) -> StateOutcome {
        let now = Instant::now();
        if let Some(end) = self.pomodoro_end {
            if now >= end {
                self.pomodoro_end = None;
                if !self.stealth {
                    let done_moods = [Mood::Sparkle, Mood::Coffee, Mood::Love];
                    let mood = done_moods[fastrand::usize(..done_moods.len())];
                    return self.show_message(msg_pomo_done(self.lang()), mood, 8);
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
                    return self.show_message(
                        msg_late_night(self.lang(), hour, min),
                        night_mood,
                        7,
                    );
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
                self.clamp_margins();
                (
                    StateOutcome {
                        needs_redraw: true,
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
            } => (self.show_message(text, mood, duration), None),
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

        ax -= min_x;
        ay -= min_y;
        let avatar_rect = Rect::new(ax, ay, slot_w, slot_h);
        let avatar_visual_x = ax + TILT_PAD_X;
        let bubble_rect = b_rect.map(|r| Rect::new(r.x - min_x, r.y - min_y, r.w, r.h));
        let menu_rect = m_rect.map(|r| Rect::new(r.x - min_x, r.y - min_y, r.w, r.h));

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

            for (b, m) in [
                (None, None),
                (Some((240, 64)), None),
                (Some((240, 64)), Some((264, 320))),
                (None, Some((264, 320))),
            ] {
                let lay = pet.compute_layout(b, m);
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
        assert_eq!(pet.current_mood, Mood::Angry);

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
}
