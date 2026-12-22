use super::bridge::Host;
use super::sysmon::AndroidSysMon;
use crate::core::ai::{
    cleanup_memory_if_disabled_or_expired, clear_all_memory, execute_ambient_request,
    load_memory_store_with_gen, memory_generation, save_memory_store_if_gen, AiMemoryStore,
    AiResult,
};
use crate::core::config::{
    config_path, is_ai_diagnose_hint_seen, is_roast_disabled, load_config, load_saved_pos,
    mark_ai_diagnose_hint_seen, save_pos, toggle_roast_disabled, DRAG_CANCEL_DIST_PX,
};
use crate::core::i18n::{msg_config_opened, msg_roast_toggled, msg_welcome, Language};
use crate::core::mood::Mood;
use crate::core::pet::{
    AiDialogAction, AiMemoryClearScope, MenuAction, PetState, SliderKind, StateOutcome,
    SurfaceLayout,
};
use crate::core::update::{check_latest_release, UpdateStatus, APP_RELEASES_URL};
use crate::render::text::{AiDialogHitTarget, MenuHitTarget};
use crate::render::Renderer;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const GESTURE_NONE: i32 = 0;
pub const GESTURE_AVATAR: i32 = 1;
pub const GESTURE_DIALOG_SCROLL: i32 = 2;
pub const GESTURE_SLIDER: i32 = 3;
pub const GESTURE_CONSUMED: i32 = 4;

pub const FLAG_HIDDEN: i32 = 1;
pub const FLAG_MENU_OPEN: i32 = 2;
pub const FLAG_DIALOG_OPEN: i32 = 4;
pub const FLAG_QUIT: i32 = 8;

const MIN_LOGICAL_EXTENT: f64 = 460.0;
const IDLE_TICK_SECS: u64 = 14;
const POMODORO_FAST_SECS: u64 = 1;
const POMODORO_SLOW_SECS: u64 = 15;

enum Event {
    AiCompleted(AiResult),
    UpdateChecked(UpdateStatus),
    ClipboardWriteFailed(String),
}

enum MenuHit {
    Click(MenuAction),
    Slider(SliderKind, f32),
}

pub fn compute_scale(density: f64, usable_w_px: i32, usable_h_px: i32) -> f64 {
    let density = if density.is_finite() && density > 0.0 {
        density
    } else {
        1.0
    };
    let min_px = usable_w_px.min(usable_h_px).max(1) as f64;
    density
        .min((min_px / MIN_LOGICAL_EXTENT).max(0.5))
        .max(0.25)
}

pub fn logical_dim(px: i32, scale: f64) -> i32 {
    ((px.max(1) as f64) / scale).round().max(1.0) as i32
}

fn normalize_lang_tag(tag: &str) -> String {
    let norm = tag.trim().replace('-', "_");
    if norm.is_empty() {
        "en_US".to_string()
    } else {
        norm
    }
}

pub struct AndroidController {
    host: Arc<dyn Host>,
    events: Arc<Mutex<Vec<Event>>>,
    pet: PetState,
    renderer: Renderer,
    sysmon: AndroidSysMon,
    density: f64,
    scale: f64,
    usable_w_px: i32,
    usable_h_px: i32,

    last_layout: Option<SurfaceLayout>,
    last_menu_targets: Vec<MenuHitTarget>,
    last_dialog_targets: Vec<AiDialogHitTarget>,

    frame_pixels: Vec<u8>,
    frame_meta: [i32; 7],
    dirty: bool,
    quit_requested: bool,

    next_idle_at: Instant,
    next_pomodoro_at: Instant,
    next_hw_at: Instant,
    bubble_deadline: Option<Instant>,

    pointer_pos: (f64, f64),
    press_pos: (f64, f64),
    left_pressed: bool,
    moved_too_far: bool,
    long_press_consumed: bool,
    drag_accum: (f64, f64),
}

