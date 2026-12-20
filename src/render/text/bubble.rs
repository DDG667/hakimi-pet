use super::primitives::{draw_buffer_glyphs, draw_rounded_box, draw_soft_shadow, RoundRect};
use super::{CachedGraphic, TextRenderer, BUBBLE_TAIL_H, SHADOW_PAD};
use crate::core::mood::BubbleStyle;
use crate::render::theme::{self, col};
use cosmic_text::Weight;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};

impl TextRenderer {
    pub(super) fn render_bubble(
        &mut self,
        text: &str,
        style: BubbleStyle,
        above: bool,
        tail_x_logical: f32,
        scale: f32,
    ) -> CachedGraphic {
        let font_size = 13.5 * scale;
        let line_height = 19.5 * scale;
        let max_text_w = 248.0 * scale;
        let pad_x = 14.0 * scale;
        let pad_y = 10.0 * scale;
        let shadow = SHADOW_PAD * scale;
        let tail_h = BUBBLE_TAIL_H * scale;
        let radius = 19.0 * scale;

        let (buffer, text_w, text_h) =
            self.shape_text(text, font_size, line_height, max_text_w, Weight::MEDIUM);
        let box_w = text_w + pad_x * 2.0;
        let box_h = text_h + pad_y * 2.0;
        let total_w = (box_w + shadow * 2.0).ceil() as u32;
        let total_h = (box_h + shadow * 2.0 + tail_h).ceil() as u32;

        let logical_w = (total_w as f32 / scale).ceil() as i32;
        let logical_h = (total_h as f32 / scale).ceil() as i32;

        let mut pixmap = Pixmap::new(total_w.max(1), total_h.max(1))
            .unwrap_or_else(|| Pixmap::new(1, 1).unwrap());

        let (bg_col, border_col, shadow_rgb) = match style {
            BubbleStyle::Normal => (
                col(theme::BUBBLE_NORMAL_BG),
                col(theme::BUBBLE_NORMAL_BORDER),
                (10, 12, 22),
            ),
            BubbleStyle::Roast => (
                col(theme::BUBBLE_ROAST_BG),
                col(theme::BUBBLE_ROAST_BORDER),
                (14, 10, 24),
            ),
            BubbleStyle::Angry => (
                col(theme::BUBBLE_ANGRY_BG),
                col(theme::BUBBLE_ANGRY_BORDER),
                (22, 8, 16),
            ),
        };

        let box_x = shadow;
        let box_y = if above { shadow } else { shadow + tail_h };
        let min_tail = box_x + radius + 8.0 * scale;
        let max_tail = box_x + box_w - radius - 8.0 * scale;
        let tail_cx = if min_tail <= max_tail {
            (tail_x_logical * scale).clamp(min_tail, max_tail)
        } else {
            box_x + box_w * 0.5
        };

        draw_soft_shadow(
            &mut pixmap,
            RoundRect {
                x: box_x,
                y: box_y,
                w: box_w,
                h: box_h,
                r: radius,
            },
            shadow_rgb,
            scale,
        );
        draw_rounded_box(
            &mut pixmap,
            RoundRect {
                x: box_x,
                y: box_y,
                w: box_w,
                h: box_h,
                r: radius,
            },
            bg_col,
            border_col,
            1.3 * scale,
        );

        // Draw smooth pointer tail
        let half_tw = 7.0 * scale;
        let mut pb = PathBuilder::new();
        if above {
            let base_y = box_y + box_h - 1.5 * scale;
            let tip_y = box_y + box_h + tail_h;
            pb.move_to(tail_cx - half_tw, base_y);
            pb.line_to(tail_cx, tip_y);
            pb.line_to(tail_cx + half_tw, base_y);
        } else {
            let base_y = box_y + 1.5 * scale;
            let tip_y = box_y - tail_h;
            pb.move_to(tail_cx - half_tw, base_y);
            pb.line_to(tail_cx, tip_y);
            pb.line_to(tail_cx + half_tw, base_y);
        }
        pb.close();
        if let Some(path) = pb.finish() {
            let mut fill = Paint::default();
            fill.set_color(bg_col);
            fill.anti_alias = true;
            pixmap.fill_path(&path, &fill, FillRule::Winding, Transform::identity(), None);

            // Tail outer edge stroke (skip base line)
            let mut edge_pb = PathBuilder::new();
            if above {
                let base_y = box_y + box_h - 0.5 * scale;
                let tip_y = box_y + box_h + tail_h;
                edge_pb.move_to(tail_cx - half_tw, base_y);
                edge_pb.line_to(tail_cx, tip_y);
                edge_pb.line_to(tail_cx + half_tw, base_y);
            } else {
                let base_y = box_y + 0.5 * scale;
                let tip_y = box_y - tail_h;
                edge_pb.move_to(tail_cx - half_tw, base_y);
                edge_pb.line_to(tail_cx, tip_y);
                edge_pb.line_to(tail_cx + half_tw, base_y);
            }
            if let Some(edge_path) = edge_pb.finish() {
                let mut stroke_paint = Paint::default();
                stroke_paint.set_color(border_col);
                stroke_paint.anti_alias = true;
                let stroke = Stroke {
                    width: 1.25 * scale,
                    ..Default::default()
                };
                pixmap.stroke_path(
                    &edge_path,
                    &stroke_paint,
                    &stroke,
                    Transform::identity(),
                    None,
                );
            }
        }

        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &buffer,
            &mut pixmap,
            box_x + pad_x,
            box_y + pad_y,
            theme::TEXT_PRIMARY,
        );

        CachedGraphic {
            pixmap,
            logical_w,
            logical_h,
        }
    }
}

pub(super) fn clip_bubble_text(text: &str) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(180).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}
