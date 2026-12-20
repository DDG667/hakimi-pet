use super::markdown::{parse_markdown_blocks, DialogBlock};
use super::primitives::{
    begin_card_pixmap, draw_buffer_glyphs, draw_filled_rounded, draw_rounded_stroke, scaled_rect,
    RoundRect,
};
use super::{
    AiDialogHitTarget, AiDialogRenderInput, CachedDialog, CachedGraphic, TextRenderer, SHADOW_PAD,
};
use crate::core::i18n::ui_strings;
use crate::core::pet::AiDialogAction;
use crate::render::theme::{self, col};
use cosmic_text::{Buffer, Weight};
use tiny_skia::{Pixmap, PixmapPaint, Transform};

impl TextRenderer {
    pub(super) fn render_ai_dialog(
        &mut self,
        input: &AiDialogRenderInput<'_>,
        scale: f32,
    ) -> CachedDialog {
        let ui = ui_strings(input.lang);
        let shadow = SHADOW_PAD * scale;
        let card_w = 428.0 * scale;
        let pad = 14.0 * scale;
        let radius = 20.0 * scale;
        let inner_w = card_w - pad * 2.0;

        let header_h = 30.0 * scale;
        let gap = 8.0 * scale;
        let footer_h = 34.0 * scale;

        let summary_text = if input.dialog.loading {
            ui.ai_followup_thinking
        } else {
            input.dialog.summary.trim()
        };
        let detail_text = input.dialog.detail.trim();
        let show_summary =
            input.dialog.loading || (!summary_text.is_empty() && summary_text != detail_text);

        let summary_layout = if show_summary {
            let base_rgb = if input.dialog.loading {
                [187, 154, 247]
            } else {
                theme::TEXT_PRIMARY
            };
            let (sb, _sw, sh) = self.shape_rich_markdown(
                summary_text,
                12.0 * scale,
                17.0 * scale,
                inner_w - 22.0 * scale,
                Weight::MEDIUM,
                base_rgb,
            );
            let box_h = sh + 12.0 * scale;
            Some((sb, box_h))
        } else {
            None
        };

        // Build all markdown blocks across conversation turns
        let mut raw_blocks: Vec<DialogBlock> = Vec::new();
        if input.dialog.turns.is_empty() {
            raw_blocks.extend(parse_markdown_blocks(if detail_text.is_empty() {
                "..."
            } else {
                detail_text
            }));
        } else {
            for (idx, turn) in input.dialog.turns.iter().enumerate() {
                if let Some(ref label) = turn.user_label {
                    let lbl = label.trim();
                    if !lbl.is_empty() {
                        raw_blocks.push(DialogBlock::TurnDivider(lbl.to_string()));
                    }
                } else if idx > 0 {
                    raw_blocks.push(DialogBlock::HorizontalRule);
                }
                let t = turn.detail.trim();
                raw_blocks.extend(parse_markdown_blocks(if t.is_empty() { "..." } else { t }));
            }
        }

        // Pre-measure blocks into vertical layout coordinates relative to body viewport (0, 0)
        enum LaidOutKind {
            TurnDivider {
                label: Buffer,
                label_w: f32,
                box_h: f32,
            },
            Heading {
                buf: Buffer,
                level: u8,
                text_h: f32,
            },
            CodeBlock {
                lang_buf: Option<Buffer>,
                lang_h: f32,
                code_buf: Buffer,
                box_h: f32,
            },
            Blockquote {
                buf: Buffer,
                box_h: f32,
            },
            HorizontalRule,
            Bullet {
                marker_buf: Buffer,
                text_buf: Buffer,
                indent_x: f32,
                marker_w: f32,
                is_ordered: bool,
            },
            Paragraph {
                buf: Buffer,
            },
        }
        struct LaidOutBlock {
            y: f32,
            h: f32,
            kind: LaidOutKind,
        }

        let body_pad_x = 11.0 * scale;
        let body_pad_y = 10.0 * scale;
        let scrollbar_reserve = 7.0 * scale;
        let content_w = (inner_w - body_pad_x * 2.0 - scrollbar_reserve).max(100.0 * scale);
        let mut laid_out: Vec<LaidOutBlock> = Vec::with_capacity(raw_blocks.len());
        let mut flow_y = 0.0f32;

        for (i, block) in raw_blocks.into_iter().enumerate() {
            let prev_is_bullet = i > 0
                && matches!(
                    laid_out.last().map(|b| &b.kind),
                    Some(LaidOutKind::Bullet { .. })
                );
            match block {
                DialogBlock::TurnDivider(label) => {
                    if i > 0 {
                        flow_y += 10.0 * scale;
                    }
                    let (lb, lw, lh) = self.shape_text(
                        &label,
                        10.8 * scale,
                        15.0 * scale,
                        content_w - 18.0 * scale,
                        Weight::MEDIUM,
                    );
                    let box_h = lh + 7.0 * scale;
                    laid_out.push(LaidOutBlock {
                        y: flow_y,
                        h: box_h + 10.0 * scale,
                        kind: LaidOutKind::TurnDivider {
                            label: lb,
                            label_w: lw,
                            box_h,
                        },
                    });
                    flow_y += box_h + 16.0 * scale;
                }
                DialogBlock::Heading { level, text } => {
                    if i > 0 {
                        flow_y += 8.0 * scale;
                    }
                    let (fs, lh, rgb) = if level <= 2 {
                        (13.2 * scale, 19.0 * scale, [187, 154, 247])
                    } else {
                        (12.4 * scale, 18.0 * scale, [122, 162, 247])
                    };
                    let (buf, _w, text_h) =
                        self.shape_rich_markdown(&text, fs, lh, content_w, Weight::BOLD, rgb);
                    let total_h = if level <= 2 {
                        text_h + 5.0 * scale
                    } else {
                        text_h + 1.0 * scale
                    };
                    laid_out.push(LaidOutBlock {
                        y: flow_y,
                        h: total_h,
                        kind: LaidOutKind::Heading { buf, level, text_h },
                    });
                    flow_y += total_h + 5.0 * scale;
                }
                DialogBlock::CodeBlock { lang, code } => {
                    if i > 0 {
                        flow_y += 4.0 * scale;
                    }
                    let code_pad_x = 10.0 * scale;
                    let code_pad_y = 7.0 * scale;
                    let (lang_buf, lang_h) = if let Some(ref l) = lang {
                        let (lb, _lw, lh) = self.shape_text(
                            l,
                            9.6 * scale,
                            13.0 * scale,
                            content_w - code_pad_x * 2.0,
                            Weight::MEDIUM,
                        );
                        (Some(lb), lh + 2.0 * scale)
                    } else {
                        (None, 0.0)
                    };
                    let (code_buf, _cw, ch) = self.shape_text(
                        &code,
                        11.3 * scale,
                        16.4 * scale,
                        content_w - code_pad_x * 2.0 - 4.0 * scale,
                        Weight::NORMAL,
                    );
                    let box_h = code_pad_y * 2.0 + lang_h + ch;
                    laid_out.push(LaidOutBlock {
                        y: flow_y,
                        h: box_h,
                        kind: LaidOutKind::CodeBlock {
                            lang_buf,
                            lang_h,
                            code_buf,
                            box_h,
                        },
                    });
                    flow_y += box_h + 8.0 * scale;
                }
                DialogBlock::Blockquote(text) => {
                    if i > 0 {
                        flow_y += 3.0 * scale;
                    }
                    let (buf, _w, th) = self.shape_rich_markdown(
                        &text,
                        11.8 * scale,
                        17.2 * scale,
                        content_w - 20.0 * scale,
                        Weight::NORMAL,
                        [200, 211, 245],
                    );
                    let box_h = th + 10.0 * scale;
                    laid_out.push(LaidOutBlock {
                        y: flow_y,
                        h: box_h,
                        kind: LaidOutKind::Blockquote { buf, box_h },
                    });
                    flow_y += box_h + 7.0 * scale;
                }
                DialogBlock::HorizontalRule => {
                    flow_y += 4.0 * scale;
                    laid_out.push(LaidOutBlock {
                        y: flow_y,
                        h: 2.0 * scale,
                        kind: LaidOutKind::HorizontalRule,
                    });
                    flow_y += 8.0 * scale;
                }
                DialogBlock::Bullet {
                    marker,
                    indent,
                    text,
                } => {
                    if i > 0 && !prev_is_bullet {
                        flow_y += 2.0 * scale;
                    }
                    let is_ordered = marker.chars().next().is_some_and(|c| c.is_ascii_digit());
                    let indent_x = (indent as f32) * 14.0 * scale;
                    let marker_w = if is_ordered {
                        18.0 * scale
                    } else {
                        12.0 * scale
                    };
                    let (marker_buf, _mw, _mh) = self.shape_text(
                        &marker,
                        11.6 * scale,
                        17.8 * scale,
                        marker_w + 6.0 * scale,
                        Weight::BOLD,
                    );
                    let (text_buf, _tw, th) = self.shape_rich_markdown(
                        &text,
                        12.0 * scale,
                        17.8 * scale,
                        content_w - indent_x - marker_w,
                        Weight::NORMAL,
                        theme::TEXT_PRIMARY,
                    );
                    laid_out.push(LaidOutBlock {
                        y: flow_y,
                        h: th,
                        kind: LaidOutKind::Bullet {
                            marker_buf,
                            text_buf,
                            indent_x,
                            marker_w,
                            is_ordered,
                        },
                    });
                    flow_y += th + 4.0 * scale;
                }
                DialogBlock::Paragraph(text) => {
                    if i > 0 && prev_is_bullet {
                        flow_y += 2.0 * scale;
                    }
                    let (buf, _w, th) = self.shape_rich_markdown(
                        &text,
                        12.0 * scale,
                        18.2 * scale,
                        content_w,
                        Weight::NORMAL,
                        theme::TEXT_PRIMARY,
                    );
                    laid_out.push(LaidOutBlock {
                        y: flow_y,
                        h: th,
                        kind: LaidOutKind::Paragraph { buf },
                    });
                    flow_y += th + 6.0 * scale;
                }
            }
        }

        let content_h = (flow_y - 4.0 * scale).max(20.0 * scale);
        let body_view_h = content_h.min(290.0 * scale);
        let body_box_h = body_view_h + body_pad_y * 2.0;
        let max_scroll_y = ((content_h - body_view_h).max(0.0) / scale).ceil() as i32;
        let clamped_scroll = input.dialog.scroll_y.clamp(0, max_scroll_y);

        // Optional status hint strip
        let hint_layout = input.dialog.status_hint.as_deref().and_then(|hint| {
            let trimmed = hint.trim();
            if trimmed.is_empty() {
                return None;
            }
            let (hb, _hw, hh) = self.shape_text(
                trimmed,
                11.0 * scale,
                15.5 * scale,
                inner_w - 20.0 * scale,
                Weight::MEDIUM,
            );
            let (bg, rgb) = if trimmed.starts_with('❌') {
                ([56, 26, 40, 235], [247, 118, 142])
            } else if trimmed.starts_with('✅') {
                ([24, 46, 38, 235], [158, 206, 106])
            } else {
                (theme::SURFACE_TONAL, theme::TEXT_SECONDARY)
            };
            Some((hb, hh + 10.0 * scale, bg, rgb))
        });

        let drawer_row_h = 30.0 * scale;
        let drawer_gap = 6.0 * scale;
        let drawer_h = if input.dialog.follow_up_open {
            drawer_row_h * 2.0 + drawer_gap
        } else {
            0.0
        };

        let card_h = pad
            + header_h
            + gap
            + summary_layout
                .as_ref()
                .map(|(_, h)| *h + gap)
                .unwrap_or(0.0)
            + body_box_h
            + hint_layout
                .as_ref()
                .map(|(_, h, _, _)| gap + *h)
                .unwrap_or(0.0)
            + if input.dialog.follow_up_open {
                gap + drawer_h
            } else {
                0.0
            }
            + gap
            + footer_h
            + pad;

        let (mut pixmap, logical_w, logical_h) = begin_card_pixmap(card_w, card_h, radius, scale);
        draw_rounded_stroke(
            &mut pixmap,
            RoundRect {
                x: shadow,
                y: shadow,
                w: card_w,
                h: card_h,
                r: radius,
            },
            col(theme::BUBBLE_ROAST_BORDER),
            1.4 * scale,
        );

        let x0 = shadow + pad;
        let mut cur_y = shadow + pad;
        let mut targets = Vec::new();

        // Header: title (+ turn badge) + close '✕' pill button
        let close_sz = 28.0 * scale;
        let close_x = x0 + inner_w - close_sz;
        let close_idx = targets.len();
        let close_bg = if input.hovered_idx == Some(close_idx) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            close_x,
            cur_y + (header_h - close_sz) * 0.5,
            close_sz,
            close_sz,
            close_sz * 0.5,
            close_bg,
        );
        let (xb, xw, _) = self.shape_text("✕", 11.5 * scale, 16.0 * scale, close_sz, Weight::BOLD);
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &xb,
            &mut pixmap,
            close_x + (close_sz - xw) * 0.5,
            cur_y + (header_h - 16.0 * scale) * 0.5,
            theme::TEXT_SECONDARY,
        );
        targets.push(AiDialogHitTarget {
            rect: scaled_rect(
                close_x,
                cur_y + (header_h - close_sz) * 0.5,
                close_sz,
                close_sz,
                scale,
            ),
            action: AiDialogAction::Close,
        });

        let header_title = if input.dialog.turns.len() > 1 {
            format!("{}  ·  {}", input.dialog.title, input.dialog.turns.len())
        } else {
            input.dialog.title.clone()
        };
        let (tb, _, _) = self.shape_text(
            &header_title,
            13.0 * scale,
            18.0 * scale,
            inner_w - close_sz - 10.0 * scale,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &tb,
            &mut pixmap,
            x0 + 2.0 * scale,
            cur_y + 6.0 * scale,
            theme::TEXT_PRIMARY,
        );
        cur_y += header_h + gap;

        // Optional summary / loading strip
        if let Some((sb, sh)) = summary_layout {
            let strip_bg = if input.dialog.loading {
                [46, 38, 68, 240]
            } else {
                theme::SURFACE_TONAL
            };
            let accent = if input.dialog.loading {
                [187, 154, 247, 255]
            } else {
                theme::PRIMARY
            };
            draw_filled_rounded(
                &mut pixmap,
                x0,
                cur_y,
                inner_w,
                sh,
                12.0 * scale,
                col(strip_bg),
            );
            draw_filled_rounded(
                &mut pixmap,
                x0 + 4.0 * scale,
                cur_y + 6.0 * scale,
                3.0 * scale,
                (sh - 12.0 * scale).max(6.0 * scale),
                1.5 * scale,
                col(accent),
            );
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &sb,
                &mut pixmap,
                x0 + 13.0 * scale,
                cur_y + 6.0 * scale,
                theme::TEXT_PRIMARY,
            );
            cur_y += sh + gap;
        }

        // Scrollable Markdown inset container
        draw_filled_rounded(
            &mut pixmap,
            x0,
            cur_y,
            inner_w,
            body_box_h,
            12.0 * scale,
            col([18, 21, 33, 245]),
        );
        draw_rounded_stroke(
            &mut pixmap,
            RoundRect {
                x: x0,
                y: cur_y,
                w: inner_w,
                h: body_box_h,
                r: 12.0 * scale,
            },
            col(theme::OUTLINE_SUBTLE),
            0.9 * scale,
        );

        let view_w_px = ((inner_w - body_pad_x * 2.0).ceil() as u32).max(1);
        let view_h_px = (body_view_h.ceil() as u32).max(1);
        if let Some(mut body_pm) = Pixmap::new(view_w_px, view_h_px) {
            let scroll_px = clamped_scroll as f32 * scale;
            let view_h_f = view_h_px as f32;

            for item in &laid_out {
                let top = item.y - scroll_px;
                if top + item.h < -4.0 || top > view_h_f + 4.0 {
                    continue;
                }
                match &item.kind {
                    LaidOutKind::TurnDivider {
                        label,
                        label_w,
                        box_h,
                    } => {
                        let rule_y = top + 2.0 * scale;
                        draw_filled_rounded(
                            &mut body_pm,
                            0.0,
                            rule_y,
                            content_w,
                            1.0 * scale.max(1.0),
                            0.5,
                            col([187, 154, 247, 90]),
                        );
                        let pill_y = rule_y + 7.0 * scale;
                        let pill_w = (label_w + 16.0 * scale).min(content_w);
                        draw_filled_rounded(
                            &mut body_pm,
                            0.0,
                            pill_y,
                            pill_w,
                            *box_h,
                            *box_h * 0.5,
                            col([48, 39, 72, 235]),
                        );
                        draw_rounded_stroke(
                            &mut body_pm,
                            RoundRect {
                                x: 0.0,
                                y: pill_y,
                                w: pill_w,
                                h: *box_h,
                                r: *box_h * 0.5,
                            },
                            col([187, 154, 247, 120]),
                            0.8 * scale,
                        );
                        draw_buffer_glyphs(
                            &mut self.font_system,
                            &mut self.swash_cache,
                            label,
                            &mut body_pm,
                            8.0 * scale,
                            pill_y + 3.5 * scale,
                            [220, 200, 255],
                        );
                    }
                    LaidOutKind::Heading { buf, level, text_h } => {
                        let rgb = if *level <= 2 {
                            [187, 154, 247]
                        } else {
                            [122, 162, 247]
                        };
                        draw_buffer_glyphs(
                            &mut self.font_system,
                            &mut self.swash_cache,
                            buf,
                            &mut body_pm,
                            0.0,
                            top,
                            rgb,
                        );
                        if *level <= 2 {
                            draw_filled_rounded(
                                &mut body_pm,
                                0.0,
                                top + text_h + 1.5 * scale,
                                content_w,
                                1.0 * scale.max(1.0),
                                0.5,
                                col([187, 154, 247, 68]),
                            );
                        }
                    }
                    LaidOutKind::CodeBlock {
                        lang_buf,
                        lang_h,
                        code_buf,
                        box_h,
                    } => {
                        let pad_x = 10.0 * scale;
                        let pad_y = 7.0 * scale;
                        draw_filled_rounded(
                            &mut body_pm,
                            0.0,
                            top,
                            content_w,
                            *box_h,
                            8.0 * scale,
                            col([12, 15, 25, 252]),
                        );
                        draw_rounded_stroke(
                            &mut body_pm,
                            RoundRect {
                                x: 0.0,
                                y: top,
                                w: content_w,
                                h: *box_h,
                                r: 8.0 * scale,
                            },
                            col([125, 207, 255, 65]),
                            0.8 * scale,
                        );
                        draw_filled_rounded(
                            &mut body_pm,
                            0.0,
                            top + 5.0 * scale,
                            2.6 * scale,
                            (*box_h - 10.0 * scale).max(6.0 * scale),
                            1.3 * scale,
                            col([125, 207, 255, 230]),
                        );
                        if let Some(lb) = lang_buf {
                            draw_buffer_glyphs(
                                &mut self.font_system,
                                &mut self.swash_cache,
                                lb,
                                &mut body_pm,
                                pad_x + 2.0 * scale,
                                top + pad_y - 1.0 * scale,
                                theme::TEXT_SECONDARY,
                            );
                        }
                        draw_buffer_glyphs(
                            &mut self.font_system,
                            &mut self.swash_cache,
                            code_buf,
                            &mut body_pm,
                            pad_x + 2.0 * scale,
                            top + pad_y + lang_h,
                            [125, 207, 255],
                        );
                    }
                    LaidOutKind::Blockquote { buf, box_h } => {
                        draw_filled_rounded(
                            &mut body_pm,
                            0.0,
                            top,
                            content_w,
                            *box_h,
                            7.0 * scale,
                            col([30, 35, 54, 210]),
                        );
                        draw_filled_rounded(
                            &mut body_pm,
                            0.0,
                            top + 4.0 * scale,
                            2.6 * scale,
                            (*box_h - 8.0 * scale).max(6.0 * scale),
                            1.3 * scale,
                            col([187, 154, 247, 220]),
                        );
                        draw_buffer_glyphs(
                            &mut self.font_system,
                            &mut self.swash_cache,
                            buf,
                            &mut body_pm,
                            11.0 * scale,
                            top + 5.0 * scale,
                            [200, 211, 245],
                        );
                    }
                    LaidOutKind::HorizontalRule => {
                        draw_filled_rounded(
                            &mut body_pm,
                            0.0,
                            top,
                            content_w,
                            1.0 * scale.max(1.0),
                            0.5,
                            col(theme::OUTLINE_SUBTLE),
                        );
                    }
                    LaidOutKind::Bullet {
                        marker_buf,
                        text_buf,
                        indent_x,
                        marker_w,
                        is_ordered,
                    } => {
                        let m_rgb = if *is_ordered {
                            [158, 206, 106]
                        } else {
                            [122, 162, 247]
                        };
                        draw_buffer_glyphs(
                            &mut self.font_system,
                            &mut self.swash_cache,
                            marker_buf,
                            &mut body_pm,
                            *indent_x,
                            top,
                            m_rgb,
                        );
                        draw_buffer_glyphs(
                            &mut self.font_system,
                            &mut self.swash_cache,
                            text_buf,
                            &mut body_pm,
                            indent_x + marker_w,
                            top,
                            theme::TEXT_PRIMARY,
                        );
                    }
                    LaidOutKind::Paragraph { buf } => {
                        draw_buffer_glyphs(
                            &mut self.font_system,
                            &mut self.swash_cache,
                            buf,
                            &mut body_pm,
                            0.0,
                            top,
                            theme::TEXT_PRIMARY,
                        );
                    }
                }
            }

            pixmap.draw_pixmap(
                (x0 + body_pad_x).round() as i32,
                (cur_y + body_pad_y).round() as i32,
                body_pm.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }

        if max_scroll_y > 0 {
            let track_w = 3.5 * scale;
            let track_x = x0 + inner_w - 6.0 * scale;
            let track_y = cur_y + body_pad_y;
            let track_h = body_view_h;
            draw_filled_rounded(
                &mut pixmap,
                track_x,
                track_y,
                track_w,
                track_h,
                track_w * 0.5,
                col(theme::SLIDER_TRACK_BG),
            );
            let thumb_h = ((body_view_h / content_h) * track_h).clamp(18.0 * scale, track_h);
            let frac = clamped_scroll as f32 / max_scroll_y as f32;
            let thumb_y = track_y + (track_h - thumb_h) * frac;
            draw_filled_rounded(
                &mut pixmap,
                track_x,
                thumb_y,
                track_w,
                thumb_h,
                track_w * 0.5,
                col(theme::PRIMARY),
            );
        }

        cur_y += body_box_h;

        // Optional inline status hint strip
        if let Some((hb, hh, bg, rgb)) = hint_layout {
            cur_y += gap;
            draw_filled_rounded(&mut pixmap, x0, cur_y, inner_w, hh, 10.0 * scale, col(bg));
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &hb,
                &mut pixmap,
                x0 + 10.0 * scale,
                cur_y + 5.0 * scale,
                rgb,
            );
            cur_y += hh;
        }

        // Optional expandable 2x2 Follow-up Drawer
        if input.dialog.follow_up_open {
            cur_y += gap;
            let chip_w = (inner_w - drawer_gap) * 0.5;
            let drawer_items: [(AiDialogAction, &str, bool); 4] = [
                (
                    AiDialogAction::FollowUpExplain,
                    ui.btn_followup_explain,
                    false,
                ),
                (
                    AiDialogAction::FollowUpAlternative,
                    ui.btn_followup_alt,
                    false,
                ),
                (
                    AiDialogAction::FollowUpClipboard,
                    ui.btn_followup_clip,
                    false,
                ),
                (
                    AiDialogAction::CopyTerminalAsk,
                    ui.btn_followup_cli,
                    input.dialog.cmd_copied,
                ),
            ];
            for (i, (action, label, active)) in drawer_items.into_iter().enumerate() {
                let row = i / 2;
                let col_idx = i % 2;
                let cx = x0 + (col_idx as f32) * (chip_w + drawer_gap);
                let cy = cur_y + (row as f32) * (drawer_row_h + drawer_gap);
                let t_idx = targets.len();
                let hovered = input.hovered_idx == Some(t_idx) && !input.dialog.loading;
                let bg = if active {
                    [34, 58, 48, 240]
                } else if hovered {
                    theme::SURFACE_TONAL_HOVER
                } else {
                    theme::SURFACE_TONAL
                };
                draw_filled_rounded(
                    &mut pixmap,
                    cx,
                    cy,
                    chip_w,
                    drawer_row_h,
                    11.0 * scale,
                    col(bg),
                );
                draw_rounded_stroke(
                    &mut pixmap,
                    RoundRect {
                        x: cx,
                        y: cy,
                        w: chip_w,
                        h: drawer_row_h,
                        r: 11.0 * scale,
                    },
                    col(if active {
                        [158, 206, 106, 160]
                    } else if hovered {
                        [187, 154, 247, 180]
                    } else {
                        theme::OUTLINE_SUBTLE
                    }),
                    0.85 * scale,
                );
                let txt_rgb = if input.dialog.loading {
                    theme::TEXT_SECONDARY
                } else if active {
                    [158, 206, 106]
                } else {
                    theme::TEXT_PRIMARY
                };
                let (lb, lw, _) = self.shape_text(
                    label,
                    11.0 * scale,
                    15.0 * scale,
                    chip_w - 10.0 * scale,
                    Weight::MEDIUM,
                );
                draw_buffer_glyphs(
                    &mut self.font_system,
                    &mut self.swash_cache,
                    &lb,
                    &mut pixmap,
                    cx + (chip_w - lw) * 0.5,
                    cy + 7.5 * scale,
                    txt_rgb,
                );
                targets.push(AiDialogHitTarget {
                    rect: scaled_rect(cx, cy, chip_w, drawer_row_h, scale),
                    action,
                });
            }
            cur_y += drawer_h;
        }

        cur_y += gap;

        // Footer: Copy | Follow-up ▾/▴ | Close
        let btn_gap = 7.0 * scale;
        let btn_w = (inner_w - btn_gap * 2.0) / 3.0;

        let copy_idx = targets.len();
        let copy_bg = if input.hovered_idx == Some(copy_idx) {
            col(theme::PRIMARY_CONTAINER_HOVER)
        } else {
            col(theme::PRIMARY_CONTAINER)
        };
        draw_filled_rounded(
            &mut pixmap,
            x0,
            cur_y,
            btn_w,
            footer_h,
            17.0 * scale,
            copy_bg,
        );
        let copy_lbl = if input.dialog.copied {
            ui.btn_copied
        } else {
            ui.btn_copy_fix
        };
        let (cb, cw, _) = self.shape_text(
            copy_lbl,
            11.2 * scale,
            16.0 * scale,
            btn_w - 8.0 * scale,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &cb,
            &mut pixmap,
            x0 + (btn_w - cw) * 0.5,
            cur_y + 9.0 * scale,
            [230, 236, 255],
        );
        targets.push(AiDialogHitTarget {
            rect: scaled_rect(x0, cur_y, btn_w, footer_h, scale),
            action: AiDialogAction::Copy,
        });

        let fu_x = x0 + btn_w + btn_gap;
        let fu_idx = targets.len();
        let fu_bg = if input.dialog.follow_up_open {
            if input.hovered_idx == Some(fu_idx) {
                col([88, 68, 126, 245])
            } else {
                col([72, 56, 108, 240])
            }
        } else if input.hovered_idx == Some(fu_idx) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            fu_x,
            cur_y,
            btn_w,
            footer_h,
            17.0 * scale,
            fu_bg,
        );
        let fu_lbl = format!(
            "{} {}",
            ui.btn_follow_up,
            if input.dialog.follow_up_open {
                "▴"
            } else {
                "▾"
            }
        );
        let (fb, fw, _) = self.shape_text(
            &fu_lbl,
            11.2 * scale,
            16.0 * scale,
            btn_w - 8.0 * scale,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &fb,
            &mut pixmap,
            fu_x + (btn_w - fw) * 0.5,
            cur_y + 9.0 * scale,
            if input.dialog.follow_up_open {
                [235, 224, 255]
            } else {
                theme::TEXT_PRIMARY
            },
        );
        targets.push(AiDialogHitTarget {
            rect: scaled_rect(fu_x, cur_y, btn_w, footer_h, scale),
            action: AiDialogAction::ToggleFollowUp,
        });

        let close_btn_x = fu_x + btn_w + btn_gap;
        let close_btn_idx = targets.len();
        let close_btn_bg = if input.hovered_idx == Some(close_btn_idx) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(
            &mut pixmap,
            close_btn_x,
            cur_y,
            btn_w,
            footer_h,
            17.0 * scale,
            close_btn_bg,
        );
        let (clb, clw, _) = self.shape_text(
            ui.btn_close,
            11.2 * scale,
            16.0 * scale,
            btn_w - 8.0 * scale,
            Weight::MEDIUM,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &clb,
            &mut pixmap,
            close_btn_x + (btn_w - clw) * 0.5,
            cur_y + 9.0 * scale,
            theme::TEXT_PRIMARY,
        );
        targets.push(AiDialogHitTarget {
            rect: scaled_rect(close_btn_x, cur_y, btn_w, footer_h, scale),
            action: AiDialogAction::Close,
        });

        CachedDialog {
            graphic: CachedGraphic {
                pixmap,
                logical_w,
                logical_h,
            },
            targets,
            max_scroll_y,
        }
    }
}
