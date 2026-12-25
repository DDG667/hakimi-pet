use super::{AiMemoryClearScope, BubbleAction, PetState, Rect, StateOutcome, SurfaceLayout};
use crate::core::ai::generate_opencode_session_id;
use crate::core::config::{MANUAL_POSE_GRACE_SEC, TILT_PAD_X};
use crate::core::i18n::{self, msg_bubble_ask_ai_hint, msg_pomo_stop};
use crate::core::ipc::{IpcRequest, StatusResponse};
use crate::core::mood::Mood;
use std::time::{Duration, Instant};

impl PetState {
    pub fn handle_ipc(&mut self, req: IpcRequest) -> (StateOutcome, Option<String>) {
        match req {
            IpcRequest::Quit => (
                StateOutcome {
                    quit: true,
                    ..Default::default()
                },
                None,
            ),
            IpcRequest::ResetPos => {
                if self.stealth {
                    (StateOutcome::default(), None)
                } else {
                    (self.reset_position(), None)
                }
            }
            IpcRequest::ReloadConfig => {
                let mut cfg = crate::core::config::load_config();
                let (active, _warn) = crate::core::packs::reload_active_pack(&cfg.active_pack);
                cfg.active_pack = active.id().to_string();
                self.config = cfg;
                if self.menu_open && self.menu_page == super::MenuPage::Packs {
                    self.discovered_packs = crate::core::packs::discover_packs();
                }
                self.roast_disabled = crate::core::config::is_roast_disabled();
                if !self.config.hw_monitor {
                    self.hw_status = crate::core::status::HwStatus::default();
                }
                self.cancel_pending_ai();
                self.compact_ambient_state();
                self.clamp_margins();
                (
                    StateOutcome {
                        needs_redraw: true,
                        reload_ai_memory: true,
                        reload_pack: true,
                        ..Default::default()
                    },
                    None,
                )
            }
            IpcRequest::ClearAiMemory { scope } => {
                let clear_scope = match scope.as_deref() {
                    Some("ambient") => AiMemoryClearScope::Ambient,
                    Some("chat") => AiMemoryClearScope::Chat,
                    _ => AiMemoryClearScope::All,
                };
                self.cancel_pending_ai();
                if matches!(
                    clear_scope,
                    AiMemoryClearScope::Ambient | AiMemoryClearScope::All
                ) {
                    self.ai_history.clear();
                    self.ai_summary.clear();
                    self.ai_updated_at = 0;
                    self.ai_session_id = generate_opencode_session_id();
                }
                let mut dialog_closed = false;
                if matches!(
                    clear_scope,
                    AiMemoryClearScope::Chat | AiMemoryClearScope::All
                ) && self.ai_dialog.is_some()
                {
                    self.ai_dialog = None;
                    self.ai_dialog_hover = None;
                    dialog_closed = true;
                }
                (
                    StateOutcome {
                        clear_ai_memory: Some(clear_scope),
                        needs_redraw: self.menu_open || self.ai_dialog.is_some() || dialog_closed,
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
                if self.stealth && action != "status" {
                    let reply = serde_json::json!({
                        "ok": false,
                        "stealth": true,
                        "pomodoro_remaining_secs": self.pomodoro_remaining_secs(),
                    })
                    .to_string();
                    return (StateOutcome::default(), Some(reply));
                }
                let out = match action.as_str() {
                    "status" => StateOutcome::default(),
                    "stop" => {
                        self.pomodoro_end = None;
                        self.pomodoro_pending_done_mins = None;
                        self.show_message(msg_pomo_stop(self.lang()), Mood::Wink, 4)
                    }
                    "start" => {
                        self.pomodoro_end = None;
                        self.pomodoro_pending_done_mins = None;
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
                if self.stealth || self.is_hidden() {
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
                let dialog_open = self.ai_dialog.is_some();
                let out = if let Some(ctx) = err_ctx {
                    let show_hint = self.config.ai.is_configured()
                        && !self.ai_diagnose_hint_seen
                        && !self.stealth
                        && !self.is_hidden()
                        && !dialog_open;
                    let display = if show_hint {
                        let hint = msg_bubble_ask_ai_hint(self.lang());
                        let max_body = 178usize.saturating_sub(hint.chars().count() + 1);
                        let body = crate::core::ai::clip_text_chars(&text, max_body.max(40));
                        format!("{body}\n{hint}")
                    } else {
                        text
                    };
                    let mut out = self.show_message_with_action(
                        display,
                        mood,
                        duration.max(10),
                        !dialog_open,
                        Some(BubbleAction::Diagnose(ctx)),
                    );
                    if show_hint {
                        self.ai_diagnose_hint_seen = true;
                        out.mark_ai_diagnose_hint_seen = true;
                    }
                    out
                } else {
                    self.show_message_inner(text, mood, duration, !dialog_open)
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
                Some(format!(
                    r#"{{"ok":true,"pong":true,"pid":{}}}"#,
                    std::process::id()
                )),
            ),
            IpcRequest::Status => {
                let status = StatusResponse {
                    running: true,
                    pid: std::process::id(),
                    uptime_secs: self.started_at.elapsed().as_secs(),
                    mood: self.effective_sprite_mood().as_str().to_string(),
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

        let top_space = self.screen_h - self.margin_bottom - slot_h;
        let place_side_y = |h: i32| -> i32 {
            let overhang = (h - slot_h).max(0);
            if !near_top && top_space >= overhang {
                ay + slot_h - h
            } else if self.margin_bottom >= overhang {
                ay
            } else {
                let min_y = ay - top_space;
                let max_y = ay + slot_h + self.margin_bottom - h;
                if min_y <= max_y {
                    (ay + slot_h - h).clamp(min_y, max_y)
                } else {
                    min_y
                }
            }
        };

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
            let my = place_side_y(mh);
            m_rect = Some(Rect::new(mx, my, mw, mh));
        }

        let mut d_rect: Option<Rect> = None;
        if let Some((dw, dh)) = dialog_size {
            let left_space = self.screen_w - self.margin_right - av;
            let (dx, dy) = if !near_top && top_space >= dh + GAP {
                let x = if near_left {
                    ax + TILT_PAD_X
                } else {
                    ax + TILT_PAD_X + av - dw
                };
                (x, ay - GAP - dh)
            } else if !near_left && left_space >= dw + GAP {
                (ax + TILT_PAD_X - GAP - dw, place_side_y(dh))
            } else if self.margin_right >= dw + GAP {
                (ax + TILT_PAD_X + av + GAP, place_side_y(dh))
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
        let eff_margin_right =
            (self.margin_right - extra_right).clamp(0, (self.screen_w - surf_w).max(0));
        let eff_margin_bottom =
            (self.margin_bottom - extra_bottom).clamp(0, (self.screen_h - surf_h).max(0));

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
