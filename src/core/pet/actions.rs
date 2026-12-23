use super::{
    AiMemoryClearScope, BubbleAction, MenuAction, MenuPage, PetState, SliderKind, StateOutcome,
};
use crate::core::ai::{generate_opencode_session_id, AiRequest, AiTrigger};
use crate::core::config::{
    AppConfig, AI_FORMAT_OPTIONS, AI_PROVIDERS, DEFAULT_MARGIN_BOTTOM, DEFAULT_MARGIN_RIGHT,
    MANUAL_POSE_GRACE_SEC,
};
use crate::core::i18n::{
    format_hw_summary, msg_ai_memory_cleared, msg_ai_not_configured_hint, msg_ai_test_failed,
    msg_ai_testing, msg_ai_thinking, msg_ai_toggled, msg_autostart_failed, msg_pomo_cancel,
    msg_pomo_start, msg_reset_pos, msg_update_available, msg_update_failed, msg_update_up_to_date,
    msg_wake, pick_drag_drop_reaction,
};
use crate::core::mood::{Mood, ALL_MOODS};
use crate::core::quips::pick_short_click_quip;
use crate::core::update::{UpdateStatus, APP_RELEASES_URL, APP_REPO_URL};
use std::time::{Duration, Instant};

impl PetState {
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
        let manual_active = self.manual_pose_until.is_some_and(|u| Instant::now() < u);
        if !manual_active || self.stealth {
            let resting = self.resting_mood();
            if self.current_mood != resting {
                self.set_mood(resting);
                out.needs_redraw = true;
            }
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

    pub const fn can_enter_long_press_drag(
        left_pressed: bool,
        dragging: bool,
        hidden: bool,
    ) -> bool {
        left_pressed && !dragging && !hidden
    }

    pub fn can_start_motion_drag(
        left_pressed: bool,
        dragging: bool,
        hidden: bool,
        dist_px: f64,
        threshold_px: f64,
    ) -> bool {
        left_pressed && !dragging && !hidden && dist_px > threshold_px
    }

    pub fn enter_drag(&mut self) -> StateOutcome {
        let mut out = StateOutcome::default();
        if self.dragging {
            return out;
        }
        self.dragging = true;
        self.ai_result_during_drag = None;
        self.menu_open = false;
        self.menu_hover = None;
        self.active_slider = None;
        self.confirm_clear_memory = false;
        self.ai_dialog_hover = None;
        self.drag_tilt_rad = 0.0;
        if self.stealth {
            self.bubble = None;
            out.cancel_bubble_timer = true;
            self.set_mood(Mood::Sleepy);
        } else if self.is_ai_thinking() {
            // Keep active AI request, thinking bubble, and bubble timer alive during drag.
        } else {
            self.bubble = None;
            out.cancel_bubble_timer = true;
            self.set_mood(Mood::Drag);
        }
        out.needs_redraw = true;
        out
    }

    #[cfg_attr(target_os = "windows", allow(dead_code))]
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
        } else if self.is_ai_thinking() {
            self.last_interaction = Instant::now();
            self.drag_tilt_rad = 0.0;
            self.current_mood = Mood::Think;
            out.needs_redraw = true;
        } else if let Some(result_mood) = self.ai_result_during_drag.take() {
            self.last_interaction = Instant::now();
            self.drag_tilt_rad = 0.0;
            self.set_mood(result_mood);
            out.needs_redraw = true;
        } else if self.ai_dialog.is_some() {
            self.last_interaction = Instant::now();
            self.drag_tilt_rad = 0.0;
            self.set_mood(self.resting_mood());
            out.needs_redraw = true;
        } else {
            self.last_interaction = Instant::now();
            let av = self.avatar_size();
            let near_top = self.margin_bottom > self.screen_h - av - 180;
            let near_left = self.margin_right > self.screen_w - av - 220;
            let near_home = self.margin_right <= 60 && self.margin_bottom <= 60;
            let (mood, text) = if let Some(custom) = crate::core::packs::active_pack()
                .drag_drop_override(self.lang(), self.last_drag_quip.as_deref())
            {
                custom
            } else {
                let (m, t) = pick_drag_drop_reaction(
                    self.lang(),
                    near_top,
                    near_left,
                    near_home,
                    self.last_drag_quip.as_deref(),
                );
                (m, t.to_string())
            };
            self.last_drag_quip = Some(text.clone());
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
        let today = crate::core::config::local_date_key();
        if self.daily_pokes_day != today {
            self.daily_pokes_day = today;
            self.daily_pokes = 0;
        }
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
            self.last_interaction = Instant::now();
            self.menu_open = !self.menu_open;
            if self.menu_open {
                self.menu_page = MenuPage::QuickActions;
                self.ai_dialog_hover = None;
                self.roast_disabled = crate::core::config::is_roast_disabled();
            }
            self.menu_hover = None;
            self.active_slider = None;
            self.confirm_clear_memory = false;
            StateOutcome {
                needs_redraw: true,
                refresh_autostart: self.menu_open,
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
        self.confirm_clear_memory = false;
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
        self.confirm_clear_memory = false;
        self.pomodoro_pending_done_mins = None;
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
        self.confirm_clear_memory = false;
        self.last_interaction = Instant::now();
        if self.is_hidden() {
            self.set_mood(if self.media_playing {
                Mood::Music
            } else {
                Mood::Wink
            });
            return StateOutcome {
                needs_redraw: true,
                ..Default::default()
            };
        }
        let wake_msg = crate::core::packs::active_pack()
            .wake_override(self.lang())
            .unwrap_or_else(|| msg_wake(self.lang()))
            .to_string();
        self.show_message(wake_msg, Mood::Paw, 3)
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
            .filter(|&m| {
                m != self.current_mood
                    && m != Mood::Sleepy
                    && m != Mood::Drag
                    && m != Mood::ThinkingDrag
            })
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
        let mins = custom_mins
            .unwrap_or(self.config.pomodoro_mins)
            .clamp(1, 120);
        self.pomodoro_total_mins = mins;
        self.pomodoro_end = Some(Instant::now() + Duration::from_secs(mins * 60));
        self.show_message(msg_pomo_start(lang, mins), Mood::Sparkle, 4)
    }

    pub fn slider_ratio(&self, kind: SliderKind) -> f32 {
        match kind {
            SliderKind::Scale => (self.config.scale - 0.6) / (1.8 - 0.6),
            SliderKind::NormalOpacity => (self.config.normal_opacity - 0.40) / (1.0 - 0.40),
            SliderKind::StealthOpacity => (self.config.stealth_opacity - 0.15) / (0.70 - 0.15),
            SliderKind::GpuAlertTemp => ((self.config.gpu_alert_temp as f32) - 55.0) / 50.0,
            SliderKind::RamAlertPct => ((self.config.ram_alert_pct as f32) - 50.0) / 49.0,
            SliderKind::HwPollSec => ((self.config.hw_poll_sec as f32) - 5.0) / 115.0,
            SliderKind::HwAlertCooldown => {
                ((self.config.hw_alert_cooldown_sec as f32) - 60.0) / 3540.0
            }
            SliderKind::AiPokeChance => self.config.ai.poke_chance,
            SliderKind::AiCooldown => ((self.config.ai.cooldown_sec as f32) - 10.0) / 590.0,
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
            SliderKind::GpuAlertTemp => {
                self.config.gpu_alert_temp = (55.0 + r * 50.0).round() as i32;
            }
            SliderKind::RamAlertPct => {
                self.config.ram_alert_pct = (50.0 + r * 49.0).round() as u8;
            }
            SliderKind::HwPollSec => {
                self.config.hw_poll_sec =
                    (((5.0 + r * 115.0) / 5.0).round() as u64 * 5).clamp(5, 120);
            }
            SliderKind::HwAlertCooldown => {
                self.config.hw_alert_cooldown_sec =
                    (((60.0 + r * 3540.0) / 60.0).round() as u64 * 60).clamp(60, 3600);
            }
            SliderKind::AiPokeChance => {
                self.config.ai.poke_chance = (r * 20.0).round() / 20.0;
            }
            SliderKind::AiCooldown => {
                self.config.ai.cooldown_sec =
                    (((10.0 + r * 590.0) / 5.0).round() as u64 * 5).clamp(10, 600);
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
        self.last_interaction = Instant::now();
        if !matches!(action, MenuAction::ClearAiMemory) {
            self.confirm_clear_memory = false;
        }
        if !matches!(action, MenuAction::ClearPackMemory) {
            self.confirm_clear_pack_memory = false;
        }
        match action {
            MenuAction::OpenSettings => {
                self.menu_page = MenuPage::Settings;
                self.menu_hover = None;
                self.active_slider = None;
                return StateOutcome {
                    needs_redraw: true,
                    refresh_autostart: true,
                    ..Default::default()
                };
            }
            MenuAction::OpenHwSettings => {
                self.menu_page = MenuPage::HwSettings;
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
            MenuAction::OpenPacks => {
                self.discovered_packs = crate::core::packs::discover_packs();
                self.pack_status_hint = None;
                self.menu_page = MenuPage::Packs;
                self.menu_hover = None;
                self.active_slider = None;
                return StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                };
            }
            MenuAction::ReloadPacks => {
                self.discovered_packs = crate::core::packs::discover_packs();
                let (active, warn) =
                    crate::core::packs::reload_active_pack(&self.config.active_pack);
                let fell_back = active.id() != self.config.active_pack;
                if fell_back {
                    self.config.active_pack = active.id().to_string();
                }
                self.pack_status_hint = warn.or_else(|| Some(format!("✓ {}", active.name())));
                self.cancel_pending_ai();
                return StateOutcome {
                    needs_redraw: true,
                    save_config: fell_back,
                    reload_pack: true,
                    reload_ai_memory: true,
                    ..Default::default()
                };
            }
            MenuAction::ImportPackZip => {
                self.pack_status_hint =
                    Some(crate::core::i18n::msg_pack_importing(self.lang()).to_string());
                return StateOutcome {
                    needs_redraw: true,
                    import_pack_zip: true,
                    ..Default::default()
                };
            }
            MenuAction::SelectPack(idx) => {
                let Some(summary) = self.discovered_packs.get(idx).cloned() else {
                    return StateOutcome::default();
                };
                if !summary.valid {
                    self.pack_status_hint = Some(format!(
                        "❌ {}",
                        summary.error.unwrap_or_else(|| "invalid pack".to_string())
                    ));
                    return StateOutcome {
                        needs_redraw: true,
                        ..Default::default()
                    };
                }
                match crate::core::packs::load_and_activate_pack(&summary.id) {
                    Ok((active, _warnings)) => {
                        self.config.active_pack = active.id().to_string();
                        self.cancel_pending_ai();
                        self.pack_status_hint = Some(format!("✓ {}", active.name()));
                        return StateOutcome {
                            needs_redraw: true,
                            save_config: true,
                            reload_pack: true,
                            reload_ai_memory: true,
                            ..Default::default()
                        };
                    }
                    Err(e) => {
                        self.pack_status_hint = Some(format!("❌ {e}"));
                        return StateOutcome {
                            needs_redraw: true,
                            ..Default::default()
                        };
                    }
                }
            }
            MenuAction::ClearPackMemory => {
                if !self.confirm_clear_pack_memory {
                    self.confirm_clear_pack_memory = true;
                    return StateOutcome {
                        needs_redraw: true,
                        ..Default::default()
                    };
                }
                self.confirm_clear_pack_memory = false;
                self.cancel_pending_ai();
                self.ai_history.clear();
                self.ai_summary.clear();
                self.ai_updated_at = 0;
                self.ai_session_id = generate_opencode_session_id();
                self.pack_status_hint =
                    Some(format!("🧹 {}", crate::core::packs::active_pack().id()));
                return StateOutcome {
                    needs_redraw: true,
                    clear_ai_memory: Some(AiMemoryClearScope::All),
                    ..Default::default()
                };
            }
            MenuAction::CancelClearPackMemory => {
                self.confirm_clear_pack_memory = false;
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
                if matches!(
                    self.update_status,
                    UpdateStatus::Checking
                        | UpdateStatus::Updating { .. }
                        | UpdateStatus::Restarting { .. }
                ) {
                    return StateOutcome::default();
                }
                self.update_status = UpdateStatus::Checking;
                return StateOutcome {
                    needs_redraw: true,
                    check_update: true,
                    ..Default::default()
                };
            }
            MenuAction::InstallUpdate => {
                let latest = match &self.update_status {
                    UpdateStatus::Available { latest, .. } => latest.clone(),
                    UpdateStatus::Checking
                    | UpdateStatus::Updating { .. }
                    | UpdateStatus::Restarting { .. } => {
                        return StateOutcome::default();
                    }
                    _ => {
                        self.update_status = UpdateStatus::Checking;
                        return StateOutcome {
                            needs_redraw: true,
                            check_update: true,
                            ..Default::default()
                        };
                    }
                };
                self.update_status = UpdateStatus::Updating {
                    latest,
                    stage: crate::core::update::UpdateStage::Downloading,
                };
                return StateOutcome {
                    needs_redraw: true,
                    install_update: true,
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
                let was_hidden = self.is_hidden();
                self.config.auto_hide_fullscreen = !self.config.auto_hide_fullscreen;
                let mut out = StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
                if !was_hidden && self.is_hidden() {
                    self.cancel_pending_ai();
                    self.menu_open = false;
                    self.menu_hover = None;
                    self.active_slider = None;
                    self.confirm_clear_memory = false;
                    self.bubble = None;
                    self.ai_dialog = None;
                    self.ai_dialog_hover = None;
                } else if was_hidden && !self.is_hidden() && !self.stealth {
                    if let Some(mins) = self.pomodoro_pending_done_mins.take() {
                        let pomo_out = self.fire_pomodoro_done(mins);
                        out.needs_redraw |= pomo_out.needs_redraw;
                        out.bubble_timeout = pomo_out.bubble_timeout;
                        out.ai_request = pomo_out.ai_request;
                    }
                }
                return out;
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
            MenuAction::ToggleAutostart => {
                return StateOutcome {
                    set_autostart: Some(!self.autostart_enabled),
                    ..Default::default()
                };
            }
            MenuAction::ToggleHwMonitor => {
                self.config.hw_monitor = !self.config.hw_monitor;
                if !self.config.hw_monitor {
                    self.hw_status = crate::core::status::HwStatus::default();
                }
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::ToggleHwGpuAlert => {
                self.config.hw_gpu_alert = !self.config.hw_gpu_alert;
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::ToggleHwRamAlert => {
                self.config.hw_ram_alert = !self.config.hw_ram_alert;
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    ..Default::default()
                };
            }
            MenuAction::ResetHwConfig => {
                let def = AppConfig::default();
                self.config.hw_monitor = def.hw_monitor;
                self.config.gpu_alert_temp = def.gpu_alert_temp;
                self.config.ram_alert_pct = def.ram_alert_pct;
                self.config.hw_poll_sec = def.hw_poll_sec;
                self.config.hw_alert_cooldown_sec = def.hw_alert_cooldown_sec;
                self.config.hw_gpu_alert = def.hw_gpu_alert;
                self.config.hw_ram_alert = def.hw_ram_alert;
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
            MenuAction::OpenAiMemory => {
                self.menu_page = MenuPage::AiMemory;
                self.menu_hover = None;
                self.active_slider = None;
                return StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                };
            }
            MenuAction::SelectAiMemoryTurns(turns) => {
                self.config.ai.set_memory_turns_preset(turns);
                self.config.clamp();
                self.compact_ambient_state();
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    save_ai_memory: true,
                    ..Default::default()
                };
            }
            MenuAction::SelectAiMemoryContext(chars) => {
                self.config.ai.memory_context_chars = chars;
                self.config.clamp();
                self.compact_ambient_state();
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    save_ai_memory: true,
                    ..Default::default()
                };
            }
            MenuAction::SelectAiMemorySummary(chars) => {
                self.config.ai.memory_summary_chars = chars;
                self.config.clamp();
                self.compact_ambient_state();
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    save_ai_memory: true,
                    ..Default::default()
                };
            }
            MenuAction::SelectAiMemoryCompactRatio(ratio) => {
                self.config.ai.memory_compact_ratio = ratio;
                self.config.clamp();
                self.compact_ambient_state();
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    save_ai_memory: true,
                    ..Default::default()
                };
            }
            MenuAction::CycleAiMemoryTurns => {
                self.config.ai.cycle_memory_turns(true);
                self.compact_ambient_state();
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    save_ai_memory: true,
                    ..Default::default()
                };
            }
            MenuAction::CycleAiMemoryTurnsPrev => {
                self.config.ai.cycle_memory_turns(false);
                self.compact_ambient_state();
                return StateOutcome {
                    needs_redraw: true,
                    save_config: true,
                    save_ai_memory: true,
                    ..Default::default()
                };
            }
            MenuAction::CancelClearAiMemory => {
                return StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                };
            }
            MenuAction::ClearAiMemory => {
                if !self.confirm_clear_memory {
                    self.confirm_clear_memory = true;
                    return StateOutcome {
                        needs_redraw: true,
                        ..Default::default()
                    };
                }
                self.confirm_clear_memory = false;
                self.cancel_pending_ai();
                self.ai_history.clear();
                self.ai_summary.clear();
                self.ai_updated_at = 0;
                self.ai_session_id = generate_opencode_session_id();
                self.ai_dialog = None;
                self.ai_dialog_hover = None;
                let mut out =
                    self.show_message(msg_ai_memory_cleared(self.lang()), Mood::Sparkle, 4);
                out.clear_ai_memory = Some(AiMemoryClearScope::All);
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
                self.ai_in_flight_thinking = true;
                let think_dur = (self.config.ai.timeout_ms / 1000 + 2).clamp(5, 60);
                let label = self.config.ai.provider_label(lang);
                let mut out = self.show_message_inner(
                    msg_ai_testing(lang, label),
                    Mood::Think,
                    think_dur,
                    false,
                );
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
                    memory_gen: 0,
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

    pub fn on_pack_zip_imported(
        &mut self,
        result: Result<Option<crate::core::packs::ImportedPack>, String>,
    ) -> StateOutcome {
        self.discovered_packs = crate::core::packs::discover_packs();
        match result {
            Ok(None) => {
                self.pack_status_hint = None;
                StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                }
            }
            Ok(Some(imported)) => match crate::core::packs::load_and_activate_pack(&imported.id) {
                Ok((active, _warnings)) => {
                    self.config.active_pack = active.id().to_string();
                    self.cancel_pending_ai();
                    self.pack_status_hint = Some(format!("✓ {}", active.name()));
                    StateOutcome {
                        needs_redraw: true,
                        save_config: true,
                        reload_pack: true,
                        reload_ai_memory: true,
                        ..Default::default()
                    }
                }
                Err(e) => {
                    self.pack_status_hint = Some(format!("❌ {e}"));
                    StateOutcome {
                        needs_redraw: true,
                        ..Default::default()
                    }
                }
            },
            Err(e) => {
                self.pack_status_hint = Some(format!("❌ {e}"));
                StateOutcome {
                    needs_redraw: true,
                    ..Default::default()
                }
            }
        }
    }

    pub fn on_autostart_result(
        &mut self,
        actual_enabled: bool,
        res: Result<(), String>,
    ) -> StateOutcome {
        self.autostart_enabled = actual_enabled;
        match res {
            Ok(()) => StateOutcome {
                needs_redraw: true,
                ..Default::default()
            },
            Err(err) => {
                let mut out =
                    self.show_message(msg_autostart_failed(self.lang(), &err), Mood::Sweat, 6);
                out.needs_redraw = true;
                out
            }
        }
    }

    pub fn on_update_progress(&mut self, status: UpdateStatus) -> StateOutcome {
        self.update_status = status.clone();
        if self.stealth || self.is_hidden() {
            return StateOutcome {
                needs_redraw: self.menu_open,
                ..Default::default()
            };
        }
        match status {
            UpdateStatus::Error(err) => {
                let msg = crate::core::i18n::msg_update_error_detail(self.lang(), &err);
                self.show_message(msg, Mood::Sweat, 7)
            }
            UpdateStatus::Restarting { latest } => self.show_message(
                format_about_update_status_restart(self.lang(), &latest),
                Mood::Sparkle,
                5,
            ),
            _ => StateOutcome {
                needs_redraw: true,
                ..Default::default()
            },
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
}

fn format_about_update_status_restart(lang: crate::core::i18n::Language, latest: &str) -> String {
    crate::core::i18n::format_about_update_status(
        lang,
        &UpdateStatus::Restarting {
            latest: latest.to_string(),
        },
        crate::core::update::APP_VERSION,
    )
}