impl AndroidController {
    pub fn new(
        data_dir: &str,
        density: f64,
        usable_w_px: i32,
        usable_h_px: i32,
        lang_tag: &str,
        host: Arc<dyn Host>,
    ) -> Result<Self, String> {
        let normalized_lang = normalize_lang_tag(lang_tag);
        #[cfg(test)]
        {
            crate::core::config::set_test_data_dir(data_dir);
            crate::core::i18n::set_test_system_lang(&normalized_lang);
        }
        #[cfg(not(test))]
        {
            std::env::set_var("HAKIMI_DATA_DIR", data_dir);
            std::env::set_var("LANG", &normalized_lang);
            std::env::set_var("LC_ALL", &normalized_lang);
            std::env::set_var("LC_MESSAGES", &normalized_lang);
        }

        let had_config = config_path().exists();
        let mut config = load_config();
        if !had_config {
            config.language = "auto".to_string();
        }
        crate::core::config::warn_once_if_insecure_http_key(&config.ai);
        let autostart_enabled = host.is_autostart_enabled();
        let saved = load_saved_pos();
        let mut pet = PetState::new(saved.right, saved.bottom, is_roast_disabled(), config);
        pet.autostart_enabled = autostart_enabled;
        pet.ai_diagnose_hint_seen = is_ai_diagnose_hint_seen();
        cleanup_memory_if_disabled_or_expired(&pet.config.ai);
        if pet.config.ai.persist_context && pet.config.ai.memory_enabled() {
            let (amb_max_chars, amb_max_summary, amb_ratio) =
                pet.config.ai.effective_context_limits("ambient");
            let (store, amb_gen) = load_memory_store_with_gen(
                "ambient",
                pet.config.ai.effective_memory_turns(),
                pet.config.ai.memory_ttl_mins,
                amb_max_chars,
                amb_max_summary,
                amb_ratio,
            );
            pet.load_ai_memory_store_with_gen(store, amb_gen);
        } else {
            pet.ai_ambient_gen = memory_generation("ambient");
        }
        if pet.config.hw_monitor {
            pet.hw_status.ram_pct = super::sysmon::read_ram_pct();
        }

        let usable_w_px = usable_w_px.max(1);
        let usable_h_px = usable_h_px.max(1);
        let scale = compute_scale(density, usable_w_px, usable_h_px);
        pet.update_screen_bounds(
            logical_dim(usable_w_px, scale),
            logical_dim(usable_h_px, scale),
        );
        pet.clamp_margins();

        let welcome_out = pet.show_message(msg_welcome(pet.lang()), Mood::Paw, 6);
        let renderer = Renderer::new_with_lang(pet.lang());
        let now = Instant::now();
        let mut ctrl = Self {
            host,
            events: Arc::new(Mutex::new(Vec::new())),
            pet,
            renderer,
            sysmon: AndroidSysMon::new(),
            density: if density.is_finite() && density > 0.0 {
                density
            } else {
                1.0
            },
            scale,
            usable_w_px,
            usable_h_px,
            last_layout: None,
            last_menu_targets: Vec::new(),
            last_dialog_targets: Vec::new(),
            frame_pixels: Vec::new(),
            frame_meta: [0; 7],
            dirty: true,
            quit_requested: false,
            next_idle_at: now + Duration::from_secs(IDLE_TICK_SECS),
            next_pomodoro_at: now + Duration::from_secs(5),
            next_hw_at: now,
            bubble_deadline: None,
            pointer_pos: (0.0, 0.0),
            press_pos: (0.0, 0.0),
            left_pressed: false,
            moved_too_far: false,
            long_press_consumed: false,
            drag_accum: (0.0, 0.0),
        };
        ctrl.apply_outcome(welcome_out);
        ctrl.render_now();
        Ok(ctrl)
    }

    pub fn tick(&mut self) -> i32 {
        self.drain_events();
        let now = Instant::now();

        if let Some(dl) = self.bubble_deadline {
            if now >= dl {
                self.bubble_deadline = None;
                if self.pet.bubble.is_some() {
                    let out = self.pet.on_bubble_timeout();
                    self.apply_outcome(out);
                }
            }
        }

        let pomo_active =
            self.pet.pomodoro_end.is_some() || self.pet.pomodoro_pending_done_mins.is_some();
        if now >= self.next_pomodoro_at {
            let period = if pomo_active {
                POMODORO_FAST_SECS
            } else {
                POMODORO_SLOW_SECS
            };
            self.next_pomodoro_at = now + Duration::from_secs(period);
            let out = self.pet.check_timers_tick();
            self.apply_outcome(out);
        }

        if now >= self.next_idle_at {
            self.next_idle_at = now + Duration::from_secs(IDLE_TICK_SECS);
            let out = self.pet.on_idle_tick();
            self.apply_outcome(out);
        }

        if self.pet.config.hw_monitor {
            if now >= self.next_hw_at {
                let poll = self.pet.config.hw_poll_sec.clamp(5, 120);
                self.next_hw_at = now + Duration::from_secs(poll);
                let hw = self.sysmon.query();
                let out = self.pet.on_hw_updated(hw);
                self.apply_outcome(out);
            }
        } else {
            self.next_hw_at = now;
        }

        if self.pet.advance_animation() {
            self.dirty = true;
        }
        if self.dirty {
            self.render_now();
        }

        if self.quit_requested {
            return 1000;
        }

        self.compute_next_delay(now)
    }

    fn compute_next_delay(&self, now: Instant) -> i32 {
        let mut delay = self.pet.next_animation_delay();
        if self.pet.dragging {
            delay = delay.min(Duration::from_millis(16));
        }
        if let Some(dl) = self.bubble_deadline {
            delay = delay.min(dl.saturating_duration_since(now));
        }
        delay = delay.min(self.next_pomodoro_at.saturating_duration_since(now));
        delay = delay.min(self.next_idle_at.saturating_duration_since(now));
        if self.pet.config.hw_monitor {
            delay = delay.min(self.next_hw_at.saturating_duration_since(now));
        }
        delay.as_millis().clamp(16, 1000) as i32
    }

    pub fn frame_info(&mut self) -> [i32; 7] {
        if self.dirty {
            self.render_now();
        }
        self.frame_meta
    }

    pub fn render_pixels(&self, dst: &mut [u8]) -> bool {
        if self.frame_pixels.len() > dst.len() {
            return false;
        }
        dst[..self.frame_pixels.len()].copy_from_slice(&self.frame_pixels);
        true
    }

    fn render_now(&mut self) {
        self.dirty = false;
        let frame = self.renderer.compute_frame_layout(&self.pet, self.scale);
        if let Some(dlg) = self.pet.ai_dialog.as_mut() {
            dlg.max_scroll_y = frame.dialog_max_scroll_y;
            dlg.scroll_y = dlg.scroll_y.clamp(0, dlg.max_scroll_y);
        }
        let float_px = self.pet.current_float_px();
        let pixels = self
            .renderer
            .render_frame(&self.pet, &frame, self.scale, float_px)
            .to_vec();
        self.frame_pixels = pixels;

        let phys_w = frame.phys_w as i32;
        let phys_h = frame.phys_h as i32;
        let (win_x, win_y) = if self.pet.is_hidden() {
            (0, 0)
        } else {
            self.window_origin(
                frame.layout.eff_margin_right,
                frame.layout.eff_margin_bottom,
                phys_w,
                phys_h,
            )
        };
        let mut flags = 0;
        if self.pet.is_hidden() {
            flags |= FLAG_HIDDEN;
        }
        if self.pet.menu_open {
            flags |= FLAG_MENU_OPEN;
        }
        if self.pet.ai_dialog.is_some() {
            flags |= FLAG_DIALOG_OPEN;
        }
        if self.quit_requested {
            flags |= FLAG_QUIT;
        }
        self.frame_meta = [
            phys_w,
            phys_h,
            win_x,
            win_y,
            flags,
            (self.scale * 1000.0).round() as i32,
            frame.layout.surf_w,
        ];
        self.last_menu_targets = frame.menu_targets;
        self.last_dialog_targets = frame.dialog_targets;
        self.last_layout = Some(frame.layout);
    }

