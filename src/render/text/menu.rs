use super::primitives::{
    begin_card_pixmap, draw_buffer_glyphs, draw_circle, draw_filled_rounded, draw_m3_switch,
    draw_rounded_box, draw_rounded_stroke, scaled_rect, RoundRect,
};
use super::{CachedGraphic, CachedMenu, MenuHitTarget, MenuRenderInput, TextRenderer, SHADOW_PAD};
use crate::core::i18n::{format_about_update_status, format_pomo_tile_sub, ui_strings, Language};
use crate::core::pet::{MenuAction, SliderKind};
use crate::core::status::HwStatus;
use crate::core::update::{UpdateStatus, APP_AUTHOR, APP_REPO_SHORT, APP_VERSION};
use crate::render::theme::{self, col};
use cosmic_text::Weight;
use tiny_skia::{Color, Pixmap};

impl TextRenderer {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_menu_slider_row(
        &mut self,
        pixmap: &mut Pixmap,
        targets: &mut Vec<MenuHitTarget>,
        idx_counter: &mut usize,
        hovered_idx: Option<usize>,
        x0: f32,
        sy: f32,
        inner_w: f32,
        slider_h: f32,
        scale: f32,
        label: &str,
        val_txt: &str,
        ratio: f32,
        kind: SliderKind,
    ) {
        let bg = if hovered_idx == Some(*idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(pixmap, x0, sy, inner_w, slider_h, 14.0 * scale, bg);

        let (lb, _, _) = self.shape_text(
            label,
            11.5 * scale,
            15.0 * scale,
            inner_w - 70.0 * scale,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &lb,
            pixmap,
            x0 + 12.0 * scale,
            sy + 6.0 * scale,
            theme::TEXT_PRIMARY,
        );

        let (vb, vw, _) = self.shape_text(
            val_txt,
            11.0 * scale,
            15.0 * scale,
            60.0 * scale,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &vb,
            pixmap,
            x0 + inner_w - 12.0 * scale - vw,
            sy + 6.0 * scale,
            [125, 207, 255],
        );

        let track_x = x0 + 14.0 * scale;
        let track_w = inner_w - 28.0 * scale;
        let track_y = sy + 29.5 * scale;
        let track_h = 7.0 * scale;
        draw_filled_rounded(
            pixmap,
            track_x,
            track_y,
            track_w,
            track_h,
            3.5 * scale,
            col(theme::SLIDER_TRACK_BG),
        );

        let r = ratio.clamp(0.0, 1.0);
        let active_w = (track_w * r).max(track_h);
        draw_filled_rounded(
            pixmap,
            track_x,
            track_y,
            active_w,
            track_h,
            3.5 * scale,
            col(theme::SLIDER_TRACK_ACTIVE),
        );

        let thumb_x = track_x + track_w * r;
        let thumb_y = track_y + track_h * 0.5;
        draw_circle(pixmap, thumb_x, thumb_y, 7.5 * scale, col(theme::PRIMARY));
        draw_circle(
            pixmap,
            thumb_x,
            thumb_y,
            5.2 * scale,
            col(theme::SLIDER_THUMB),
        );

        targets.push(MenuHitTarget::Slider {
            rect: scaled_rect(x0, sy, inner_w, slider_h, scale),
            track_rect: scaled_rect(track_x, sy + 19.0 * scale, track_w, 24.0 * scale, scale),
            kind,
        });
        *idx_counter += 1;
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_menu_split_row(
        &mut self,
        pixmap: &mut Pixmap,
        targets: &mut Vec<MenuHitTarget>,
        idx_counter: &mut usize,
        hovered_idx: Option<usize>,
        x0: f32,
        y: f32,
        inner_w: f32,
        row_h: f32,
        scale: f32,
        label: &str,
        badge_txt: &str,
        switch_on: bool,
        open_action: MenuAction,
        toggle_action: MenuAction,
    ) {
        let right_w = 52.0 * scale;
        let seg_gap = 4.0 * scale;
        let left_w = inner_w - right_w - seg_gap;
        let left_bg = if hovered_idx == Some(*idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(pixmap, x0, y, left_w, row_h, 12.0 * scale, left_bg);

        let (bb, bw, _) = self.shape_text(
            badge_txt,
            10.0 * scale,
            14.0 * scale,
            82.0 * scale,
            Weight::BOLD,
        );
        let pill_w = (bw + 12.0 * scale).min(88.0 * scale);
        let pill_x = x0 + left_w - pill_w - 6.0 * scale;
        draw_filled_rounded(
            pixmap,
            pill_x,
            y + 7.0 * scale,
            pill_w,
            20.0 * scale,
            10.0 * scale,
            col(theme::PRIMARY_CONTAINER),
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &bb,
            pixmap,
            pill_x + 6.0 * scale,
            y + 10.0 * scale,
            [204, 210, 255],
        );

        let (lb, _, _) = self.shape_text(
            label,
            11.5 * scale,
            16.0 * scale,
            left_w - pill_w - 18.0 * scale,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &lb,
            pixmap,
            x0 + 10.0 * scale,
            y + 9.0 * scale,
            theme::TEXT_PRIMARY,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, y, left_w, row_h, scale),
            action: open_action,
        });
        *idx_counter += 1;

        let right_x = x0 + left_w + seg_gap;
        let right_bg = if hovered_idx == Some(*idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(pixmap, right_x, y, right_w, row_h, 12.0 * scale, right_bg);
        let sw_scale = scale * 0.90;
        draw_m3_switch(
            pixmap,
            right_x + (right_w - 38.0 * sw_scale) * 0.5,
            y + (row_h - 20.0 * sw_scale) * 0.5,
            switch_on,
            sw_scale,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(right_x, y, right_w, row_h, scale),
            action: toggle_action,
        });
        *idx_counter += 1;
    }

    pub(super) fn render_quick_actions(
        &mut self,
        input: &MenuRenderInput<'_>,
        status_pill: &str,
        scale: f32,
    ) -> CachedMenu {
        let shadow = SHADOW_PAD * scale;
        let card_w = 264.0 * scale;
        let pad = 12.0 * scale;
        let gap = 8.0 * scale;
        let radius = 22.0 * scale;

        let header_h = 28.0 * scale;
        let tile_w = (card_w - pad * 2.0 - gap) * 0.5;
        let tile_h = 54.0 * scale;
        let switch_h = 40.0 * scale;
        let bottom_h = 36.0 * scale;

        let card_h = pad
            + header_h
            + 10.0 * scale
            + tile_h * 2.0
            + gap
            + 10.0 * scale
            + switch_h
            + 10.0 * scale
            + bottom_h
            + pad;

        let (mut pixmap, logical_w, logical_h) = begin_card_pixmap(card_w, card_h, radius, scale);

        let x0 = shadow + pad;
        let mut cur_y = shadow + pad;

        let ui = ui_strings(input.lang);

        // 1. Header
        let (title_buf, _, _) = self.shape_text(
            ui.app_title,
            13.5 * scale,
            18.0 * scale,
            120.0 * scale,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &title_buf,
            &mut pixmap,
            x0 + 2.0 * scale,
            cur_y + 4.0 * scale,
            theme::TEXT_PRIMARY,
        );

        let (pill_buf, pill_tw, _) = self.shape_text(
            status_pill,
            11.0 * scale,
            15.0 * scale,
            145.0 * scale,
            Weight::MEDIUM,
        );
        let pill_w = pill_tw + 16.0 * scale;
        let pill_h = 22.0 * scale;
        let pill_x = shadow + card_w - pad - pill_w;
        let pill_y = cur_y + 3.0 * scale;
        draw_filled_rounded(
            &mut pixmap,
            pill_x,
            pill_y,
            pill_w,
            pill_h,
            11.0 * scale,
            col(theme::SURFACE_TONAL),
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &pill_buf,
            &mut pixmap,
            pill_x + 8.0 * scale,
            pill_y + 3.5 * scale,
            [125, 207, 255],
        );

        cur_y += header_h + 10.0 * scale;

        let mut targets = Vec::new();
        let mut idx_counter = 0usize;

        // 2. 2x2 Android QS Tonal Tiles
        let pom_sub = format_pomo_tile_sub(
            input.lang,
            input.pomodoro_rem_secs,
            input.config.pomodoro_mins,
        );
        let pom_active = input.pomodoro_rem_secs.is_some();

        let tiles: [(&str, &str, bool, MenuAction); 4] = [
            (
                ui.tile_sleep_title,
                ui.tile_sleep_sub,
                false,
                MenuAction::EnterStealth,
            ),
            (
                ui.tile_pose_title,
                ui.tile_pose_sub,
                false,
                MenuAction::RandomPose,
            ),
            (
                ui.tile_pomo_title,
                &pom_sub,
                pom_active,
                MenuAction::TogglePomodoro,
            ),
            (
                ui.tile_settings_title,
                ui.tile_settings_sub,
                false,
                MenuAction::OpenSettings,
            ),
        ];

        for (i, (title, sub, active, action)) in tiles.iter().enumerate() {
            let grid_col = (i % 2) as f32;
            let row = (i / 2) as f32;
            let tx = x0 + grid_col * (tile_w + gap);
            let ty = cur_y + row * (tile_h + gap);
            let hovered = input.hovered_idx == Some(idx_counter);

            let bg = match (*active, hovered) {
                (true, true) => col(theme::PRIMARY_CONTAINER_HOVER),
                (true, false) => col(theme::PRIMARY_CONTAINER),
                (false, true) => col(theme::SURFACE_TONAL_HOVER),
                (false, false) => col(theme::SURFACE_TONAL),
            };
            draw_filled_rounded(&mut pixmap, tx, ty, tile_w, tile_h, 16.0 * scale, bg);
            if *active {
                draw_rounded_stroke(
                    &mut pixmap,
                    RoundRect {
                        x: tx,
                        y: ty,
                        w: tile_w,
                        h: tile_h,
                        r: 16.0 * scale,
                    },
                    col(theme::PRIMARY),
                    1.2 * scale,
                );
            }

            let (tb, _, _) = self.shape_text(
                title,
                12.5 * scale,
                16.0 * scale,
                tile_w - 18.0 * scale,
                Weight::BOLD,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &tb,
                &mut pixmap,
                tx + 11.0 * scale,
                ty + 9.0 * scale,
                theme::TEXT_PRIMARY,
            );

            let (sb, _, _) = self.shape_text(
                sub,
                10.5 * scale,
                14.0 * scale,
                tile_w - 18.0 * scale,
                Weight::MEDIUM,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &sb,
                &mut pixmap,
                tx + 11.0 * scale,
                ty + 30.0 * scale,
                if *active {
                    [204, 210, 255]
                } else {
                    theme::TEXT_SECONDARY
                },
            );

            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(tx, ty, tile_w, tile_h, scale),
                action: *action,
            });
            idx_counter += 1;
        }

