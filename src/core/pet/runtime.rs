use super::{PetState, StateOutcome};
use crate::core::ai::AiTrigger;
use crate::core::config::{
    local_hour_minute, BUBBLE_FADE_IN_MS, BUBBLE_FADE_OUT_MS, FLOAT_AMP_NORMAL, FLOAT_AMP_STEALTH,
    FLOAT_PERIOD_MUSIC, FLOAT_PERIOD_NORMAL, FLOAT_PERIOD_STEALTH, LATE_NIGHT_COOLDOWN_SEC,
};
use crate::core::i18n::{
    msg_gpu_hot, msg_late_night, msg_now_playing, msg_pomo_done, msg_ram_high,
};
use crate::core::mood::{Mood, AWAKE_IDLE_MOODS};
use crate::core::status::{HwStatus, TrackInfo};
use std::time::{Duration, Instant};

impl PetState {
    pub fn on_media_state(&mut self, playing: bool, track: Option<TrackInfo>) -> StateOutcome {
        let track_key = track.as_ref().map(|t| (t.title.clone(), t.artist.clone()));
        let prev_key = self
            .track
            .as_ref()
            .map(|t| (t.title.clone(), t.artist.clone()));
        let track_changed = track_key.is_some() && track_key != prev_key;
        let state_changed = self.media_playing != playing;
        self.media_playing = playing;
        self.track = if playing { track } else { None };

        if self.stealth || self.dragging {
            return StateOutcome::default();
        }

        if playing
            && track_changed
            && self.config.media_toast
            && !self.menu_open
            && self.ai_dialog.is_none()
            && !self.is_hidden()
        {
            if let Some(tr) = self.track.clone() {
                let key = (tr.title.clone(), tr.artist.clone());
                let recently_toasted = self
                    .last_toasted_track
                    .as_ref()
                    .is_some_and(|(k, at)| k == &key && at.elapsed() < Duration::from_secs(45));
                if !recently_toasted {
                    self.last_toasted_track = Some((key, Instant::now()));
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
                    return self.show_message_inner(fallback, Mood::Music, 4, false);
                }
            }
        }

        if state_changed && self.bubble.is_none() && !self.is_hidden() {
            let manual_active = self.manual_pose_until.is_some_and(|u| Instant::now() < u);
            if !playing && manual_active {
                return StateOutcome::default();
            }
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
        let was_hidden = self.is_hidden();
        self.fullscreen_active = fullscreen;
        if self.config.auto_hide_fullscreen {
            let mut save_pos = None;
            if fullscreen {
                self.cancel_pending_ai();
                if self.dragging {
                    self.dragging = false;
                    self.drag_tilt_rad = 0.0;
                    save_pos = Some((self.margin_right, self.margin_bottom));
                    self.set_mood(if self.stealth {
                        Mood::Sleepy
                    } else if self.media_playing {
                        Mood::Music
                    } else {
                        Mood::Wink
                    });
                }
                self.menu_open = false;
                self.menu_hover = None;
                self.active_slider = None;
                self.confirm_clear_memory = false;
                self.bubble = None;
                self.ai_dialog = None;
                self.ai_dialog_hover = None;
            }
            let mut out = StateOutcome {
                needs_redraw: true,
                save_pos,
                ..Default::default()
            };
            if was_hidden && !self.is_hidden() && !self.stealth {
                if let Some(mins) = self.pomodoro_pending_done_mins.take() {
                    let pomo_out = self.fire_pomodoro_done(mins);
                    out.needs_redraw |= pomo_out.needs_redraw;
                    if pomo_out.bubble_timeout.is_some() {
                        out.bubble_timeout = pomo_out.bubble_timeout;
                    }
                    if pomo_out.ai_request.is_some() {
                        out.ai_request = pomo_out.ai_request;
                    }
                }
            }
            return out;
        }
        StateOutcome::default()
    }

    pub(super) fn fire_pomodoro_done(&mut self, mins: u64) -> StateOutcome {
        let done_moods = [Mood::Sparkle, Mood::Coffee, Mood::Love];
        let mood = done_moods[fastrand::usize(..done_moods.len())];
        let fallback = crate::core::packs::active_pack()
            .pomo_done_override(self.lang())
            .unwrap_or_else(|| msg_pomo_done(self.lang()))
            .to_string();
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
        self.show_message_inner(fallback, mood, 8, false)
    }

    pub fn on_hw_updated(&mut self, hw: HwStatus) -> StateOutcome {
        if !self.config.hw_monitor {
            self.hw_status = HwStatus::default();
            return StateOutcome::default();
        }
        self.hw_status = hw;
        if self.stealth
            || self.dragging
            || self.is_hidden()
            || self.ai_dialog.is_some()
            || self.ai_in_flight_id.is_some()
        {
            return StateOutcome::default();
        }
        let now = Instant::now();
        let cooldown = Duration::from_secs(self.config.hw_alert_cooldown_sec);

        if self.config.hw_gpu_alert {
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
                    return self.show_message_inner(fallback, Mood::Angry, 7, false);
                }
            }
        }

        if self.config.hw_ram_alert {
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
                    return self.show_message_inner(fallback, Mood::Sweat, 7, false);
                }
            }
        }

        StateOutcome::default()
    }

    pub fn check_timers_tick(&mut self) -> StateOutcome {
        let now = Instant::now();
        if let Some(end) = self.pomodoro_end {
            if now >= end {
                let mins = self.pomodoro_total_mins.max(1);
                self.pomodoro_end = None;
                if self.stealth {
                    self.pomodoro_pending_done_mins = None;
                } else if self.is_hidden() {
                    self.pomodoro_pending_done_mins = Some(mins);
                } else {
                    return self.fire_pomodoro_done(mins);
                }
            }
        }

        if !self.stealth && !self.is_hidden() && !self.dragging {
            if let Some(mins) = self.pomodoro_pending_done_mins.take() {
                return self.fire_pomodoro_done(mins);
            }
        }

        if self.config.late_night_care
            && !self.stealth
            && !self.dragging
            && !self.is_hidden()
            && self.bubble.is_none()
            && self.ai_dialog.is_none()
            && self.ai_in_flight_id.is_some()
        {
            return StateOutcome::default();
        }
        if self.config.late_night_care
            && !self.stealth
            && !self.dragging
            && !self.is_hidden()
            && self.bubble.is_none()
            && self.ai_dialog.is_none()
            && self.ai_in_flight_id.is_none()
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
                    let fallback = crate::core::packs::active_pack()
                        .late_night_override(self.lang(), hour, min)
                        .unwrap_or_else(|| msg_late_night(self.lang(), hour, min));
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
                    return self.show_message_inner(fallback, night_mood, 7, false);
                }
            }
        }

        StateOutcome::default()
    }

    pub fn on_idle_tick(&mut self) -> StateOutcome {
        if self.stealth
            || self.dragging
            || self.bubble.is_some()
            || self.menu_open
            || self.ai_dialog.is_some()
            || self.is_hidden()
        {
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
        let dt = now
            .duration_since(self.last_float_tick)
            .as_secs_f64()
            .min(0.5);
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
}