    fn window_origin(
        &self,
        eff_right: i32,
        eff_bottom: i32,
        phys_w: i32,
        phys_h: i32,
    ) -> (i32, i32) {
        let x = self.usable_w_px - (eff_right as f64 * self.scale).round() as i32 - phys_w;
        let y = self.usable_h_px - (eff_bottom as f64 * self.scale).round() as i32 - phys_h;
        (x.max(0), y.max(0))
    }

    pub fn set_screen_size(&mut self, usable_w_px: i32, usable_h_px: i32) {
        self.usable_w_px = usable_w_px.max(1);
        self.usable_h_px = usable_h_px.max(1);
        self.scale = compute_scale(self.density, self.usable_w_px, self.usable_h_px);
        let lw = logical_dim(self.usable_w_px, self.scale);
        let lh = logical_dim(self.usable_h_px, self.scale);
        self.pet.update_screen_bounds(lw, lh);
        self.pet.clamp_margins();
        self.dirty = true;
    }

    pub fn pointer_down(&mut self, x: f64, y: f64) -> i32 {
        self.pointer_pos = (x, y);
        self.dirty = true;

        if self.pet.menu_open {
            let in_menu = self
                .last_layout
                .as_ref()
                .and_then(|l| l.menu_rect)
                .is_some_and(|r| r.contains(x, y));
            match self.hit_menu_target(x, y) {
                Some((_, MenuHit::Click(action))) => {
                    let out = self.pet.execute_menu_action(action);
                    self.apply_outcome(out);
                    return GESTURE_CONSUMED;
                }
                Some((_, MenuHit::Slider(kind, ratio))) => {
                    self.pet.active_slider = Some(kind);
                    let out = self.pet.apply_slider_value(kind, ratio);
                    self.apply_outcome(out);
                    return GESTURE_SLIDER;
                }
                None if in_menu => return GESTURE_NONE,
                None => {
                    let out = self.pet.dismiss_menu();
                    self.apply_outcome(out);
                    return GESTURE_CONSUMED;
                }
            }
        }

        if self.pet.ai_dialog.is_some()
            && self
                .last_layout
                .as_ref()
                .and_then(|l| l.dialog_rect)
                .is_some_and(|r| r.contains(x, y))
        {
            if let Some((_, action)) = self.hit_dialog_target(x, y) {
                let out = self.pet.execute_ai_dialog_action(action);
                self.apply_outcome(out);
                return GESTURE_CONSUMED;
            }
            return GESTURE_DIALOG_SCROLL;
        }

        if let Some(b_rect) = self.last_layout.as_ref().and_then(|l| l.bubble_rect) {
            if b_rect.contains(x, y) {
                let out = self.pet.on_bubble_click();
                self.apply_outcome(out);
                return GESTURE_CONSUMED;
            }
        }

        if self
            .last_layout
            .as_ref()
            .is_some_and(|l| l.avatar_rect.contains(x, y))
        {
            self.left_pressed = true;
            self.press_pos = (x, y);
            self.moved_too_far = false;
            self.long_press_consumed = false;
            return GESTURE_AVATAR;
        }

        GESTURE_NONE
    }

    pub fn pointer_move(&mut self, x: f64, y: f64) {
        self.pointer_pos = (x, y);
        if let Some(kind) = self.pet.active_slider {
            if let Some(ratio) = self.slider_ratio_at_x(kind, x) {
                let out = self.pet.apply_slider_value(kind, ratio);
                self.apply_outcome(out);
            }
            self.dirty = true;
            return;
        }
        if self.left_pressed && !self.moved_too_far {
            let dx = x - self.press_pos.0;
            let dy = y - self.press_pos.1;
            if (dx * dx + dy * dy).sqrt() > DRAG_CANCEL_DIST_PX {
                self.moved_too_far = true;
            }
        }
        if self.pet.menu_open {
            let new_hover = self.hit_menu_target(x, y).map(|(i, _)| i);
            if new_hover != self.pet.menu_hover {
                self.pet.menu_hover = new_hover;
                self.dirty = true;
            }
        } else if self.pet.ai_dialog.is_some() {
            let new_hover = self.hit_dialog_target(x, y).map(|(i, _)| i);
            if new_hover != self.pet.ai_dialog_hover {
                self.pet.ai_dialog_hover = new_hover;
                self.dirty = true;
            }
        }
    }

    pub fn begin_drag(&mut self) {
        if !self.left_pressed || self.pet.dragging {
            return;
        }
        self.moved_too_far = true;
        self.drag_accum = (0.0, 0.0);
        let out = self.pet.enter_drag();
        self.apply_outcome(out);
        self.dirty = true;
    }