        cur_y += tile_h * 2.0 + gap + 10.0 * scale;

        // 3. Roast Switch Row
        let switch_w = card_w - pad * 2.0;
        let hovered = input.hovered_idx == Some(idx_counter);
        let row_bg = if hovered {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            x0,
            cur_y,
            switch_w,
            switch_h,
            14.0 * scale,
            row_bg,
        );
        let (rb, _, _) = self.shape_text(
            ui.row_roast,
            12.5 * scale,
            17.0 * scale,
            switch_w - 64.0 * scale,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &rb,
            &mut pixmap,
            x0 + 12.0 * scale,
            cur_y + 11.0 * scale,
            theme::TEXT_PRIMARY,
        );
        draw_m3_switch(
            &mut pixmap,
            x0 + switch_w - 50.0 * scale,
            cur_y + (switch_h - 22.0 * scale) * 0.5,
            !input.roast_disabled,
            scale,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, cur_y, switch_w, switch_h, scale),
            action: MenuAction::ToggleRoast,
        });
        idx_counter += 1;

        cur_y += switch_h + 10.0 * scale;

        // 4. Bottom Tonal Pills (归位 / 下班)
        let bottoms: [(&str, bool, MenuAction); 2] = [
            (ui.btn_reset, false, MenuAction::ResetPos),
            (ui.btn_quit, true, MenuAction::Quit),
        ];
        for (i, (label, is_danger, action)) in bottoms.iter().enumerate() {
            let bx = x0 + (i as f32) * (tile_w + gap);
            let bhov = input.hovered_idx == Some(idx_counter);
            let bg = match (*is_danger, bhov) {
                (true, true) => Color::from_rgba8(82, 38, 56, 240),
                (true, false) => Color::from_rgba8(54, 34, 48, 225),
                (false, true) => col(theme::SURFACE_TONAL_HOVER),
                (false, false) => col(theme::SURFACE_TONAL),
            };
            draw_filled_rounded(&mut pixmap, bx, cur_y, tile_w, bottom_h, 18.0 * scale, bg);
            let (lb, lw, _) = self.shape_text(
                label,
                12.5 * scale,
                17.0 * scale,
                tile_w - 16.0 * scale,
                Weight::BOLD,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &lb,
                &mut pixmap,
                bx + (tile_w - lw) * 0.5,
                cur_y + 9.0 * scale,
                if *is_danger {
                    [247, 150, 170]
                } else {
                    theme::TEXT_PRIMARY
                },
            );
            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(bx, cur_y, tile_w, bottom_h, scale),
                action: *action,
            });
            idx_counter += 1;
        }

        CachedMenu {
            graphic: CachedGraphic {
                pixmap,
                logical_w,
                logical_h,
            },
            targets,
        }
    }

    pub(super) fn render_settings(
        &mut self,
        input: &MenuRenderInput<'_>,
        scale: f32,
    ) -> CachedMenu {
        let ui = ui_strings(input.lang);
        let shadow = SHADOW_PAD * scale;
        let card_w = 272.0 * scale;
        let pad = 12.0 * scale;
        let radius = 22.0 * scale;

        let header_h = 30.0 * scale;
        let lang_row_h = 34.0 * scale;
        let slider_h = 46.0 * scale;
        let switch_h = 34.0 * scale;
        let gap = 6.0 * scale;

        let card_h = pad
            + header_h
            + 10.0 * scale
            + lang_row_h
            + gap
            + slider_h * 3.0
            + gap * 2.0
            + 10.0 * scale
            + switch_h * 9.0
            + gap * 8.0
            + pad;

        let (mut pixmap, logical_w, logical_h) = begin_card_pixmap(card_w, card_h, radius, scale);

        let x0 = shadow + pad;
        let inner_w = card_w - pad * 2.0;
        let mut cur_y = shadow + pad;
        let mut targets = Vec::new();
        let mut idx_counter = 0usize;

        // Header: Back | Settings | Reset
        let back_w = 66.0 * scale;
        let back_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            x0,
            cur_y,
            back_w,
            header_h,
            15.0 * scale,
            back_bg,
        );
        let (bb, bw, _) = self.shape_text(
            ui.btn_back,
            11.5 * scale,
            16.0 * scale,
            back_w,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &bb,
            &mut pixmap,
            x0 + (back_w - bw) * 0.5,
            cur_y + 7.0 * scale,
            theme::TEXT_PRIMARY,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, cur_y, back_w, header_h, scale),
            action: MenuAction::BackToQuickActions,
        });
        idx_counter += 1;

        let (ht, hw_t, _) = self.shape_text(
            ui.settings_title,
            13.0 * scale,
            18.0 * scale,
            110.0 * scale,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &ht,
            &mut pixmap,
            x0 + (inner_w - hw_t) * 0.5,
            cur_y + 6.0 * scale,
            theme::TEXT_PRIMARY,
        );

        let rst_w = 54.0 * scale;
        let rst_x = x0 + inner_w - rst_w;
        let rst_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            rst_x,
            cur_y,
            rst_w,
            header_h,
            15.0 * scale,
            rst_bg,
        );
        let (rb, rw, _) = self.shape_text(
            ui.btn_defaults,
            11.5 * scale,
            16.0 * scale,
            rst_w,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &rb,
            &mut pixmap,
            rst_x + (rst_w - rw) * 0.5,
            cur_y + 7.0 * scale,
            theme::TEXT_SECONDARY,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(rst_x, cur_y, rst_w, header_h, scale),
            action: MenuAction::ResetConfig,
        });
        idx_counter += 1;

        cur_y += header_h + 10.0 * scale;

        // Language cycle row
        let lang_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            x0,
            cur_y,
            inner_w,
            lang_row_h,
            12.0 * scale,
            lang_bg,
        );
        let (lb, _, _) = self.shape_text(
            ui.row_language,
            12.0 * scale,
            16.0 * scale,
            inner_w - 92.0 * scale,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &lb,
            &mut pixmap,
            x0 + 12.0 * scale,
            cur_y + 9.0 * scale,
            theme::TEXT_PRIMARY,
        );
        let (lvb, lvw, _) = self.shape_text(
            input.lang.native_name(),
            11.0 * scale,
            15.0 * scale,
            84.0 * scale,
            Weight::BOLD,
        );
        let badge_w = lvw + 16.0 * scale;
        let badge_x = x0 + inner_w - 10.0 * scale - badge_w;
        draw_filled_rounded(
            &mut pixmap,
            badge_x,
            cur_y + 6.0 * scale,
            badge_w,
            22.0 * scale,
            11.0 * scale,
            col(theme::PRIMARY_CONTAINER),
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &lvb,
            &mut pixmap,
            badge_x + 8.0 * scale,
            cur_y + 9.5 * scale,
            [204, 210, 255],
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, cur_y, inner_w, lang_row_h, scale),
            action: MenuAction::CycleLanguage,
        });
        idx_counter += 1;

        cur_y += lang_row_h + gap;

        // 3 Material 3 Sliders
        let sliders: [(&str, String, f32, SliderKind); 3] = [
            (
                ui.slider_scale,
                format!("{:.2}x", input.config.scale),
                (input.config.scale - 0.6) / (1.8 - 0.6),
                SliderKind::Scale,
            ),
            (
                ui.slider_normal_op,
                format!("{}%", (input.config.normal_opacity * 100.0).round() as i32),
                (input.config.normal_opacity - 0.40) / (1.0 - 0.40),
                SliderKind::NormalOpacity,
            ),
            (
                ui.slider_stealth_op,
                format!("{}%", (input.config.stealth_opacity * 100.0).round() as i32),
                (input.config.stealth_opacity - 0.15) / (0.70 - 0.15),
                SliderKind::StealthOpacity,
            ),
        ];

        for (i, (label, val_txt, ratio, kind)) in sliders.iter().enumerate() {
            let sy = cur_y + (i as f32) * (slider_h + gap);
            self.draw_menu_slider_row(
                &mut pixmap,
                &mut targets,
                &mut idx_counter,
                input.hovered_idx,
                x0,
                sy,
                inner_w,
                slider_h,
                scale,
                label,
                val_txt,
                *ratio,
                *kind,
            );
        }

        cur_y += slider_h * 3.0 + gap * 2.0 + 10.0 * scale;

        // 5 Material 3 Switches
        let switches: [(&str, bool, MenuAction); 5] = [
            (
                ui.sw_fullscreen,
                input.config.auto_hide_fullscreen,
                MenuAction::ToggleAutoHideFullscreen,
            ),
            (
                ui.sw_media_toast,
                input.config.media_toast,
                MenuAction::ToggleMediaToast,
            ),
            (
                ui.sw_late_night,
                input.config.late_night_care,
                MenuAction::ToggleLateNightCare,
            ),
            (
                ui.sw_animations,
                input.config.animations,
                MenuAction::ToggleAnimations,
            ),
            (
                ui.sw_autostart,
                input.autostart_enabled,
                MenuAction::ToggleAutostart,
            ),
        ];

        for (i, (label, on, action)) in switches.iter().enumerate() {
            let swy = cur_y + (i as f32) * (switch_h + gap);
            let bg = if input.hovered_idx == Some(idx_counter) {
                col(theme::SURFACE_TONAL_HOVER)
            } else {
                col(theme::SURFACE_TONAL)
            };
            draw_filled_rounded(&mut pixmap, x0, swy, inner_w, switch_h, 12.0 * scale, bg);
            let (lb, _, _) = self.shape_text(
                label,
                12.0 * scale,
                16.0 * scale,
                inner_w - 64.0 * scale,
                Weight::MEDIUM,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &lb,
                &mut pixmap,
                x0 + 12.0 * scale,
                swy + 9.0 * scale,
                theme::TEXT_PRIMARY,
            );
            draw_m3_switch(
                &mut pixmap,
                x0 + inner_w - 48.0 * scale,
                swy + (switch_h - 20.0 * scale) * 0.5,
                *on,
                scale * 0.92,
            );
            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(x0, swy, inner_w, switch_h, scale),
                action: *action,
            });
            idx_counter += 1;
        }

        // Row 5: Split Hardware Monitor row (left opens HwSettings, right toggles hw_monitor)
        let hw_badge_txt = if input.config.hw_monitor {
            format!(
                "{}°/{}% ▸",
                input.config.gpu_alert_temp, input.config.ram_alert_pct
            )
        } else {
            format!("{} ▸", ui.badge_off)
        };
        self.draw_menu_split_row(
            &mut pixmap,
            &mut targets,
            &mut idx_counter,
            input.hovered_idx,
            x0,
            cur_y + 5.0 * (switch_h + gap),
            inner_w,
            switch_h,
            scale,
            ui.sw_hw_monitor,
            &hw_badge_txt,
            input.config.hw_monitor,
            MenuAction::OpenHwSettings,
            MenuAction::ToggleHwMonitor,
        );

        // Row 7: Split AI Companion row (left opens AiSettings, right toggles AI switch)
        let ai_badge_txt = if input.config.ai.is_configured() {
            format!("{} ▸", input.config.ai.provider_label(input.lang))
        } else {
            format!("{} ▸", ui.badge_configure)
        };
        self.draw_menu_split_row(
            &mut pixmap,
            &mut targets,
            &mut idx_counter,
            input.hovered_idx,
            x0,
            cur_y + 6.0 * (switch_h + gap),
            inner_w,
            switch_h,
            scale,
            ui.sw_ai,
            &ai_badge_txt,
            input.config.ai.enabled,
            MenuAction::OpenAiSettings,
            MenuAction::ToggleAi,
        );

        // Row 8: Character Packs & Personas
        let packs_y = cur_y + 7.0 * (switch_h + gap);
        let packs_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            x0,
            packs_y,
            inner_w,
            switch_h,
            12.0 * scale,
            packs_bg,
        );
        let pk_badge = format!("{} ▸", input.config.active_pack);
        let (pkb, pkw, _) = self.shape_text(
            &pk_badge,
            10.0 * scale,
            14.0 * scale,
            104.0 * scale,
            Weight::BOLD,
        );
        let pk_pill_w = (pkw + 14.0 * scale).min(108.0 * scale);
        let pk_pill_x = x0 + inner_w - pk_pill_w - 8.0 * scale;
        draw_filled_rounded(
            &mut pixmap,
            pk_pill_x,
            packs_y + 7.0 * scale,
            pk_pill_w,
            20.0 * scale,
            10.0 * scale,
            col(theme::PRIMARY_CONTAINER),
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &pkb,
            &mut pixmap,
            pk_pill_x + ((pk_pill_w - pkw) * 0.5).max(4.0 * scale),
            packs_y + 10.0 * scale,
            [204, 210, 255],
        );
        let (pkl, _, _) = self.shape_text(
            ui.row_packs,
            11.5 * scale,
            16.0 * scale,
            inner_w - pk_pill_w - 22.0 * scale,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &pkl,
            &mut pixmap,
            x0 + 12.0 * scale,
            packs_y + 9.0 * scale,
            theme::TEXT_PRIMARY,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, packs_y, inner_w, switch_h, scale),
            action: MenuAction::OpenPacks,
        });
        idx_counter += 1;

        // Row 9: About & Update check
        let about_y = cur_y + 8.0 * (switch_h + gap);
        let about_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            x0,
            about_y,
            inner_w,
            switch_h,
            12.0 * scale,
            about_bg,
        );
        let has_update = matches!(input.update_status, UpdateStatus::Available { .. });
        let ab_badge = if has_update {
            format!("{} ▸", ui.badge_update_new)
        } else {
            format!("v{APP_VERSION} ▸")
        };
        let (abb, abw, _) = self.shape_text(
            &ab_badge,
            10.0 * scale,
            14.0 * scale,
            90.0 * scale,
            Weight::BOLD,
        );
        let ab_pill_w = (abw + 14.0 * scale).min(96.0 * scale);
        let ab_pill_x = x0 + inner_w - ab_pill_w - 8.0 * scale;
        draw_filled_rounded(
            &mut pixmap,
            ab_pill_x,
            about_y + 7.0 * scale,
            ab_pill_w,
            20.0 * scale,
            10.0 * scale,
            if has_update {
                col([247, 118, 142, 68])
            } else {
                col(theme::PRIMARY_CONTAINER)
            },
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &abb,
            &mut pixmap,
            ab_pill_x + ((ab_pill_w - abw) * 0.5).max(4.0 * scale),
            about_y + 10.0 * scale,
            if has_update {
                [255, 168, 184]
            } else {
                [204, 210, 255]
            },
        );
        let (abl, _, _) = self.shape_text(
            ui.row_about,
            11.5 * scale,
            16.0 * scale,
            inner_w - ab_pill_w - 22.0 * scale,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &abl,
            &mut pixmap,
            x0 + 12.0 * scale,
            about_y + 9.0 * scale,
            theme::TEXT_PRIMARY,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, about_y, inner_w, switch_h, scale),
            action: MenuAction::OpenAbout,
        });

        CachedMenu {
            graphic: CachedGraphic {
                pixmap,
                logical_w,
                logical_h,
            },
            targets,
        }
    }

    pub(super) fn render_hw_settings(
        &mut self,
        input: &MenuRenderInput<'_>,
        scale: f32,
    ) -> CachedMenu {
        let ui = ui_strings(input.lang);
        let cfg = input.config;
        let shadow = SHADOW_PAD * scale;
        let card_w = 272.0 * scale;
        let pad = 12.0 * scale;
        let radius = 22.0 * scale;

        let header_h = 30.0 * scale;
        let row_h = 34.0 * scale;
        let slider_h = 44.0 * scale;
        let chip_h = 30.0 * scale;
        let gap = 6.0 * scale;

        let card_h = pad
            + header_h
            + 10.0 * scale
            + row_h
            + 8.0 * scale
            + slider_h * 4.0
            + gap * 3.0
            + 8.0 * scale
            + chip_h
            + pad;

        let (mut pixmap, logical_w, logical_h) = begin_card_pixmap(card_w, card_h, radius, scale);

        let x0 = shadow + pad;
        let inner_w = card_w - pad * 2.0;
        let mut cur_y = shadow + pad;
        let mut targets = Vec::new();
        let mut idx_counter = 0usize;

        // Header: Back | Hardware Monitor | Reset
        let back_w = 66.0 * scale;
        let back_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            x0,
            cur_y,
            back_w,
            header_h,
            15.0 * scale,
            back_bg,
        );
        let (bb, bw, _) = self.shape_text(
            ui.btn_back,
            11.5 * scale,
            16.0 * scale,
            back_w,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &bb,
            &mut pixmap,
            x0 + (back_w - bw) * 0.5,
            cur_y + 7.0 * scale,
            theme::TEXT_PRIMARY,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, cur_y, back_w, header_h, scale),
            action: MenuAction::OpenSettings,
        });
        idx_counter += 1;

        let (ht, hw_t, _) = self.shape_text(
            ui.hw_settings_title,
            12.5 * scale,
            18.0 * scale,
            118.0 * scale,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &ht,
            &mut pixmap,
            x0 + (inner_w - hw_t) * 0.5,
            cur_y + 6.0 * scale,
            theme::TEXT_PRIMARY,
        );

        let rst_w = 52.0 * scale;
        let rst_x = x0 + inner_w - rst_w;
        let rst_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            rst_x,
            cur_y,
            rst_w,
            header_h,
            15.0 * scale,
            rst_bg,
        );
        let (rb, rw, _) = self.shape_text(
            ui.btn_defaults,
            11.0 * scale,
            16.0 * scale,
            rst_w,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &rb,
            &mut pixmap,
            rst_x + (rst_w - rw) * 0.5,
            cur_y + 7.0 * scale,
            theme::TEXT_SECONDARY,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(rst_x, cur_y, rst_w, header_h, scale),
            action: MenuAction::ResetHwConfig,
        });
        idx_counter += 1;

        cur_y += header_h + 10.0 * scale;

        // Row 1: Live telemetry + Master Switch
        let live_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            x0,
            cur_y,
            inner_w,
            row_h,
            12.0 * scale,
            live_bg,
        );
        let live_txt = if !cfg.hw_monitor {
            ui.hw_status_off.to_string()
        } else {
            let mut parts = Vec::new();
            if let Some(g) = input.hw.gpu_temp {
                parts.push(format!("GPU {g}°C"));
            }
            if let Some(c) = input.hw.cpu_temp {
                parts.push(format!("CPU {c}°C"));
            }
            if let Some(r) = input.hw.ram_pct {
                parts.push(format!("RAM {r}%"));
            }
            if parts.is_empty() {
                ui.hw_status_waiting.to_string()
            } else {
                parts.join(" · ")
            }
        };
        let (lb, _, _) = self.shape_text(
            &live_txt,
            11.5 * scale,
            16.0 * scale,
            inner_w - 60.0 * scale,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &lb,
            &mut pixmap,
            x0 + 12.0 * scale,
            cur_y + 9.0 * scale,
            if cfg.hw_monitor {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            },
        );
        draw_m3_switch(
            &mut pixmap,
            x0 + inner_w - 48.0 * scale,
            cur_y + (row_h - 20.0 * scale) * 0.5,
            cfg.hw_monitor,
            scale * 0.92,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, cur_y, inner_w, row_h, scale),
            action: MenuAction::ToggleHwMonitor,
        });
        idx_counter += 1;

        cur_y += row_h + 8.0 * scale;

        // 4 Sliders: GPU temp, RAM pct, Poll interval, Alert cooldown
        let sliders: [(&str, String, f32, SliderKind); 4] = [
            (
                ui.hw_slider_gpu_temp,
                format!("{}°C", cfg.gpu_alert_temp),
                ((cfg.gpu_alert_temp as f32) - 55.0) / 50.0,
                SliderKind::GpuAlertTemp,
            ),
            (
                ui.hw_slider_ram_pct,
                format!("{}%", cfg.ram_alert_pct),
                ((cfg.ram_alert_pct as f32) - 50.0) / 49.0,
                SliderKind::RamAlertPct,
            ),
            (
                ui.hw_slider_poll,
                format!("{}s", cfg.hw_poll_sec),
                ((cfg.hw_poll_sec as f32) - 5.0) / 115.0,
                SliderKind::HwPollSec,
            ),
            (
                ui.hw_slider_cooldown,
                format!("{}m", cfg.hw_alert_cooldown_sec / 60),
                ((cfg.hw_alert_cooldown_sec as f32) - 60.0) / 3540.0,
                SliderKind::HwAlertCooldown,
            ),
        ];

        for (i, (label, val_txt, ratio, kind)) in sliders.iter().enumerate() {
            let sy = cur_y + (i as f32) * (slider_h + gap);
            self.draw_menu_slider_row(
                &mut pixmap,
                &mut targets,
                &mut idx_counter,
                input.hovered_idx,
                x0,
                sy,
                inner_w,
                slider_h,
                scale,
                label,
                val_txt,
                *ratio,
                *kind,
            );
        }

        cur_y += slider_h * 4.0 + gap * 3.0 + 8.0 * scale;

        // Bottom 2 alert toggle chips: GPU Alert | RAM Alert
        let chip_w = (inner_w - gap) * 0.5;
        let chips: [(&str, bool, MenuAction); 2] = [
            (
                ui.hw_chip_gpu_alert,
                cfg.hw_gpu_alert,
                MenuAction::ToggleHwGpuAlert,
            ),
            (
                ui.hw_chip_ram_alert,
                cfg.hw_ram_alert,
                MenuAction::ToggleHwRamAlert,
            ),
        ];
        for (i, (label, active, action)) in chips.iter().enumerate() {
            let cx = x0 + (i as f32) * (chip_w + gap);
            let hovered = input.hovered_idx == Some(idx_counter);
            let bg = match (*active, hovered) {
                (true, true) => col(theme::PRIMARY),
                (true, false) => col(theme::PRIMARY_CONTAINER),
                (false, true) => col(theme::SURFACE_TONAL_HOVER),
                (false, false) => col(theme::SURFACE_TONAL),
            };
            let fg = if *active {
                [230, 236, 255]
            } else {
                theme::TEXT_SECONDARY
            };
            draw_filled_rounded(&mut pixmap, cx, cur_y, chip_w, chip_h, 11.0 * scale, bg);
            let (cb, cw, _) = self.shape_text(
                label,
                11.5 * scale,
                16.0 * scale,
                chip_w - 8.0 * scale,
                if *active {
                    Weight::BOLD
                } else {
                    Weight::MEDIUM
                },
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &cb,
                &mut pixmap,
                cx + (chip_w - cw) * 0.5,
                cur_y + 7.0 * scale,
                fg,
            );
            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(cx, cur_y, chip_w, chip_h, scale),
                action: *action,
            });
            idx_counter += 1;
        }

        CachedMenu {
            graphic: CachedGraphic {
                pixmap,
                logical_w,
                logical_h,
            },
            targets,
        }
    }

    pub(super) fn render_about(&mut self, input: &MenuRenderInput<'_>, scale: f32) -> CachedMenu {
        let ui = ui_strings(input.lang);
        let shadow = SHADOW_PAD * scale;
        let card_w = 272.0 * scale;
        let pad = 12.0 * scale;
        let radius = 22.0 * scale;

        let header_h = 30.0 * scale;
        let hero_h = 54.0 * scale;
        let row_h = 34.0 * scale;
        let status_h = 38.0 * scale;
        let gap = 6.0 * scale;

        let card_h = pad
            + header_h
            + 10.0 * scale
            + hero_h
            + gap
            + row_h * 2.0
            + gap * 2.0
            + status_h
            + gap
            + row_h
            + pad;

        let (mut pixmap, logical_w, logical_h) = begin_card_pixmap(card_w, card_h, radius, scale);

        let x0 = shadow + pad;
        let inner_w = card_w - pad * 2.0;
        let mut cur_y = shadow + pad;
        let mut targets = Vec::new();
        let mut idx_counter = 0usize;

        // 0. Header: Back | About
        let back_w = 66.0 * scale;
        let back_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            x0,
            cur_y,
            back_w,
            header_h,
            15.0 * scale,
            back_bg,
        );
        let (bb, bw, _) = self.shape_text(
            ui.btn_back,
            11.5 * scale,
            16.0 * scale,
            back_w,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &bb,
            &mut pixmap,
            x0 + (back_w - bw) * 0.5,
            cur_y + 7.0 * scale,
            theme::TEXT_PRIMARY,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, cur_y, back_w, header_h, scale),
            action: MenuAction::OpenSettings,
        });
        idx_counter += 1;

        let title_area_x = x0 + back_w + 6.0 * scale;
        let (ht, hw_t, _) = self.shape_text(
            ui.about_title,
            12.5 * scale,
            18.0 * scale,
            inner_w - back_w - 6.0 * scale,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &ht,
            &mut pixmap,
            (x0 + (inner_w - hw_t) * 0.5).max(title_area_x),
            cur_y + 6.0 * scale,
            theme::TEXT_PRIMARY,
        );
        cur_y += header_h + 10.0 * scale;

        // Hero card: App name + version pill + tagline
        draw_filled_rounded(
            &mut pixmap,
            x0,
            cur_y,
            inner_w,
            hero_h,
            14.0 * scale,
            col(theme::SURFACE_TONAL),
        );
        let ver_txt = format!("v{APP_VERSION}");
        let (vb, vw, _) = self.shape_text(
            &ver_txt,
            10.5 * scale,
            15.0 * scale,
            68.0 * scale,
            Weight::BOLD,
        );
        let vp_w = vw + 14.0 * scale;
        let vp_x = x0 + inner_w - vp_w - 10.0 * scale;
        draw_filled_rounded(
            &mut pixmap,
            vp_x,
            cur_y + 10.0 * scale,
            vp_w,
            20.0 * scale,
            10.0 * scale,
            col(theme::PRIMARY_CONTAINER),
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &vb,
            &mut pixmap,
            vp_x + 7.0 * scale,
            cur_y + 12.5 * scale,
            [204, 210, 255],
        );
        let (nb, _, _) = self.shape_text(
            "🐾 Hakimi Pet",
            13.5 * scale,
            18.0 * scale,
            vp_x - x0 - 16.0 * scale,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &nb,
            &mut pixmap,
            x0 + 12.0 * scale,
            cur_y + 9.0 * scale,
            theme::TEXT_PRIMARY,
        );
        let (tg, _, _) = self.shape_text(
            ui.about_tagline,
            10.5 * scale,
            14.0 * scale,
            inner_w - 24.0 * scale,
            Weight::NORMAL,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &tg,
            &mut pixmap,
            x0 + 12.0 * scale,
            cur_y + 32.0 * scale,
            theme::TEXT_SECONDARY,
        );
        cur_y += hero_h + gap;

        // Author row (static)
        draw_filled_rounded(
            &mut pixmap,
            x0,
            cur_y,
            inner_w,
            row_h,
            12.0 * scale,
            col(theme::SURFACE_TONAL),
        );
        let (al, _, _) = self.shape_text(
            ui.about_author,
            11.5 * scale,
            16.0 * scale,
            96.0 * scale,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &al,
            &mut pixmap,
            x0 + 12.0 * scale,
            cur_y + 9.0 * scale,
            theme::TEXT_PRIMARY,
        );
        let (avb, avw, _) = self.shape_text(
            APP_AUTHOR,
            11.5 * scale,
            16.0 * scale,
            120.0 * scale,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &avb,
            &mut pixmap,
            x0 + inner_w - avw - 12.0 * scale,
            cur_y + 9.0 * scale,
            [125, 207, 255],
        );
        cur_y += row_h + gap;

        // 1. Repo row (clickable -> OpenRepoUrl)
        let repo_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            x0,
            cur_y,
            inner_w,
            row_h,
            12.0 * scale,
            repo_bg,
        );
        let (rl, _, _) = self.shape_text(
            ui.about_repo,
            11.5 * scale,
            16.0 * scale,
            84.0 * scale,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &rl,
            &mut pixmap,
            x0 + 12.0 * scale,
            cur_y + 9.0 * scale,
            theme::TEXT_PRIMARY,
        );
        let repo_pill_txt = format!("{APP_REPO_SHORT} ↗");
        let (rpb, rpw, _) = self.shape_text(
            &repo_pill_txt,
            10.0 * scale,
            14.0 * scale,
            148.0 * scale,
            Weight::BOLD,
        );
        let rpill_w = (rpw + 12.0 * scale).min(156.0 * scale);
        let rpill_x = x0 + inner_w - rpill_w - 8.0 * scale;
        draw_filled_rounded(
            &mut pixmap,
            rpill_x,
            cur_y + 7.0 * scale,
            rpill_w,
            20.0 * scale,
            10.0 * scale,
            col(theme::PRIMARY_CONTAINER),
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &rpb,
            &mut pixmap,
            rpill_x + ((rpill_w - rpw) * 0.5).max(4.0 * scale),
            cur_y + 10.0 * scale,
            [204, 210, 255],
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, cur_y, inner_w, row_h, scale),
            action: MenuAction::OpenRepoUrl,
        });
        idx_counter += 1;
        cur_y += row_h + gap;

        // 2. Update status banner
        let is_avail = matches!(input.update_status, UpdateStatus::Available { .. });
        let is_busy = matches!(
            input.update_status,
            UpdateStatus::Checking
                | UpdateStatus::Updating { .. }
                | UpdateStatus::Restarting { .. }
        );
        let status_action = if is_avail || is_busy {
            MenuAction::InstallUpdate
        } else {
            MenuAction::CheckUpdate
        };
        let (st_bg, st_fg) = match input.update_status {
            UpdateStatus::UpToDate { .. } | UpdateStatus::Restarting { .. } => {
                (col([40, 62, 54, 235]), [158, 206, 106])
            }
            UpdateStatus::Available { .. } => (col([76, 42, 58, 235]), [255, 168, 184]),
            UpdateStatus::Checking | UpdateStatus::Updating { .. } => {
                (col(theme::PRIMARY_CONTAINER), [125, 207, 255])
            }
            UpdateStatus::Idle | UpdateStatus::Error(_) => {
                (col(theme::SURFACE_TONAL), theme::TEXT_SECONDARY)
            }
        };
        let st_fill = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            st_bg
        };
        draw_filled_rounded(
            &mut pixmap,
            x0,
            cur_y,
            inner_w,
            status_h,
            12.0 * scale,
            st_fill,
        );
        let status_txt = format_about_update_status(input.lang, input.update_status, APP_VERSION);
        let (stb, stw, _) = self.shape_text(
            &status_txt,
            10.5 * scale,
            15.0 * scale,
            inner_w - 18.0 * scale,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &stb,
            &mut pixmap,
            x0 + ((inner_w - stw) * 0.5).max(8.0 * scale),
            cur_y + 11.5 * scale,
            st_fg,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, cur_y, inner_w, status_h, scale),
            action: status_action,
        });
        idx_counter += 1;
        cur_y += status_h + gap;

        // 3 & 4. Bottom buttons: Check/Install Update | Releases
        let half_w = (inner_w - gap) * 0.5;
        let primary_btn = if is_avail {
            (ui.btn_install_update, MenuAction::InstallUpdate, true)
        } else {
            (ui.btn_check_update, MenuAction::CheckUpdate, true)
        };
        let buttons: [(&str, MenuAction, bool); 2] = [
            primary_btn,
            (ui.btn_open_releases, MenuAction::OpenReleaseUrl, false),
        ];
        for (i, (label, act, primary)) in buttons.iter().enumerate() {
            let bx = x0 + (i as f32) * (half_w + gap);
            let hovered = input.hovered_idx == Some(idx_counter);
            let bg = match (*primary, hovered) {
                (true, true) => col(theme::PRIMARY),
                (true, false) => col(theme::PRIMARY_CONTAINER),
                (false, true) => col(theme::SURFACE_TONAL_HOVER),
                (false, false) => col(theme::SURFACE_TONAL),
            };
            let fg = if *primary {
                if hovered {
                    [22, 24, 38]
                } else {
                    [214, 222, 255]
                }
            } else {
                theme::TEXT_PRIMARY
            };
            draw_filled_rounded(&mut pixmap, bx, cur_y, half_w, row_h, 12.0 * scale, bg);
            let (bt, btw, _) = self.shape_text(
                label,
                11.0 * scale,
                15.0 * scale,
                half_w - 8.0 * scale,
                Weight::BOLD,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &bt,
                &mut pixmap,
                bx + ((half_w - btw) * 0.5).max(4.0 * scale),
                cur_y + 9.5 * scale,
                fg,
            );
            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(bx, cur_y, half_w, row_h, scale),
                action: *act,
            });
            idx_counter += 1;
        }

        CachedMenu {
            graphic: CachedGraphic {
                pixmap,
                logical_w,
                logical_h,
            },
            targets,
        }
    }

    pub(super) fn render_packs(&mut self, input: &MenuRenderInput<'_>, scale: f32) -> CachedMenu {
        let ui = ui_strings(input.lang);
        let shadow = SHADOW_PAD * scale;
        let card_w = 272.0 * scale;
        let pad = 12.0 * scale;
        let radius = 22.0 * scale;

        let header_h = 30.0 * scale;
        let item_h = 40.0 * scale;
        let hint_h = if input.pack_status_hint.is_some() {
            28.0 * scale
        } else {
            0.0
        };
        let btn_h = 34.0 * scale;
        let gap = 6.0 * scale;
        let max_rows = input.discovered_packs.len().clamp(1, 7);

        let card_h = pad
            + header_h
            + 10.0 * scale
            + item_h * (max_rows as f32)
            + gap * ((max_rows.saturating_sub(1)) as f32)
            + if hint_h > 0.0 { gap + hint_h } else { 0.0 }
            + 10.0 * scale
            + btn_h
            + gap
            + btn_h
            + pad;

        let (mut pixmap, logical_w, logical_h) = begin_card_pixmap(card_w, card_h, radius, scale);
        let x0 = shadow + pad;
        let inner_w = card_w - pad * 2.0;
        let mut cur_y = shadow + pad;
        let mut targets = Vec::new();
        let mut idx_counter = 0usize;

        // Header: Back | Packs | Reload
        let back_w = 62.0 * scale;
        let reload_w = 66.0 * scale;
        let back_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            x0,
            cur_y,
            back_w,
            header_h,
            15.0 * scale,
            back_bg,
        );
        let (bb, bw, _) = self.shape_text(
            ui.btn_back,
            11.0 * scale,
            15.0 * scale,
            back_w,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &bb,
            &mut pixmap,
            x0 + (back_w - bw) * 0.5,
            cur_y + 7.5 * scale,
            theme::TEXT_PRIMARY,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, cur_y, back_w, header_h, scale),
            action: MenuAction::OpenSettings,
        });
        idx_counter += 1;

        let reload_x = x0 + inner_w - reload_w;
        let reload_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            reload_x,
            cur_y,
            reload_w,
            header_h,
            15.0 * scale,
            reload_bg,
        );
        let (rb, rw, _) = self.shape_text(
            ui.btn_reload_packs,
            10.5 * scale,
            15.0 * scale,
            reload_w,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &rb,
            &mut pixmap,
            reload_x + (reload_w - rw) * 0.5,
            cur_y + 7.5 * scale,
            theme::TEXT_PRIMARY,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(reload_x, cur_y, reload_w, header_h, scale),
            action: MenuAction::ReloadPacks,
        });
        idx_counter += 1;

        let title_w = inner_w - back_w - reload_w - 8.0 * scale;
        let (ht, htw, _) = self.shape_text(
            ui.packs_title,
            12.0 * scale,
            17.0 * scale,
            title_w,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &ht,
            &mut pixmap,
            x0 + back_w + 4.0 * scale + ((title_w - htw) * 0.5).max(0.0),
            cur_y + 6.5 * scale,
            theme::TEXT_PRIMARY,
        );
        cur_y += header_h + 10.0 * scale;

        // Pack list
        for (i, pack) in input.discovered_packs.iter().take(max_rows).enumerate() {
            let selected = pack.id == input.config.active_pack;
            let hovered = input.hovered_idx == Some(idx_counter);
            let bg = match (selected, pack.valid, hovered) {
                (true, true, true) => col(theme::PRIMARY),
                (true, true, false) => col(theme::PRIMARY_CONTAINER),
                (_, false, true) => col([247, 118, 142, 68]),
                (_, false, false) => col([247, 118, 142, 36]),
                (false, true, true) => col(theme::SURFACE_TONAL_HOVER),
                (false, true, false) => col(theme::SURFACE_TONAL),
            };
            if selected && pack.valid {
                draw_rounded_box(
                    &mut pixmap,
                    RoundRect {
                        x: x0,
                        y: cur_y,
                        w: inner_w,
                        h: item_h,
                        r: 12.0 * scale,
                    },
                    bg,
                    col(theme::PRIMARY),
                    1.2 * scale,
                );
            } else {
                draw_filled_rounded(&mut pixmap, x0, cur_y, inner_w, item_h, 12.0 * scale, bg);
            }

            let fg_t = if selected && hovered && pack.valid {
                [22, 24, 38]
            } else if selected && pack.valid {
                [214, 222, 255]
            } else if !pack.valid {
                [255, 168, 184]
            } else {
                theme::TEXT_PRIMARY
            };
            let fg_s = if selected && hovered && pack.valid {
                [38, 42, 64]
            } else {
                theme::TEXT_SECONDARY
            };

            let badge = if !pack.valid {
                Some((ui.badge_invalid, [247, 118, 142, 72], [255, 168, 184]))
            } else if pack.is_builtin {
                Some((ui.badge_builtin, theme::PRIMARY_CONTAINER, [204, 210, 255]))
            } else {
                None
            };
            let badge_reserve = if badge.is_some() { 54.0 * scale } else { 0.0 };
            if let Some((bt, bbg, bfg)) = badge {
                let (bbuf, bbw, _) =
                    self.shape_text(bt, 9.5 * scale, 13.0 * scale, 52.0 * scale, Weight::BOLD);
                let pw = (bbw + 12.0 * scale).min(56.0 * scale);
                let px = x0 + inner_w - pw - 8.0 * scale;
                draw_filled_rounded(
                    &mut pixmap,
                    px,
                    cur_y + 11.0 * scale,
                    pw,
                    18.0 * scale,
                    9.0 * scale,
                    col(bbg),
                );
                draw_buffer_glyphs(
                    &mut self.font_system,
                    &mut self.swash_cache,
                    &bbuf,
                    &mut pixmap,
                    px + ((pw - bbw) * 0.5).max(3.0 * scale),
                    cur_y + 13.5 * scale,
                    bfg,
                );
            }

            let title_txt = if selected {
                format!("✓ {}", pack.name)
            } else {
                pack.name.clone()
            };
            let (tb, _, _) = self.shape_text(
                &title_txt,
                11.5 * scale,
                15.0 * scale,
                inner_w - badge_reserve - 20.0 * scale,
                Weight::BOLD,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &tb,
                &mut pixmap,
                x0 + 10.0 * scale,
                cur_y + 6.0 * scale,
                fg_t,
            );

            let sub_txt = if let Some(err) = pack.error.as_deref() {
                err.to_string()
            } else if pack.version.is_empty() {
                pack.id.clone()
            } else {
                format!("{} · v{}", pack.id, pack.version)
            };
            let (sb, _, _) = self.shape_text(
                &sub_txt,
                9.5 * scale,
                13.0 * scale,
                inner_w - badge_reserve - 20.0 * scale,
                Weight::NORMAL,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &sb,
                &mut pixmap,
                x0 + 10.0 * scale,
                cur_y + 22.0 * scale,
                fg_s,
            );

            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(x0, cur_y, inner_w, item_h, scale),
                action: MenuAction::SelectPack(i),
            });
            idx_counter += 1;
            cur_y += item_h + gap;
        }

        if let Some(hint) = input.pack_status_hint {
            draw_filled_rounded(
                &mut pixmap,
                x0,
                cur_y,
                inner_w,
                hint_h,
                10.0 * scale,
                col(theme::SURFACE_TONAL),
            );
            let (hb, _, _) = self.shape_text(
                hint,
                10.0 * scale,
                14.0 * scale,
                inner_w - 16.0 * scale,
                Weight::MEDIUM,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &hb,
                &mut pixmap,
                x0 + 8.0 * scale,
                cur_y + 7.0 * scale,
                theme::TEXT_SECONDARY,
            );
            cur_y += hint_h + gap;
        }

        cur_y += 4.0 * scale;
        // Import .zip pack button
        let import_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::PRIMARY_CONTAINER_HOVER)
        } else {
            col(theme::PRIMARY_CONTAINER)
        };
        draw_filled_rounded(
            &mut pixmap,
            x0,
            cur_y,
            inner_w,
            btn_h,
            12.0 * scale,
            import_bg,
        );
        let (ib, ibw, _) = self.shape_text(
            ui.btn_import_pack_zip,
            11.0 * scale,
            15.0 * scale,
            inner_w - 16.0 * scale,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &ib,
            &mut pixmap,
            x0 + ((inner_w - ibw) * 0.5).max(6.0 * scale),
            cur_y + 9.5 * scale,
            theme::TEXT_PRIMARY,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, cur_y, inner_w, btn_h, scale),
            action: MenuAction::ImportPackZip,
        });
        idx_counter += 1;
        cur_y += btn_h + gap;

        if input.confirm_clear_pack_memory {
            let half_w = (inner_w - gap) * 0.5;
            let btns = [
                (
                    ui.btn_confirm_clear,
                    MenuAction::ClearPackMemory,
                    [247, 118, 142, 68],
                    [255, 168, 184],
                ),
                (
                    ui.btn_cancel,
                    MenuAction::CancelClearPackMemory,
                    theme::SURFACE_TONAL,
                    theme::TEXT_PRIMARY,
                ),
            ];
            for (bi, (label, act, bg_c, fg_c)) in btns.iter().enumerate() {
                let bx = x0 + (bi as f32) * (half_w + gap);
                let bg = if input.hovered_idx == Some(idx_counter) {
                    col(theme::SURFACE_TONAL_HOVER)
                } else {
                    col(*bg_c)
                };
                draw_filled_rounded(&mut pixmap, bx, cur_y, half_w, btn_h, 12.0 * scale, bg);
                let (bt, btw, _) = self.shape_text(
                    label,
                    10.5 * scale,
                    14.0 * scale,
                    half_w - 8.0 * scale,
                    Weight::BOLD,
                );
                draw_buffer_glyphs(
                    &mut self.font_system,
                    &mut self.swash_cache,
                    &bt,
                    &mut pixmap,
                    bx + ((half_w - btw) * 0.5).max(4.0 * scale),
                    cur_y + 10.0 * scale,
                    *fg_c,
                );
                targets.push(MenuHitTarget::Click {
                    rect: scaled_rect(bx, cur_y, half_w, btn_h, scale),
                    action: *act,
                });
                idx_counter += 1;
            }
        } else {
            let bg = if input.hovered_idx == Some(idx_counter) {
                col([247, 118, 142, 68])
            } else {
                col(theme::SURFACE_TONAL)
            };
            draw_filled_rounded(&mut pixmap, x0, cur_y, inner_w, btn_h, 12.0 * scale, bg);
            let (bt, btw, _) = self.shape_text(
                ui.btn_reset_pack_memory,
                11.0 * scale,
                15.0 * scale,
                inner_w - 16.0 * scale,
                Weight::MEDIUM,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &bt,
                &mut pixmap,
                x0 + ((inner_w - btw) * 0.5).max(6.0 * scale),
                cur_y + 9.5 * scale,
                [255, 168, 184],
            );
            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(x0, cur_y, inner_w, btn_h, scale),
                action: MenuAction::ClearPackMemory,
            });
        }

        CachedMenu {
            graphic: CachedGraphic {
                pixmap,
                logical_w,
                logical_h,
            },
            targets,
        }
    }
}

pub(super) fn format_status_pill(
    lang: Language,
    hw: &HwStatus,
    media_playing: bool,
    pom_rem: Option<u64>,
) -> String {
    if let Some(rem) = pom_rem {
        return format!("🍅 {:02}:{:02}", rem / 60, rem % 60);
    }
    if media_playing {
        return ui_strings(lang).status_playing.to_string();
    }
    match (hw.gpu_temp.or(hw.cpu_temp), hw.ram_pct) {
        (Some(t), Some(r)) => format!("{t}°C · {r}%"),
        (Some(t), None) => format!("{t}°C"),
        (None, Some(r)) => format!("RAM {r}%"),
        (None, None) => ui_strings(lang).status_idle.to_string(),
    }
}
