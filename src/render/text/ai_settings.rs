use super::primitives::{
    begin_card_pixmap, draw_buffer_glyphs, draw_circle, draw_filled_rounded, draw_m3_switch,
    draw_rounded_box, scaled_rect, RoundRect,
};
use super::{CachedGraphic, CachedMenu, MenuHitTarget, MenuRenderInput, TextRenderer, SHADOW_PAD};
use crate::core::config::{
    normalize_api_format, normalize_provider_id, ApiKeySource, AI_FORMAT_OPTIONS,
    AI_MEMORY_COMPACT_RATIO_PRESETS, AI_MEMORY_CONTEXT_PRESETS, AI_MEMORY_SUMMARY_PRESETS,
    AI_MEMORY_TURN_PRESETS, AI_PROVIDERS,
};
use crate::core::i18n::{format_memory_turns_badge, ui_strings, Language};
use crate::core::pet::{MenuAction, SliderKind};
use crate::render::theme::{self, col};
use cosmic_text::Weight;

impl TextRenderer {
    pub(super) fn render_ai_settings(
        &mut self,
        input: &MenuRenderInput<'_>,
        scale: f32,
    ) -> CachedMenu {
        let ui = ui_strings(input.lang);
        let ai = &input.config.ai;
        let shadow = SHADOW_PAD * scale;
        let card_w = 272.0 * scale;
        let pad = 12.0 * scale;
        let radius = 22.0 * scale;

        let header_h = 30.0 * scale;
        let row_h = 34.0 * scale;
        let slider_h = 44.0 * scale;
        let chip_h = 28.0 * scale;
        let gap = 6.0 * scale;

        let card_h = pad
            + header_h
            + 10.0 * scale
            + row_h * 5.0
            + gap * 4.0
            + 8.0 * scale
            + slider_h * 2.0
            + gap
            + 8.0 * scale
            + chip_h * 2.0
            + gap
            + pad;

        let (mut pixmap, logical_w, logical_h) = begin_card_pixmap(card_w, card_h, radius, scale);

        let x0 = shadow + pad;
        let inner_w = card_w - pad * 2.0;
        let mut cur_y = shadow + pad;
        let mut targets = Vec::new();
        let mut idx_counter = 0usize;

        // Header: Back | AI Companion | Test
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
            ui.ai_settings_title,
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

        let tst_w = 54.0 * scale;
        let tst_x = x0 + inner_w - tst_w;
        let tst_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::PRIMARY)
        } else {
            col(theme::PRIMARY_CONTAINER)
        };
        draw_filled_rounded(
            &mut pixmap,
            tst_x,
            cur_y,
            tst_w,
            header_h,
            15.0 * scale,
            tst_bg,
        );
        let (tb, tw, _) =
            self.shape_text(ui.btn_test, 11.5 * scale, 16.0 * scale, tst_w, Weight::BOLD);
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &tb,
            &mut pixmap,
            tst_x + (tst_w - tw) * 0.5,
            cur_y + 7.0 * scale,
            if input.hovered_idx == Some(idx_counter) {
                [22, 24, 38]
            } else {
                [214, 222, 255]
            },
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(tst_x, cur_y, tst_w, header_h, scale),
            action: MenuAction::TestAiConnection,
        });
        idx_counter += 1;

        cur_y += header_h + 10.0 * scale;

        // Row 1: Enable AI + Key Status Badge + Switch
        let r1_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(&mut pixmap, x0, cur_y, inner_w, row_h, 12.0 * scale, r1_bg);
        let (_, key_src) = ai.resolved_api_key_with_source();
        let (status_txt, status_col) = match key_src {
            ApiKeySource::Config => (ui.badge_ready, [158, 206, 106]),
            ApiKeySource::Env(_) => (ui.badge_env, [125, 207, 255]),
            ApiKeySource::LoopbackNoKey => (ui.badge_local, [158, 206, 106]),
            ApiKeySource::Missing => (ui.badge_missing, [247, 118, 142]),
        };
        let (sb, sw, _) = self.shape_text(
            status_txt,
            10.0 * scale,
            14.0 * scale,
            56.0 * scale,
            Weight::BOLD,
        );
        let sb_x = x0 + inner_w - 54.0 * scale - sw - 8.0 * scale;
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &sb,
            &mut pixmap,
            sb_x,
            cur_y + 10.0 * scale,
            status_col,
        );
        let (e1, _, _) = self.shape_text(
            ui.ai_row_enable,
            11.5 * scale,
            16.0 * scale,
            sb_x - x0 - 16.0 * scale,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &e1,
            &mut pixmap,
            x0 + 12.0 * scale,
            cur_y + 9.0 * scale,
            theme::TEXT_PRIMARY,
        );
        draw_m3_switch(
            &mut pixmap,
            x0 + inner_w - 48.0 * scale,
            cur_y + (row_h - 20.0 * scale) * 0.5,
            ai.enabled,
            scale * 0.92,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, cur_y, inner_w, row_h, scale),
            action: MenuAction::ToggleAi,
        });
        idx_counter += 1;
        cur_y += row_h + gap;

        // Row 2: Provider selector pill
        let r2_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(&mut pixmap, x0, cur_y, inner_w, row_h, 12.0 * scale, r2_bg);
        let (pl, _, _) = self.shape_text(
            ui.ai_row_provider,
            11.5 * scale,
            16.0 * scale,
            96.0 * scale,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &pl,
            &mut pixmap,
            x0 + 12.0 * scale,
            cur_y + 9.0 * scale,
            theme::TEXT_PRIMARY,
        );
        let p_txt = format!("{} ▸", ai.provider_label(input.lang));
        let (pb, pw, _) = self.shape_text(
            &p_txt,
            11.0 * scale,
            15.0 * scale,
            124.0 * scale,
            Weight::BOLD,
        );
        let pp_w = (pw + 16.0 * scale).min(132.0 * scale);
        let pp_x = x0 + inner_w - pp_w - 8.0 * scale;
        draw_filled_rounded(
            &mut pixmap,
            pp_x,
            cur_y + 6.0 * scale,
            pp_w,
            22.0 * scale,
            11.0 * scale,
            col(theme::PRIMARY_CONTAINER),
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &pb,
            &mut pixmap,
            pp_x + 8.0 * scale,
            cur_y + 9.5 * scale,
            [204, 210, 255],
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, cur_y, inner_w, row_h, scale),
            action: MenuAction::OpenAiProviders,
        });
        idx_counter += 1;
        cur_y += row_h + gap;

        // Row 3: Split Protocol Format pill + Model selector pill
        let fmt_w = 92.0 * scale;
        let fmt_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(&mut pixmap, x0, cur_y, fmt_w, row_h, 12.0 * scale, fmt_bg);
        let fmt_txt = format!("{} ▸", ai.format_badge());
        let (fb, fw, _) = self.shape_text(
            &fmt_txt,
            10.5 * scale,
            15.0 * scale,
            fmt_w - 8.0 * scale,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &fb,
            &mut pixmap,
            x0 + ((fmt_w - fw) * 0.5).max(4.0 * scale),
            cur_y + 9.5 * scale,
            [125, 207, 255],
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, cur_y, fmt_w, row_h, scale),
            action: MenuAction::OpenAiFormats,
        });
        idx_counter += 1;

        let mdl_x = x0 + fmt_w + gap;
        let mdl_w = inner_w - fmt_w - gap;
        let mdl_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            mdl_x,
            cur_y,
            mdl_w,
            row_h,
            12.0 * scale,
            mdl_bg,
        );
        let m_short = {
            let trimmed = ai.model.trim();
            if trimmed.chars().count() <= 17 {
                trimmed.to_string()
            } else {
                let mut s: String = trimmed.chars().take(16).collect();
                s.push('…');
                s
            }
        };
        let m_txt = format!("🧠 {m_short} ▸");
        let (mb, _, _) = self.shape_text(
            &m_txt,
            10.5 * scale,
            15.0 * scale,
            mdl_w - 14.0 * scale,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &mb,
            &mut pixmap,
            mdl_x + 8.0 * scale,
            cur_y + 9.5 * scale,
            theme::TEXT_PRIMARY,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(mdl_x, cur_y, mdl_w, row_h, scale),
            action: MenuAction::OpenAiModels,
        });
        idx_counter += 1;
        cur_y += row_h + gap;

        // Row 4: Paste Key/URL | Edit Config
        let half_w = (inner_w - gap) * 0.5;
        let action_btns: [(&str, MenuAction); 2] = [
            (ui.btn_paste_key_url, MenuAction::PasteAiFromClipboard),
            (ui.btn_open_config, MenuAction::OpenConfigFile),
        ];
        for (i, (label, act)) in action_btns.iter().enumerate() {
            let bx = x0 + (i as f32) * (half_w + gap);
            let bg = if input.hovered_idx == Some(idx_counter) {
                col(theme::SURFACE_TONAL_HOVER)
            } else {
                col(theme::SURFACE_TONAL)
            };
            draw_filled_rounded(&mut pixmap, bx, cur_y, half_w, row_h, 12.0 * scale, bg);
            let (bt, btw, _) = self.shape_text(
                label,
                11.0 * scale,
                15.0 * scale,
                half_w - 10.0 * scale,
                Weight::BOLD,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &bt,
                &mut pixmap,
                bx + ((half_w - btw) * 0.5).max(4.0 * scale),
                cur_y + 9.5 * scale,
                theme::TEXT_PRIMARY,
            );
            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(bx, cur_y, half_w, row_h, scale),
                action: *act,
            });
            idx_counter += 1;
        }
        cur_y += row_h + gap;

        // Row 5: Split Memory menu opener + Clear button (with 2-step confirmation)
        let clear_w = 72.0 * scale;
        let mem_w = inner_w - clear_w - gap;
        let mem_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(&mut pixmap, x0, cur_y, mem_w, row_h, 12.0 * scale, mem_bg);
        let mem_badge = format!(
            "{} ▸",
            format_memory_turns_badge(
                input.lang,
                ai.memory_turns,
                ai.memory_unlimited,
                input.ai_memory_used,
            )
        );
        let (mbb, mbw, _) = self.shape_text(
            &mem_badge,
            10.0 * scale,
            14.0 * scale,
            72.0 * scale,
            Weight::BOLD,
        );
        let mpill_w = (mbw + 12.0 * scale).min(78.0 * scale);
        let mpill_x = x0 + mem_w - mpill_w - 6.0 * scale;
        let mem_on = ai.memory_enabled();
        let mpill_bg = if mem_on {
            col(theme::PRIMARY_CONTAINER)
        } else {
            col(theme::SWITCH_TRACK_OFF)
        };
        draw_filled_rounded(
            &mut pixmap,
            mpill_x,
            cur_y + 7.0 * scale,
            mpill_w,
            20.0 * scale,
            10.0 * scale,
            mpill_bg,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &mbb,
            &mut pixmap,
            mpill_x + ((mpill_w - mbw) * 0.5).max(4.0 * scale),
            cur_y + 10.0 * scale,
            if mem_on {
                [204, 210, 255]
            } else {
                theme::TEXT_SECONDARY
            },
        );
        let (mlb, _, _) = self.shape_text(
            ui.ai_row_memory,
            11.0 * scale,
            15.0 * scale,
            mem_w - mpill_w - 16.0 * scale,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &mlb,
            &mut pixmap,
            x0 + 10.0 * scale,
            cur_y + 9.5 * scale,
            theme::TEXT_PRIMARY,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, cur_y, mem_w, row_h, scale),
            action: MenuAction::OpenAiMemory,
        });
        idx_counter += 1;

        let clr_x = x0 + mem_w + gap;
        let clr_hovered = input.hovered_idx == Some(idx_counter);
        let (clr_label, clr_fg) = if input.confirm_clear_memory {
            let bg = if clr_hovered {
                col([214, 64, 90, 250])
            } else {
                col([178, 46, 70, 238])
            };
            draw_rounded_box(
                &mut pixmap,
                RoundRect {
                    x: clr_x,
                    y: cur_y,
                    w: clear_w,
                    h: row_h,
                    r: 12.0 * scale,
                },
                bg,
                col([247, 118, 142, 255]),
                1.2 * scale,
            );
            (ui.btn_confirm_clear_short, [255, 238, 242])
        } else {
            let bg = if clr_hovered {
                col(theme::SURFACE_TONAL_HOVER)
            } else {
                col(theme::SURFACE_TONAL)
            };
            draw_filled_rounded(&mut pixmap, clr_x, cur_y, clear_w, row_h, 12.0 * scale, bg);
            (ui.btn_clear_short, theme::TEXT_PRIMARY)
        };
        let (clb, clw, _) = self.shape_text(
            clr_label,
            10.5 * scale,
            15.0 * scale,
            clear_w - 6.0 * scale,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &clb,
            &mut pixmap,
            clr_x + ((clear_w - clw) * 0.5).max(3.0 * scale),
            cur_y + 9.5 * scale,
            clr_fg,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(clr_x, cur_y, clear_w, row_h, scale),
            action: MenuAction::ClearAiMemory,
        });
        idx_counter += 1;
        cur_y += row_h + 8.0 * scale;

        // Rows 5 & 6: Poke AI Chance & Cooldown Sliders
        let ai_sliders: [(&str, String, f32, SliderKind); 2] = [
            (
                ui.slider_ai_chance,
                format!("{}%", (ai.poke_chance * 100.0).round() as i32),
                ai.poke_chance,
                SliderKind::AiPokeChance,
            ),
            (
                ui.slider_ai_cooldown,
                format!("{}s", ai.cooldown_sec),
                ((ai.cooldown_sec as f32) - 10.0) / 290.0,
                SliderKind::AiCooldown,
            ),
        ];
        for (i, (label, val_txt, ratio, kind)) in ai_sliders.iter().enumerate() {
            let sy = cur_y + (i as f32) * (slider_h + gap);
            let bg = if input.hovered_idx == Some(idx_counter) {
                col(theme::SURFACE_TONAL_HOVER)
            } else {
                col(theme::SURFACE_TONAL)
            };
            draw_filled_rounded(&mut pixmap, x0, sy, inner_w, slider_h, 14.0 * scale, bg);
            let (lb, _, _) = self.shape_text(
                label,
                11.0 * scale,
                15.0 * scale,
                inner_w - 64.0 * scale,
                Weight::MEDIUM,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &lb,
                &mut pixmap,
                x0 + 12.0 * scale,
                sy + 5.5 * scale,
                theme::TEXT_PRIMARY,
            );
            let (vb, vw, _) = self.shape_text(
                val_txt,
                11.0 * scale,
                15.0 * scale,
                56.0 * scale,
                Weight::BOLD,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &vb,
                &mut pixmap,
                x0 + inner_w - 12.0 * scale - vw,
                sy + 5.5 * scale,
                [125, 207, 255],
            );

            let track_x = x0 + 14.0 * scale;
            let track_w = inner_w - 28.0 * scale;
            let track_y = sy + 28.5 * scale;
            let track_h = 7.0 * scale;
            draw_filled_rounded(
                &mut pixmap,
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
                &mut pixmap,
                track_x,
                track_y,
                active_w,
                track_h,
                3.5 * scale,
                col(theme::SLIDER_TRACK_ACTIVE),
            );
            let thumb_x = track_x + track_w * r;
            let thumb_y = track_y + track_h * 0.5;
            draw_circle(
                &mut pixmap,
                thumb_x,
                thumb_y,
                7.5 * scale,
                col(theme::PRIMARY),
            );
            draw_circle(
                &mut pixmap,
                thumb_x,
                thumb_y,
                5.2 * scale,
                col(theme::SLIDER_THUMB),
            );

            targets.push(MenuHitTarget::Slider {
                rect: scaled_rect(x0, sy, inner_w, slider_h, scale),
                track_rect: scaled_rect(track_x, sy + 18.0 * scale, track_w, 24.0 * scale, scale),
                kind: *kind,
            });
            idx_counter += 1;
        }
        cur_y += slider_h * 2.0 + gap + 8.0 * scale;

        // Row 7: 5 M3 Trigger Chips (3 top + 2 bottom)
        let row1_chips: [(&str, bool, MenuAction); 3] = [
            (
                ui.chip_poke,
                ai.react_to_poke,
                MenuAction::ToggleAiReactPoke,
            ),
            (
                ui.chip_media,
                ai.react_to_media,
                MenuAction::ToggleAiReactMedia,
            ),
            (
                ui.chip_alerts,
                ai.react_to_alerts,
                MenuAction::ToggleAiReactAlerts,
            ),
        ];
        let chip3_w = (inner_w - gap * 2.0) / 3.0;
        for (i, (label, on, act)) in row1_chips.iter().enumerate() {
            let cx = x0 + (i as f32) * (chip3_w + gap);
            let bg = match (*on, input.hovered_idx == Some(idx_counter)) {
                (true, true) => col(theme::PRIMARY),
                (true, false) => col(theme::PRIMARY_CONTAINER),
                (false, true) => col(theme::SURFACE_TONAL_HOVER),
                (false, false) => col(theme::SURFACE_TONAL),
            };
            let fg = if *on {
                if input.hovered_idx == Some(idx_counter) {
                    [22, 24, 38]
                } else {
                    [214, 222, 255]
                }
            } else {
                theme::TEXT_SECONDARY
            };
            draw_filled_rounded(&mut pixmap, cx, cur_y, chip3_w, chip_h, 14.0 * scale, bg);
            let (cb, cw, _) = self.shape_text(
                label,
                11.0 * scale,
                15.0 * scale,
                chip3_w - 8.0 * scale,
                Weight::BOLD,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &cb,
                &mut pixmap,
                cx + ((chip3_w - cw) * 0.5).max(3.0 * scale),
                cur_y + 6.5 * scale,
                fg,
            );
            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(cx, cur_y, chip3_w, chip_h, scale),
                action: *act,
            });
            idx_counter += 1;
        }
        cur_y += chip_h + gap;

        let row2_chips: [(&str, bool, MenuAction); 2] = [
            (
                ui.chip_pomo,
                ai.react_to_pomodoro,
                MenuAction::ToggleAiReactPomodoro,
            ),
            (
                ui.chip_night,
                ai.react_to_late_night,
                MenuAction::ToggleAiReactLateNight,
            ),
        ];
        for (i, (label, on, act)) in row2_chips.iter().enumerate() {
            let cx = x0 + (i as f32) * (half_w + gap);
            let bg = match (*on, input.hovered_idx == Some(idx_counter)) {
                (true, true) => col(theme::PRIMARY),
                (true, false) => col(theme::PRIMARY_CONTAINER),
                (false, true) => col(theme::SURFACE_TONAL_HOVER),
                (false, false) => col(theme::SURFACE_TONAL),
            };
            let fg = if *on {
                if input.hovered_idx == Some(idx_counter) {
                    [22, 24, 38]
                } else {
                    [214, 222, 255]
                }
            } else {
                theme::TEXT_SECONDARY
            };
            draw_filled_rounded(&mut pixmap, cx, cur_y, half_w, chip_h, 14.0 * scale, bg);
            let (cb, cw, _) = self.shape_text(
                label,
                11.0 * scale,
                15.0 * scale,
                half_w - 8.0 * scale,
                Weight::BOLD,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &cb,
                &mut pixmap,
                cx + ((half_w - cw) * 0.5).max(3.0 * scale),
                cur_y + 6.5 * scale,
                fg,
            );
            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(cx, cur_y, half_w, chip_h, scale),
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

    pub(super) fn render_ai_providers(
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
        let item_h = 29.0 * scale;
        let gap = 4.5 * scale;
        let rows = AI_PROVIDERS.len().div_ceil(2);

        let card_h = pad
            + header_h
            + 10.0 * scale
            + (rows as f32) * item_h
            + (rows.saturating_sub(1) as f32) * gap
            + pad;

        let (mut pixmap, logical_w, logical_h) = begin_card_pixmap(card_w, card_h, radius, scale);

        let x0 = shadow + pad;
        let inner_w = card_w - pad * 2.0;
        let mut cur_y = shadow + pad;
        let mut targets = Vec::new();
        let mut idx_counter = 0usize;

        // Header: Back | Select Provider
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
            action: MenuAction::OpenAiSettings,
        });
        idx_counter += 1;

        let title_area_x = x0 + back_w + 6.0 * scale;
        let title_area_w = inner_w - back_w - 6.0 * scale;
        let (ht, hw_t, _) = self.shape_text(
            ui.ai_providers_title,
            12.5 * scale,
            18.0 * scale,
            title_area_w,
            Weight::BOLD,
        );
        let title_x = (x0 + (inner_w - hw_t) * 0.5).max(title_area_x);
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &ht,
            &mut pixmap,
            title_x,
            cur_y + 6.0 * scale,
            theme::TEXT_PRIMARY,
        );

        cur_y += header_h + 10.0 * scale;

        let current_id = normalize_provider_id(&input.config.ai.provider);
        let col_w = (inner_w - gap) * 0.5;
        for (i, preset) in AI_PROVIDERS.iter().enumerate() {
            let row = i / 2;
            let col_idx = i % 2;
            let bx = x0 + (col_idx as f32) * (col_w + gap);
            let by = cur_y + (row as f32) * (item_h + gap);
            let selected = current_id == preset.id;
            let hovered = input.hovered_idx == Some(idx_counter);

            let bg = match (selected, hovered) {
                (true, true) => col(theme::PRIMARY),
                (true, false) => col(theme::PRIMARY_CONTAINER),
                (false, true) => col(theme::SURFACE_TONAL_HOVER),
                (false, false) => col(theme::SURFACE_TONAL),
            };
            let fg = if selected {
                if hovered {
                    [22, 24, 38]
                } else {
                    [214, 222, 255]
                }
            } else {
                theme::TEXT_PRIMARY
            };

            if selected {
                draw_rounded_box(
                    &mut pixmap,
                    RoundRect {
                        x: bx,
                        y: by,
                        w: col_w,
                        h: item_h,
                        r: 12.0 * scale,
                    },
                    bg,
                    col(theme::PRIMARY),
                    1.2 * scale,
                );
            } else {
                draw_filled_rounded(&mut pixmap, bx, by, col_w, item_h, 12.0 * scale, bg);
            }

            let raw_label = match input.lang {
                Language::ZhCn | Language::ZhTw => preset.label_zh,
                Language::En | Language::Ja => preset.label_en,
            };
            let label = if selected {
                format!("✓ {raw_label}")
            } else {
                raw_label.to_string()
            };
            let (lb, lw, _) = self.shape_text(
                &label,
                10.5 * scale,
                14.5 * scale,
                col_w - 8.0 * scale,
                if selected {
                    Weight::BOLD
                } else {
                    Weight::MEDIUM
                },
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &lb,
                &mut pixmap,
                bx + ((col_w - lw) * 0.5).max(4.0 * scale),
                by + 7.5 * scale,
                fg,
            );

            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(bx, by, col_w, item_h, scale),
                action: MenuAction::SelectAiProvider(i),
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

    pub(super) fn render_ai_formats(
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
        let item_h = 40.0 * scale;
        let gap = 6.0 * scale;
        let count = AI_FORMAT_OPTIONS.len();

        let card_h = pad
            + header_h
            + 10.0 * scale
            + (count as f32) * item_h
            + (count.saturating_sub(1) as f32) * gap
            + pad;

        let (mut pixmap, logical_w, logical_h) = begin_card_pixmap(card_w, card_h, radius, scale);

        let x0 = shadow + pad;
        let inner_w = card_w - pad * 2.0;
        let mut cur_y = shadow + pad;
        let mut targets = Vec::new();
        let mut idx_counter = 0usize;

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
            action: MenuAction::OpenAiSettings,
        });
        idx_counter += 1;

        let title_area_x = x0 + back_w + 6.0 * scale;
        let (ht, hw_t, _) = self.shape_text(
            ui.ai_formats_title,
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

        let cur_fmt = normalize_api_format(&input.config.ai.api_format);
        for (i, &opt) in AI_FORMAT_OPTIONS.iter().enumerate() {
            let (title, sub) = match opt {
                "openai" => ("OpenAI Chat", "POST .../chat/completions"),
                "openai-responses" => ("OpenAI Responses", "POST .../responses"),
                "anthropic" => ("Anthropic Claude", "POST .../v1/messages"),
                "gemini" => ("Google Gemini", "POST .../models/{m}:generateContent"),
                "ollama" => ("Ollama Native", "POST .../api/chat"),
                _ => ("Auto", ui.fmt_auto_sub),
            };
            let selected = cur_fmt == opt;
            let hovered = input.hovered_idx == Some(idx_counter);
            let bg = match (selected, hovered) {
                (true, true) => col(theme::PRIMARY),
                (true, false) => col(theme::PRIMARY_CONTAINER),
                (false, true) => col(theme::SURFACE_TONAL_HOVER),
                (false, false) => col(theme::SURFACE_TONAL),
            };
            let fg_t = if selected {
                if hovered {
                    [22, 24, 38]
                } else {
                    [214, 222, 255]
                }
            } else {
                theme::TEXT_PRIMARY
            };
            let fg_s = if selected && hovered {
                [38, 42, 64]
            } else {
                theme::TEXT_SECONDARY
            };
            if selected {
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

            let t_txt = if selected {
                format!("✓ {title}")
            } else {
                title.to_string()
            };
            let (tb, _, _) = self.shape_text(
                &t_txt,
                11.5 * scale,
                15.0 * scale,
                inner_w - 20.0 * scale,
                Weight::BOLD,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &tb,
                &mut pixmap,
                x0 + 12.0 * scale,
                cur_y + 5.5 * scale,
                fg_t,
            );
            let (sb, _, _) = self.shape_text(
                sub,
                9.5 * scale,
                13.0 * scale,
                inner_w - 20.0 * scale,
                Weight::NORMAL,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &sb,
                &mut pixmap,
                x0 + 12.0 * scale,
                cur_y + 22.0 * scale,
                fg_s,
            );

            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(x0, cur_y, inner_w, item_h, scale),
                action: MenuAction::SelectAiFormat(i),
            });
            cur_y += item_h + gap;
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

    pub(super) fn render_ai_models(
        &mut self,
        input: &MenuRenderInput<'_>,
        scale: f32,
    ) -> CachedMenu {
        let ui = ui_strings(input.lang);
        let models = input.config.ai.selectable_models();
        let shadow = SHADOW_PAD * scale;
        let card_w = 272.0 * scale;
        let pad = 12.0 * scale;
        let radius = 22.0 * scale;

        let header_h = 30.0 * scale;
        let item_h = 34.0 * scale;
        let gap = 6.0 * scale;
        let count = models.len();

        let card_h = pad
            + header_h
            + 10.0 * scale
            + (count as f32) * item_h
            + (count.saturating_sub(1) as f32) * gap
            + pad;

        let (mut pixmap, logical_w, logical_h) = begin_card_pixmap(card_w, card_h, radius, scale);

        let x0 = shadow + pad;
        let inner_w = card_w - pad * 2.0;
        let mut cur_y = shadow + pad;
        let mut targets = Vec::new();
        let mut idx_counter = 0usize;

        // Header: Back | Select Model | Paste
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
            action: MenuAction::OpenAiSettings,
        });
        idx_counter += 1;

        let (ht, hw_t, _) = self.shape_text(
            ui.ai_models_title,
            12.5 * scale,
            18.0 * scale,
            116.0 * scale,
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

        let pst_w = 54.0 * scale;
        let pst_x = x0 + inner_w - pst_w;
        let pst_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::PRIMARY)
        } else {
            col(theme::PRIMARY_CONTAINER)
        };
        draw_filled_rounded(
            &mut pixmap,
            pst_x,
            cur_y,
            pst_w,
            header_h,
            15.0 * scale,
            pst_bg,
        );
        let (pb, pw, _) = self.shape_text(
            ui.btn_paste_short,
            11.0 * scale,
            16.0 * scale,
            pst_w,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &pb,
            &mut pixmap,
            pst_x + (pst_w - pw) * 0.5,
            cur_y + 7.0 * scale,
            if input.hovered_idx == Some(idx_counter) {
                [22, 24, 38]
            } else {
                [214, 222, 255]
            },
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(pst_x, cur_y, pst_w, header_h, scale),
            action: MenuAction::PasteAiModelFromClipboard,
        });
        idx_counter += 1;

        cur_y += header_h + 10.0 * scale;

        let cur_model = input.config.ai.model.trim();
        for (i, model_id) in models.iter().enumerate() {
            let selected = cur_model == model_id.as_str();
            let hovered = input.hovered_idx == Some(idx_counter);
            let bg = match (selected, hovered) {
                (true, true) => col(theme::PRIMARY),
                (true, false) => col(theme::PRIMARY_CONTAINER),
                (false, true) => col(theme::SURFACE_TONAL_HOVER),
                (false, false) => col(theme::SURFACE_TONAL),
            };
            let fg = if selected {
                if hovered {
                    [22, 24, 38]
                } else {
                    [214, 222, 255]
                }
            } else {
                theme::TEXT_PRIMARY
            };

            if selected {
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

            let label = if selected {
                format!("✓ {model_id}")
            } else {
                model_id.clone()
            };
            let (lb, _, _) = self.shape_text(
                &label,
                11.0 * scale,
                15.0 * scale,
                inner_w - 20.0 * scale,
                if selected {
                    Weight::BOLD
                } else {
                    Weight::MEDIUM
                },
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &lb,
                &mut pixmap,
                x0 + 12.0 * scale,
                cur_y + 9.5 * scale,
                fg,
            );

            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(x0, cur_y, inner_w, item_h, scale),
                action: MenuAction::SelectAiModel(i),
            });
            cur_y += item_h + gap;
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

    pub(super) fn render_ai_memory(
        &mut self,
        input: &MenuRenderInput<'_>,
        scale: f32,
    ) -> CachedMenu {
        let ui = ui_strings(input.lang);
        let ai = &input.config.ai;
        let shadow = SHADOW_PAD * scale;
        let card_w = 272.0 * scale;
        let pad = 12.0 * scale;
        let radius = 22.0 * scale;

        let header_h = 30.0 * scale;
        let sec_h = 16.0 * scale;
        let chip_h = 26.0 * scale;
        let gap = 4.5 * scale;
        let sec_gap = 8.0 * scale;
        let btn_h = 32.0 * scale;

        let sec_2row_h = sec_h + 3.0 * scale + chip_h * 2.0 + gap;
        let sec_1row_h = sec_h + 3.0 * scale + chip_h;
        let card_h = pad
            + header_h
            + 10.0 * scale
            + sec_2row_h
            + sec_gap
            + sec_2row_h
            + sec_gap
            + sec_2row_h
            + sec_gap
            + sec_1row_h
            + 10.0 * scale
            + btn_h
            + pad;

        let (mut pixmap, logical_w, logical_h) = begin_card_pixmap(card_w, card_h, radius, scale);

        let x0 = shadow + pad;
        let inner_w = card_w - pad * 2.0;
        let mut cur_y = shadow + pad;
        let mut targets = Vec::new();
        let mut idx_counter = 0usize;

        // Header: Back | Memory & Context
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
            action: MenuAction::OpenAiSettings,
        });
        idx_counter += 1;

        let title_area_x = x0 + back_w + 6.0 * scale;
        let title_area_w = inner_w - back_w - 6.0 * scale;
        let (ht, hw_t, _) = self.shape_text(
            ui.ai_memory_title,
            12.5 * scale,
            18.0 * scale,
            title_area_w,
            Weight::BOLD,
        );
        let title_x = (x0 + (inner_w - hw_t) * 0.5).max(title_area_x);
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &ht,
            &mut pixmap,
            title_x,
            cur_y + 6.0 * scale,
            theme::TEXT_PRIMARY,
        );
        cur_y += header_h + 10.0 * scale;

        let draw_chip = |renderer: &mut Self,
                         pixmap: &mut tiny_skia::Pixmap,
                         bx: f32,
                         by: f32,
                         bw: f32,
                         label: &str,
                         selected: bool,
                         hovered: bool| {
            let bg = match (selected, hovered) {
                (true, true) => col(theme::PRIMARY),
                (true, false) => col(theme::PRIMARY_CONTAINER),
                (false, true) => col(theme::SURFACE_TONAL_HOVER),
                (false, false) => col(theme::SURFACE_TONAL),
            };
            let fg = if selected {
                if hovered {
                    [22, 24, 38]
                } else {
                    [214, 222, 255]
                }
            } else {
                theme::TEXT_PRIMARY
            };
            if selected {
                draw_rounded_box(
                    pixmap,
                    RoundRect {
                        x: bx,
                        y: by,
                        w: bw,
                        h: chip_h,
                        r: 10.0 * scale,
                    },
                    bg,
                    col(theme::PRIMARY),
                    1.2 * scale,
                );
            } else {
                draw_filled_rounded(pixmap, bx, by, bw, chip_h, 10.0 * scale, bg);
            }
            let (cb, cw, _) = renderer.shape_text(
                label,
                10.5 * scale,
                14.5 * scale,
                bw - 4.0 * scale,
                if selected {
                    Weight::BOLD
                } else {
                    Weight::MEDIUM
                },
            );
            draw_buffer_glyphs(
                &mut renderer.font_system,
                &mut renderer.swash_cache,
                &cb,
                pixmap,
                bx + ((bw - cw) * 0.5).max(2.0 * scale),
                by + 5.8 * scale,
                fg,
            );
        };

        // Section 1: Context Turns (7 numeric presets + ∞ = 8 chips in 2 rows of 4)
        let (s1, _, _) = self.shape_text(
            ui.mem_sec_turns,
            10.0 * scale,
            14.0 * scale,
            inner_w,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &s1,
            &mut pixmap,
            x0 + 2.0 * scale,
            cur_y,
            theme::TEXT_SECONDARY,
        );
        cur_y += sec_h + 3.0 * scale;
        let mut turn_items: Vec<(String, bool, MenuAction)> = AI_MEMORY_TURN_PRESETS
            .iter()
            .map(|&n| {
                let label = if n == 0 {
                    ui.badge_off.to_string()
                } else {
                    n.to_string()
                };
                let sel = !ai.memory_unlimited && ai.memory_turns == n;
                (label, sel, MenuAction::SelectAiMemoryTurns(Some(n)))
            })
            .collect();
        turn_items.push((
            "∞".to_string(),
            ai.memory_unlimited,
            MenuAction::SelectAiMemoryTurns(None),
        ));
        for row_idx in 0..2 {
            let row_slice = &turn_items[row_idx * 4..((row_idx + 1) * 4).min(turn_items.len())];
            let cols = row_slice.len() as f32;
            let cw = (inner_w - gap * (cols - 1.0)) / cols;
            for (ci, (label, sel, action)) in row_slice.iter().enumerate() {
                let bx = x0 + (ci as f32) * (cw + gap);
                let hovered = input.hovered_idx == Some(idx_counter);
                draw_chip(self, &mut pixmap, bx, cur_y, cw, label, *sel, hovered);
                targets.push(MenuHitTarget::Click {
                    rect: scaled_rect(bx, cur_y, cw, chip_h, scale),
                    action: *action,
                });
                idx_counter += 1;
            }
            cur_y += chip_h + if row_idx == 0 { gap } else { sec_gap };
        }

        // Section 2: Context Size (7 presets: 4 + 3)
        let (s2, _, _) = self.shape_text(
            ui.mem_sec_context,
            10.0 * scale,
            14.0 * scale,
            inner_w,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &s2,
            &mut pixmap,
            x0 + 2.0 * scale,
            cur_y,
            theme::TEXT_SECONDARY,
        );
        cur_y += sec_h + 3.0 * scale;
        let ctx_rows: [&[usize]; 2] = [
            &AI_MEMORY_CONTEXT_PRESETS[..4],
            &AI_MEMORY_CONTEXT_PRESETS[4..],
        ];
        for (row_idx, row_vals) in ctx_rows.iter().enumerate() {
            let cols = row_vals.len() as f32;
            let cw = (inner_w - gap * (cols - 1.0)) / cols;
            for (ci, &val) in row_vals.iter().enumerate() {
                let bx = x0 + (ci as f32) * (cw + gap);
                let label = format!("{}K", val / 1000);
                let sel = ai.memory_context_chars == val;
                let hovered = input.hovered_idx == Some(idx_counter);
                draw_chip(self, &mut pixmap, bx, cur_y, cw, &label, sel, hovered);
                targets.push(MenuHitTarget::Click {
                    rect: scaled_rect(bx, cur_y, cw, chip_h, scale),
                    action: MenuAction::SelectAiMemoryContext(val),
                });
                idx_counter += 1;
            }
            cur_y += chip_h + if row_idx == 0 { gap } else { sec_gap };
        }

        // Section 3: Summary Size (7 presets: 4 + 3)
        let (s3, _, _) = self.shape_text(
            ui.mem_sec_summary,
            10.0 * scale,
            14.0 * scale,
            inner_w,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &s3,
            &mut pixmap,
            x0 + 2.0 * scale,
            cur_y,
            theme::TEXT_SECONDARY,
        );
        cur_y += sec_h + 3.0 * scale;
        let sum_rows: [&[usize]; 2] = [
            &AI_MEMORY_SUMMARY_PRESETS[..4],
            &AI_MEMORY_SUMMARY_PRESETS[4..],
        ];
        for (row_idx, row_vals) in sum_rows.iter().enumerate() {
            let cols = row_vals.len() as f32;
            let cw = (inner_w - gap * (cols - 1.0)) / cols;
            for (ci, &val) in row_vals.iter().enumerate() {
                let bx = x0 + (ci as f32) * (cw + gap);
                let label = if val < 1000 {
                    val.to_string()
                } else if val % 1000 == 0 {
                    format!("{}K", val / 1000)
                } else {
                    format!("{:.1}K", val as f32 / 1000.0)
                };
                let sel = ai.memory_summary_chars == val;
                let hovered = input.hovered_idx == Some(idx_counter);
                draw_chip(self, &mut pixmap, bx, cur_y, cw, &label, sel, hovered);
                targets.push(MenuHitTarget::Click {
                    rect: scaled_rect(bx, cur_y, cw, chip_h, scale),
                    action: MenuAction::SelectAiMemorySummary(val),
                });
                idx_counter += 1;
            }
            cur_y += chip_h + if row_idx == 0 { gap } else { sec_gap };
        }

        // Section 4: Compaction Ratio (5 presets in 1 row)
        let (s4, _, _) = self.shape_text(
            ui.mem_sec_compact,
            10.0 * scale,
            14.0 * scale,
            inner_w,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &s4,
            &mut pixmap,
            x0 + 2.0 * scale,
            cur_y,
            theme::TEXT_SECONDARY,
        );
        cur_y += sec_h + 3.0 * scale;
        let ratio_cols = AI_MEMORY_COMPACT_RATIO_PRESETS.len() as f32;
        let rw = (inner_w - gap * (ratio_cols - 1.0)) / ratio_cols;
        for (ci, &pct) in AI_MEMORY_COMPACT_RATIO_PRESETS.iter().enumerate() {
            let bx = x0 + (ci as f32) * (rw + gap);
            let label = format!("{pct}%");
            let sel = ai.memory_compact_ratio == pct;
            let hovered = input.hovered_idx == Some(idx_counter);
            draw_chip(self, &mut pixmap, bx, cur_y, rw, &label, sel, hovered);
            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(bx, cur_y, rw, chip_h, scale),
                action: MenuAction::SelectAiMemoryCompactRatio(pct),
            });
            idx_counter += 1;
        }
        cur_y += chip_h + 10.0 * scale;

        // Bottom Row: Clear Memory (with 2-step confirmation + Cancel)
        if input.confirm_clear_memory {
            let cancel_w = 72.0 * scale;
            let confirm_w = inner_w - cancel_w - gap;
            let c_hov = input.hovered_idx == Some(idx_counter);
            let c_bg = if c_hov {
                col([214, 64, 90, 250])
            } else {
                col([178, 46, 70, 238])
            };
            draw_rounded_box(
                &mut pixmap,
                RoundRect {
                    x: x0,
                    y: cur_y,
                    w: confirm_w,
                    h: btn_h,
                    r: 12.0 * scale,
                },
                c_bg,
                col([247, 118, 142, 255]),
                1.2 * scale,
            );
            let (cb, cw, _) = self.shape_text(
                ui.btn_confirm_clear,
                11.0 * scale,
                15.0 * scale,
                confirm_w - 8.0 * scale,
                Weight::BOLD,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &cb,
                &mut pixmap,
                x0 + ((confirm_w - cw) * 0.5).max(4.0 * scale),
                cur_y + 8.5 * scale,
                [255, 238, 242],
            );
            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(x0, cur_y, confirm_w, btn_h, scale),
                action: MenuAction::ClearAiMemory,
            });
            idx_counter += 1;

            let cx = x0 + confirm_w + gap;
            let k_bg = if input.hovered_idx == Some(idx_counter) {
                col(theme::SURFACE_TONAL_HOVER)
            } else {
                col(theme::SURFACE_TONAL)
            };
            draw_filled_rounded(&mut pixmap, cx, cur_y, cancel_w, btn_h, 12.0 * scale, k_bg);
            let (kb, kw, _) = self.shape_text(
                ui.btn_cancel,
                11.0 * scale,
                15.0 * scale,
                cancel_w - 8.0 * scale,
                Weight::MEDIUM,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &kb,
                &mut pixmap,
                cx + ((cancel_w - kw) * 0.5).max(4.0 * scale),
                cur_y + 8.5 * scale,
                theme::TEXT_PRIMARY,
            );
            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(cx, cur_y, cancel_w, btn_h, scale),
                action: MenuAction::CancelClearAiMemory,
            });
        } else {
            let clr_bg = if input.hovered_idx == Some(idx_counter) {
                col(theme::SURFACE_TONAL_HOVER)
            } else {
                col(theme::SURFACE_TONAL)
            };
            draw_filled_rounded(&mut pixmap, x0, cur_y, inner_w, btn_h, 12.0 * scale, clr_bg);
            let (cb, cw, _) = self.shape_text(
                ui.btn_clear_memory,
                11.0 * scale,
                15.0 * scale,
                inner_w - 12.0 * scale,
                Weight::BOLD,
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &cb,
                &mut pixmap,
                x0 + ((inner_w - cw) * 0.5).max(6.0 * scale),
                cur_y + 8.5 * scale,
                theme::TEXT_PRIMARY,
            );
            targets.push(MenuHitTarget::Click {
                rect: scaled_rect(x0, cur_y, inner_w, btn_h, scale),
                action: MenuAction::ClearAiMemory,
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

pub(super) fn key_src_code(src: ApiKeySource) -> u8 {
    match src {
        ApiKeySource::Missing => 0,
        ApiKeySource::Config => 1,
        ApiKeySource::Env(_) => 2,
        ApiKeySource::LoopbackNoKey => 3,
    }
}

pub(super) fn ai_react_mask(ai: &crate::core::config::AiConfig) -> u8 {
    (ai.react_to_poke as u8)
        | ((ai.react_to_media as u8) << 1)
        | ((ai.react_to_alerts as u8) << 2)
        | ((ai.react_to_pomodoro as u8) << 3)
        | ((ai.react_to_late_night as u8) << 4)
}