    pub fn drag_move(&mut self, dx: f64, dy: f64) {
        if !self.pet.dragging || !dx.is_finite() || !dy.is_finite() {
            return;
        }
        self.drag_accum.0 += dx;
        self.drag_accum.1 += dy;
        let step_x = self.drag_accum.0.trunc() as i32;
        let step_y = self.drag_accum.1.trunc() as i32;
        if step_x == 0 && step_y == 0 {
            return;
        }
        self.drag_accum.0 -= step_x as f64;
        self.drag_accum.1 -= step_y as f64;
        if self.pet.apply_drag_delta(step_x, step_y) {
            self.dirty = true;
        } else {
            self.drag_accum = (0.0, 0.0);
        }
    }

    pub fn end_drag(&mut self) {
        self.left_pressed = false;
        self.long_press_consumed = false;
        if self.pet.dragging {
            let out = self.pet.end_drag();
            self.apply_outcome(out);
            self.dirty = true;
        }
    }

    pub fn pointer_up(&mut self, x: f64, y: f64) {
        self.pointer_pos = (x, y);
        if self.pet.active_slider.take().is_some() {
            if let Err(e) = crate::core::config::save_config(&self.pet.config) {
                eprintln!("[hakimi-pet] {e}");
            }
            self.dirty = true;
            return;
        }
        if self.long_press_consumed {
            self.long_press_consumed = false;
            self.left_pressed = false;
            return;
        }
        let was_pressed = self.left_pressed;
        self.left_pressed = false;
        if self.pet.dragging {
            let out = self.pet.end_drag();
            self.apply_outcome(out);
            self.dirty = true;
            return;
        }
        if was_pressed && !self.moved_too_far && !self.pet.stealth {
            if self.pet.config.hw_monitor {
                self.pet.hw_status.ram_pct = super::sysmon::read_ram_pct();
            }
            let out = self.pet.short_click();
            self.apply_outcome(out);
        }
        self.dirty = true;
    }

    pub fn pointer_cancel(&mut self) {
        self.left_pressed = false;
        self.moved_too_far = false;
        self.long_press_consumed = false;
        self.pet.active_slider = None;
        if self.pet.dragging {
            let out = self.pet.end_drag();
            self.apply_outcome(out);
        }
        self.dirty = true;
    }

    pub fn long_press(&mut self) {
        if !self.left_pressed || self.pet.dragging {
            return;
        }
        self.left_pressed = false;
        self.moved_too_far = true;
        self.long_press_consumed = true;
        let out = self.pet.right_click();
        self.apply_outcome(out);
        self.dirty = true;
    }

    pub fn scroll(&mut self, dy: f32) {
        if !dy.is_finite() || dy == 0.0 {
            return;
        }
        if self
            .pet
            .ai_dialog
            .as_ref()
            .is_some_and(|d| d.max_scroll_y > 0)
            && self.pet.scroll_ai_dialog(dy.round() as i32)
        {
            self.dirty = true;
        }
    }

    pub fn outside_touch(&mut self) {
        if self.pet.menu_open {
            let out = self.pet.dismiss_menu();
            self.apply_outcome(out);
            self.dirty = true;
        }
    }

    pub fn set_media_playing(&mut self, playing: bool) {
        let out = self.pet.on_media_state(playing, None);
        self.apply_outcome(out);
    }

    pub fn clipboard_result(&mut self, kind: i32, result: Result<String, String>) {
        let out = match kind {
            0 => self.pet.apply_clipboard_ai_text(result),
            1 => self.pet.apply_clipboard_ai_model(result),
            _ => self.pet.apply_clipboard_ai_followup(result),
        };
        self.apply_outcome(out);
    }

    pub fn shutdown(&mut self) {
        self.quit_requested = true;
    }

    fn hit_menu_target(&self, x: f64, y: f64) -> Option<(usize, MenuHit)> {
        let lay = self.last_layout.as_ref()?;
        let m_rect = lay.menu_rect?;
        if !m_rect.contains(x, y) {
            return None;
        }
        let lx = x - m_rect.x as f64;
        let ly = y - m_rect.y as f64;
        for (idx, target) in self.last_menu_targets.iter().enumerate() {
            match target {
                MenuHitTarget::Click { rect, action } => {
                    if rect.contains(lx, ly) {
                        return Some((idx, MenuHit::Click(*action)));
                    }
                }
                MenuHitTarget::Slider {
                    rect,
                    track_rect,
                    kind,
                } => {
                    if rect.contains(lx, ly) {
                        let ratio = ((lx - track_rect.x as f64) / track_rect.w.max(1) as f64)
                            .clamp(0.0, 1.0) as f32;
                        return Some((idx, MenuHit::Slider(*kind, ratio)));
                    }
                }
            }
        }
        None
    }

    fn hit_dialog_target(&self, x: f64, y: f64) -> Option<(usize, AiDialogAction)> {
        let lay = self.last_layout.as_ref()?;
        let d_rect = lay.dialog_rect?;
        if !d_rect.contains(x, y) {
            return None;
        }
        let lx = x - d_rect.x as f64;
        let ly = y - d_rect.y as f64;
        for (idx, target) in self.last_dialog_targets.iter().enumerate() {
            if target.rect.contains(lx, ly) {
                return Some((idx, target.action));
            }
        }
        None
    }

    fn slider_ratio_at_x(&self, kind: SliderKind, x: f64) -> Option<f32> {
        let lay = self.last_layout.as_ref()?;
        let m_rect = lay.menu_rect?;
        let lx = x - m_rect.x as f64;
        for target in &self.last_menu_targets {
            if let MenuHitTarget::Slider {
                track_rect,
                kind: k,
                ..
            } = target
            {
                if *k == kind {
                    return Some(
                        ((lx - track_rect.x as f64) / track_rect.w.max(1) as f64).clamp(0.0, 1.0)
                            as f32,
                    );
                }
            }
        }
        None
    }

    fn drain_events(&mut self) {
        let pending: Vec<Event> = {
            let mut q = self.events.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *q)
        };
        for ev in pending {
            match ev {
                Event::AiCompleted(res) => {
                    let out = self.pet.on_ai_result(res);
                    self.apply_outcome(out);
                }
                Event::UpdateChecked(status) => {
                    let out = self.pet.on_update_checked(status);
                    self.apply_outcome(out);
                }
                Event::ClipboardWriteFailed(err) => {
                    if let Some(dlg) = self.pet.ai_dialog.as_mut() {
                        dlg.copied = false;
                        dlg.cmd_copied = false;
                        dlg.status_hint = Some(format!("❌ {err}"));
                        self.dirty = true;
                    } else {
                        let out = self.pet.show_message(format!("❌ {err}"), Mood::Sweat, 4);
                        self.apply_outcome(out);
                    }
                }
            }
        }
    }

    fn apply_outcome(&mut self, out: StateOutcome) {
        if out.quit {
            self.quit_requested = true;
            self.host.stop_service();
            return;
        }
        if let Some((r, b)) = out.save_pos {
            save_pos(r, b);
        }
        if out.save_config {
            if let Err(e) = crate::core::config::save_config(&self.pet.config) {
                eprintln!("[hakimi-pet] {e}");
            }
        }
        if out.reload_ai_memory {
            crate::core::config::warn_once_if_insecure_http_key(&self.pet.config.ai);
            cleanup_memory_if_disabled_or_expired(&self.pet.config.ai);
            if self.pet.config.ai.persist_context && self.pet.config.ai.memory_enabled() {
                let (amb_max_chars, amb_max_summary, amb_ratio) =
                    self.pet.config.ai.effective_context_limits("ambient");
                let (store, gen) = load_memory_store_with_gen(
                    "ambient",
                    self.pet.config.ai.effective_memory_turns(),
                    self.pet.config.ai.memory_ttl_mins,
                    amb_max_chars,
                    amb_max_summary,
                    amb_ratio,
                );
                self.pet.load_ai_memory_store_with_gen(store, gen);
            } else {
                let gen = memory_generation("ambient");
                self.pet
                    .load_ai_memory_store_with_gen(AiMemoryStore::default(), gen);
            }
        } else if out.save_ai_memory {
            if !self.pet.config.ai.persist_context || !self.pet.config.ai.memory_enabled() {
                cleanup_memory_if_disabled_or_expired(&self.pet.config.ai);
            } else {
                match save_memory_store_if_gen(
                    "ambient",
                    &self.pet.ai_memory_store(),
                    self.pet.ai_ambient_gen,
                ) {
                    Ok(true) => {}
                    Ok(false) => {
                        let (amb_max_chars, amb_max_summary, amb_ratio) =
                            self.pet.config.ai.effective_context_limits("ambient");
                        let (store, gen) = load_memory_store_with_gen(
                            "ambient",
                            self.pet.config.ai.effective_memory_turns(),
                            self.pet.config.ai.memory_ttl_mins,
                            amb_max_chars,
                            amb_max_summary,
                            amb_ratio,
                        );
                        self.pet.load_ai_memory_store_with_gen(store, gen);
                    }
                    Err(e) => {
                        eprintln!("[hakimi-pet] warning: failed to save AI memory: {e}");
                    }
                }
            }
        }
        if let Some(scope) = out.clear_ai_memory {
            match scope {
                AiMemoryClearScope::Ambient => {
                    clear_all_memory_scope_ambient();
                    self.pet.ai_ambient_gen = memory_generation("ambient");
                }
                AiMemoryClearScope::Chat => {
                    crate::core::ai::clear_memory("chat");
                }
                AiMemoryClearScope::All => {
                    clear_all_memory();
                    self.pet.ai_ambient_gen = memory_generation("ambient");
                }
            }
        }
        if out.mark_ai_diagnose_hint_seen {
            mark_ai_diagnose_hint_seen();
        }
        if let Some(clip) = out.copy_to_clipboard {
            if !self.host.write_clipboard(&clip) {
                let mut q = self.events.lock().unwrap_or_else(|e| e.into_inner());
                q.push(Event::ClipboardWriteFailed(
                    "clipboard write failed".to_string(),
                ));
            }
        }
        if let Some(url) = out.open_url {
            self.host.open_url(&url);
        }
        if out.check_update {
            let events = Arc::clone(&self.events);
            let _ = std::thread::Builder::new()
                .name("hakimi-update".to_string())
                .spawn(move || {
                    let status = check_latest_release();
                    let mut q = events.lock().unwrap_or_else(|e| e.into_inner());
                    q.push(Event::UpdateChecked(status));
                });
        }
        if out.install_update {
            // Android APKs are signed and installed by the system package manager,
            // so self-replacing the .so in-place is not possible. Open the release page.
            let latest = match &self.pet.update_status {
                UpdateStatus::Updating { latest, .. } | UpdateStatus::Available { latest, .. } => {
                    Some(latest.clone())
                }
                _ => None,
            };
            self.pet.update_status = match latest.clone() {
                Some(latest) => UpdateStatus::Available {
                    latest,
                    url: APP_RELEASES_URL.to_string(),
                },
                None => UpdateStatus::Idle,
            };
            self.host.open_url(APP_RELEASES_URL);
            let msg = msg_android_manual_update(self.pet.lang(), latest.as_deref());
            let msg_out = self.pet.show_message(msg, Mood::Wink, 6);
            self.apply_outcome(msg_out);
        }
        if out.refresh_autostart {
            let actual = self.host.is_autostart_enabled();
            if self.pet.autostart_enabled != actual {
                self.pet.autostart_enabled = actual;
                self.dirty = true;
            }
        }
        if let Some(target) = out.set_autostart {
            let res = if self.host.set_autostart_enabled(target) {
                Ok(())
            } else {
                Err("failed to update Android preferences".to_string())
            };
            let actual = self.host.is_autostart_enabled();
            let r_out = self.pet.on_autostart_result(actual, res);
            self.apply_outcome(r_out);
        }
        if out.toggle_roast {
            self.pet.roast_disabled = toggle_roast_disabled();
            let msg = msg_roast_toggled(self.pet.lang(), self.pet.roast_disabled);
            let mood = if self.pet.roast_disabled {
                Mood::Sleepy
            } else {
                Mood::Sparkle
            };
            let msg_out = self.pet.show_message(msg, mood, 4);
            self.apply_outcome(msg_out);
        }
        if out.paste_ai_clipboard {
            self.host.request_clipboard_input(0);
        }
        if out.paste_ai_model_clipboard {
            self.host.request_clipboard_input(1);
        }
        if out.follow_up_ai_clipboard {
            self.host.request_clipboard_input(2);
        }
        if out.open_config_file {
            if let Err(e) = crate::core::config::save_config(&self.pet.config) {
                eprintln!("[hakimi-pet] {e}");
            }
            let path = config_path();
            self.host.notify_config_path(&path.to_string_lossy());
            let msg_out = self
                .pet
                .show_message(msg_config_opened(self.pet.lang()), Mood::Peace, 5);
            self.apply_outcome(msg_out);
        }
        if out.cancel_bubble_timer {
            self.bubble_deadline = None;
        }
        if let Some(dur) = out.bubble_timeout {
            self.bubble_deadline = Some(Instant::now() + dur);
        }
        if let Some(req) = out.ai_request {
            let events = Arc::clone(&self.events);
            let _ = std::thread::Builder::new()
                .name("hakimi-ai".to_string())
                .spawn(move || {
                    let res = execute_ambient_request(req);
                    let mut q = events.lock().unwrap_or_else(|e| e.into_inner());
                    q.push(Event::AiCompleted(res));
                });
        }
        if out.needs_redraw {
            self.dirty = true;
        }
    }
}

fn clear_all_memory_scope_ambient() {
    crate::core::ai::clear_memory("ambient");
}

fn msg_android_manual_update(lang: Language, latest: Option<&str>) -> String {
    let ver = latest.unwrap_or("latest").trim_start_matches(['v', 'V']);
    match lang {
        Language::ZhCn => {
            format!("Android 版需手动安装新 APK（最新 v{ver}），已打开 Releases 页面喵~")
        }
        Language::ZhTw => {
            format!("Android 版需手動安裝新 APK（最新 v{ver}），已開啟 Releases 頁面喵~")
        }
        Language::En => {
            format!("Android updates are installed via APK (latest v{ver}); opened Releases~")
        }
        Language::Ja => format!(
            "Android 版は新しい APK を手動インストールにゃ（最新 v{ver}）、Releases を開いたよ〜"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::i18n::Language;
    use crate::core::pet::MenuPage;
    use std::sync::Mutex as StdMutex;

    static ENV_LOCK: StdMutex<()> = StdMutex::new(());

    #[derive(Default)]
    struct MockHost {
        calls: StdMutex<Vec<String>>,
        autostart: StdMutex<bool>,
    }

    impl Host for MockHost {
        fn request_clipboard_input(&self, kind: i32) {
            self.calls
                .lock()
                .unwrap()
                .push(format!("clipboard_input:{kind}"));
        }
        fn write_clipboard(&self, text: &str) -> bool {
            self.calls
                .lock()
                .unwrap()
                .push(format!("write_clipboard:{text}"));
            true
        }
        fn open_url(&self, url: &str) {
            self.calls.lock().unwrap().push(format!("open_url:{url}"));
        }
        fn notify_config_path(&self, path: &str) {
            self.calls
                .lock()
                .unwrap()
                .push(format!("notify_config_path:{path}"));
        }
        fn stop_service(&self) {
            self.calls.lock().unwrap().push("stop_service".to_string());
        }
        fn is_autostart_enabled(&self) -> bool {
            *self.autostart.lock().unwrap()
        }
        fn set_autostart_enabled(&self, enabled: bool) -> bool {
            *self.autostart.lock().unwrap() = enabled;
            self.calls
                .lock()
                .unwrap()
                .push(format!("set_autostart:{enabled}"));
            true
        }
    }

    fn with_controller<R>(
        lang: &str,
        density: f64,
        w: i32,
        h: i32,
        f: impl FnOnce(&mut AndroidController, Arc<MockHost>) -> R,
    ) -> R {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!(
            "hakimi-android-test-{}-{}",
            std::process::id(),
            fastrand::u32(..)
        ));
        let host = Arc::new(MockHost::default());
        let mut ctrl =
            AndroidController::new(&dir.to_string_lossy(), density, w, h, lang, host.clone())
                .expect("controller init");
        let out = f(&mut ctrl, host);
        let _ = std::fs::remove_dir_all(&dir);
        out
    }

    fn avatar_center(ctrl: &AndroidController) -> (f64, f64) {
        let lay = ctrl.last_layout.as_ref().expect("layout");
        let av = ctrl.pet.avatar_size();
        (
            lay.avatar_visual_x as f64 + av as f64 / 2.0,
            lay.avatar_rect.y as f64 + av as f64 / 2.0,
        )
    }

    #[test]
    fn scale_fits_narrow_phone_and_caps_at_density() {
        let phone = compute_scale(2.75, 1080, 2280);
        assert!((phone - 2.3478).abs() < 0.01, "phone scale {phone}");
        assert!(logical_dim(1080, phone) >= 460);
        assert_eq!(compute_scale(2.0, 1600, 2560), 2.0);
    }

    #[test]
    fn window_stays_within_usable_screen() {
        with_controller("zh_CN", 2.75, 1080, 2200, |ctrl, _| {
            let meta = ctrl.frame_info();
            let (phys_w, phys_h, win_x, win_y) = (meta[0], meta[1], meta[2], meta[3]);
            assert!(phys_w > 0 && phys_h > 0);
            assert!(win_x >= 0 && win_y >= 0);
            assert!(win_x + phys_w <= 1080, "win_x={win_x} phys_w={phys_w}");
            assert!(win_y + phys_h <= 2200, "win_y={win_y} phys_h={phys_h}");
            let scale_milli = meta[5];
            assert_eq!(scale_milli, (ctrl.scale * 1000.0).round() as i32);
        });
    }

    #[test]
    fn first_run_language_auto_follows_locale() {
        with_controller("ja_JP", 2.75, 1080, 2200, |ctrl, _| {
            assert_eq!(ctrl.pet.lang(), Language::Ja);
        });
        with_controller("zh-TW", 2.75, 1080, 2200, |ctrl, _| {
            assert_eq!(ctrl.pet.lang(), Language::ZhTw);
        });
    }

    #[test]
    fn tap_pokes_and_drag_moves_pet() {
        with_controller("zh_CN", 2.75, 1080, 2200, |ctrl, _| {
            ctrl.frame_info();
            let (ax, ay) = avatar_center(ctrl);
            assert_eq!(ctrl.pointer_down(ax, ay), GESTURE_AVATAR);
            ctrl.pointer_up(ax, ay);
            assert!(ctrl.pet.bubble.is_some(), "tap should show a bubble");

            ctrl.frame_info();
            let (ax, ay) = avatar_center(ctrl);
            assert_eq!(ctrl.pointer_down(ax, ay), GESTURE_AVATAR);
            ctrl.pointer_move(ax - 20.0, ay - 12.0);
            assert!(ctrl.moved_too_far);
            ctrl.begin_drag();
            assert!(ctrl.pet.dragging);
            let before = (ctrl.pet.margin_right, ctrl.pet.margin_bottom);
            ctrl.drag_move(-20.0, -12.0);
            let after = (ctrl.pet.margin_right, ctrl.pet.margin_bottom);
            assert_ne!(before, after, "drag should move margins");
            assert_eq!(after.0, before.0 + 20);
            assert_eq!(after.1, before.1 + 12);
            ctrl.end_drag();
            assert!(!ctrl.pet.dragging);
        });
    }

    #[test]
    fn menu_click_modes_and_outside_dismiss() {
        with_controller("en_US", 2.75, 1080, 2200, |ctrl, _| {
            let out = ctrl.pet.right_click();
            ctrl.apply_outcome(out);
            ctrl.frame_info();
            let menu_rect = ctrl.last_layout.as_ref().unwrap().menu_rect.unwrap();
            let click = ctrl
                .last_menu_targets
                .iter()
                .find_map(|t| match t {
                    MenuHitTarget::Click { rect, action }
                        if *action == MenuAction::OpenSettings =>
                    {
                        Some(*rect)
                    }
                    _ => None,
                })
                .expect("menu click target");
            let x = menu_rect.x as f64 + click.x as f64 + click.w as f64 / 2.0;
            let y = menu_rect.y as f64 + click.y as f64 + click.h as f64 / 2.0;
            assert_eq!(ctrl.pointer_down(x, y), GESTURE_CONSUMED);

            let out = ctrl.pet.dismiss_menu();
            ctrl.apply_outcome(out);
            let out = ctrl.pet.right_click();
            ctrl.apply_outcome(out);
            ctrl.frame_info();
            assert!(ctrl.pet.menu_open);
            let (ax, ay) = avatar_center(ctrl);
            assert_eq!(ctrl.pointer_down(ax, ay), GESTURE_CONSUMED);
            assert!(!ctrl.pet.menu_open, "clicking outside menu dismisses it");
        });
    }

    #[test]
    fn slider_gesture_updates_value_and_saves_config() {
        with_controller("en_US", 2.75, 1080, 2200, |ctrl, _| {
            ctrl.pet.menu_open = true;
            ctrl.pet.menu_page = MenuPage::Settings;
            ctrl.dirty = true;
            ctrl.frame_info();
            let menu_rect = ctrl.last_layout.as_ref().unwrap().menu_rect.unwrap();
            let (kind, track) = ctrl
                .last_menu_targets
                .iter()
                .find_map(|t| match t {
                    MenuHitTarget::Slider {
                        kind, track_rect, ..
                    } => Some((*kind, *track_rect)),
                    _ => None,
                })
                .expect("slider target");
            let x0 = menu_rect.x as f64 + track.x as f64 + track.w as f64 * 0.2;
            let x1 = menu_rect.x as f64 + track.x as f64 + track.w as f64 * 0.8;
            let y = menu_rect.y as f64 + track.y as f64 + track.h as f64 / 2.0;
            assert_eq!(ctrl.pointer_down(x0, y), GESTURE_SLIDER);
            assert_eq!(ctrl.pet.active_slider, Some(kind));
            ctrl.pointer_move(x1, y);
            assert!(ctrl.pet.slider_ratio(kind) > 0.6);
            ctrl.pointer_up(x1, y);
            assert!(ctrl.pet.active_slider.is_none());
            assert!(config_path().exists(), "slider release should save config");
        });
    }

    #[test]
    fn stealth_ignores_tap_but_long_press_wakes() {
        with_controller("zh_CN", 2.75, 1080, 2200, |ctrl, _| {
            let out = ctrl.pet.enter_stealth();
            ctrl.apply_outcome(out);
            ctrl.frame_info();
            let (ax, ay) = avatar_center(ctrl);
            assert_eq!(ctrl.pointer_down(ax, ay), GESTURE_AVATAR);
            ctrl.pointer_up(ax, ay);
            assert!(ctrl.pet.stealth);
            assert_eq!(ctrl.pet.current_mood, Mood::Sleepy);
            assert!(ctrl.pet.bubble.is_none());

            ctrl.frame_info();
            let (ax, ay) = avatar_center(ctrl);
            assert_eq!(ctrl.pointer_down(ax, ay), GESTURE_AVATAR);
            ctrl.long_press();
            assert!(!ctrl.pet.stealth, "long press should wake from stealth");
            ctrl.pointer_up(ax, ay);
            assert_eq!(ctrl.pet.current_mood, Mood::Paw);
        });
    }

    #[test]
    fn outcome_callbacks_route_to_host() {
        with_controller("en_US", 2.75, 1080, 2200, |ctrl, host| {
            ctrl.apply_outcome(StateOutcome {
                paste_ai_clipboard: true,
                paste_ai_model_clipboard: true,
                follow_up_ai_clipboard: true,
                copy_to_clipboard: Some("hello".to_string()),
                open_url: Some("https://example.com".to_string()),
                quit: false,
                ..Default::default()
            });
            ctrl.apply_outcome(StateOutcome {
                open_config_file: true,
                ..Default::default()
            });
            ctrl.apply_outcome(StateOutcome {
                quit: true,
                ..Default::default()
            });
            let calls = host.calls.lock().unwrap().clone();
            assert!(
                calls.contains(&"clipboard_input:0".to_string()),
                "{calls:?}"
            );
            assert!(
                calls.contains(&"clipboard_input:1".to_string()),
                "{calls:?}"
            );
            assert!(
                calls.contains(&"clipboard_input:2".to_string()),
                "{calls:?}"
            );
            assert!(
                calls.contains(&"write_clipboard:hello".to_string()),
                "{calls:?}"
            );
            assert!(
                calls.contains(&"open_url:https://example.com".to_string()),
                "{calls:?}"
            );
            assert!(calls.contains(&"stop_service".to_string()), "{calls:?}");
            assert!(calls.iter().any(|c| c.starts_with("notify_config_path:")));
            let meta = ctrl.frame_info();
            assert_eq!(meta[4] & FLAG_QUIT, FLAG_QUIT);
        });
    }

    #[test]
    fn autostart_toggle_updates_pet_and_host() {
        with_controller("en_US", 2.75, 1080, 2200, |ctrl, host| {
            assert!(!ctrl.pet.autostart_enabled);
            let out = ctrl.pet.execute_menu_action(MenuAction::ToggleAutostart);
            ctrl.apply_outcome(out);
            assert!(ctrl.pet.autostart_enabled);
            assert!(host.is_autostart_enabled());
            assert!(host
                .calls
                .lock()
                .unwrap()
                .contains(&"set_autostart:true".to_string()));
            ctrl.pet.autostart_enabled = false;
            ctrl.apply_outcome(StateOutcome {
                refresh_autostart: true,
                ..Default::default()
            });
            assert!(ctrl.pet.autostart_enabled);
        });
    }

    #[test]
    fn android_install_update_opens_releases_page() {
        with_controller("en_US", 2.75, 1080, 2200, |ctrl, host| {
            ctrl.pet.update_status = UpdateStatus::Available {
                latest: "v0.5.11".to_string(),
                url: "https://example.com/release".to_string(),
            };
            let out = ctrl.pet.execute_menu_action(MenuAction::InstallUpdate);
            assert!(out.install_update);
            ctrl.apply_outcome(out);
            assert!(host
                .calls
                .lock()
                .unwrap()
                .contains(&format!("open_url:{APP_RELEASES_URL}")));
            assert!(matches!(
                ctrl.pet.update_status,
                UpdateStatus::Available { .. }
            ));
            assert!(ctrl
                .pet
                .bubble
                .as_ref()
                .is_some_and(|b| b.text.contains("v0.5.11")));
        });
    }

    #[test]
    fn timer_cadences_follow_desktop() {
        with_controller("en_US", 2.75, 1080, 2200, |ctrl, _| {
            let now = Instant::now();
            let idle_left = ctrl.next_idle_at.saturating_duration_since(now);
            assert!(
                idle_left > Duration::from_secs(12),
                "idle_left={idle_left:?}"
            );
            let bubble_left = ctrl.bubble_deadline.expect("welcome bubble deadline");
            assert!(bubble_left.saturating_duration_since(now) < Duration::from_secs(7));

            let out = ctrl.pet.toggle_pomodoro(Some(25));
            ctrl.apply_outcome(out);
            assert!(ctrl.pet.pomodoro_end.is_some());
            ctrl.next_pomodoro_at = Instant::now();
            ctrl.tick();
            let pomo_left = ctrl
                .next_pomodoro_at
                .saturating_duration_since(Instant::now());
            assert!(
                pomo_left <= Duration::from_millis(1100),
                "pomodoro should tick every second while active: {pomo_left:?}"
            );
        });
    }
}
