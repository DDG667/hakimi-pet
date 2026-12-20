use super::SHADOW_PAD;
use crate::core::pet::Rect;
use crate::render::theme::{self, col};
use cosmic_text::{Buffer, FontSystem, SwashCache, SwashContent};
use tiny_skia::{
    Color, FillRule, Paint, Path, PathBuilder, Pixmap, PremultipliedColorU8, Rect as SkRect,
    Stroke, Transform,
};

pub(super) fn scaled_rect(x: f32, y: f32, w: f32, h: f32, scale: f32) -> Rect {
    Rect::new(
        (x / scale).floor() as i32,
        (y / scale).floor() as i32,
        (w / scale).ceil() as i32,
        (h / scale).ceil() as i32,
    )
}

pub(super) fn draw_m3_switch(pixmap: &mut Pixmap, x: f32, y: f32, on: bool, scale: f32) {
    let w = 38.0 * scale;
    let h = 22.0 * scale;
    let track_col = if on {
        col(theme::SWITCH_TRACK_ON)
    } else {
        col(theme::SWITCH_TRACK_OFF)
    };
    draw_filled_rounded(pixmap, x, y, w, h, h * 0.5, track_col);
    if !on {
        draw_rounded_stroke(
            pixmap,
            RoundRect {
                x,
                y,
                w,
                h,
                r: h * 0.5,
            },
            col(theme::OUTLINE_SUBTLE),
            1.0 * scale,
        );
    }
    let thumb_r = if on { 7.5 * scale } else { 6.0 * scale };
    let thumb_cx = if on {
        x + w - 11.0 * scale
    } else {
        x + 11.0 * scale
    };
    let thumb_cy = y + h * 0.5;
    let thumb_col = if on {
        col(theme::SWITCH_THUMB_ON)
    } else {
        col(theme::SWITCH_THUMB_OFF)
    };
    draw_circle(pixmap, thumb_cx, thumb_cy, thumb_r, thumb_col);
}

pub(super) fn draw_circle(pixmap: &mut Pixmap, cx: f32, cy: f32, r: f32, color: Color) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
        let mut paint = Paint::default();
        paint.set_color(color);
        paint.anti_alias = true;
        pixmap.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

pub(super) fn draw_filled_rounded(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    fill: Color,
) {
    if let Some(path) = rounded_rect_path(x, y, w, h, r) {
        let mut paint = Paint::default();
        paint.set_color(fill);
        paint.anti_alias = true;
        pixmap.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

#[derive(Clone, Copy)]
pub(super) struct RoundRect {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
    pub(super) r: f32,
}

pub(super) fn draw_rounded_stroke(
    pixmap: &mut Pixmap,
    rect: RoundRect,
    border: Color,
    border_w: f32,
) {
    let inset = border_w * 0.5;
    if let Some(stroke_path) = rounded_rect_path(
        rect.x + inset,
        rect.y + inset,
        (rect.w - border_w).max(1.0),
        (rect.h - border_w).max(1.0),
        (rect.r - inset).max(0.0),
    ) {
        let mut stroke_paint = Paint::default();
        stroke_paint.set_color(border);
        stroke_paint.anti_alias = true;
        let stroke = Stroke {
            width: border_w,
            ..Default::default()
        };
        pixmap.stroke_path(
            &stroke_path,
            &stroke_paint,
            &stroke,
            Transform::identity(),
            None,
        );
    }
}

pub(super) fn begin_card_pixmap(
    card_w: f32,
    card_h: f32,
    radius: f32,
    scale: f32,
) -> (Pixmap, i32, i32) {
    let shadow = SHADOW_PAD * scale;
    let total_w = (card_w + shadow * 2.0).ceil() as u32;
    let total_h = (card_h + shadow * 2.0).ceil() as u32;
    let logical_w = (total_w as f32 / scale).ceil() as i32;
    let logical_h = (total_h as f32 / scale).ceil() as i32;

    let mut pixmap =
        Pixmap::new(total_w.max(1), total_h.max(1)).unwrap_or_else(|| Pixmap::new(1, 1).unwrap());

    let rect = RoundRect {
        x: shadow,
        y: shadow,
        w: card_w,
        h: card_h,
        r: radius,
    };
    draw_soft_shadow(&mut pixmap, rect, (8, 10, 18), scale);
    draw_rounded_box(
        &mut pixmap,
        rect,
        col(theme::SURFACE_CONTAINER),
        col(theme::OUTLINE_SUBTLE),
        1.25 * scale,
    );
    (pixmap, logical_w, logical_h)
}

pub(super) fn draw_soft_shadow(
    pixmap: &mut Pixmap,
    rect: RoundRect,
    rgb: (u8, u8, u8),
    scale: f32,
) {
    let layers = [(3.8, 22u8), (2.2, 34u8), (1.0, 44u8)];
    for (expand, alpha) in layers {
        let ex = expand * scale;
        let dy = 2.4 * scale;
        if let Some(path) = rounded_rect_path(
            rect.x - ex,
            rect.y + dy - ex,
            rect.w + ex * 2.0,
            rect.h + ex * 2.0,
            rect.r + ex * 0.5,
        ) {
            let mut paint = Paint::default();
            paint.set_color(Color::from_rgba8(rgb.0, rgb.1, rgb.2, alpha));
            paint.anti_alias = true;
            pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
}

pub(super) fn draw_rounded_box(
    pixmap: &mut Pixmap,
    rect: RoundRect,
    fill: Color,
    border: Color,
    border_w: f32,
) {
    draw_filled_rounded(pixmap, rect.x, rect.y, rect.w, rect.h, rect.r, fill);
    draw_rounded_stroke(pixmap, rect, border, border_w);
}

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    if r <= 0.1 {
        let mut pb = PathBuilder::new();
        pb.push_rect(SkRect::from_xywh(x, y, w, h)?);
        return pb.finish();
    }
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

pub(super) fn draw_buffer_glyphs(
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    buffer: &Buffer,
    pixmap: &mut Pixmap,
    origin_x: f32,
    origin_y: f32,
    text_rgb: [u8; 3],
) {
    let ph = pixmap.height() as i32;
    draw_buffer_glyphs_clipped(
        font_system,
        swash_cache,
        buffer,
        pixmap,
        origin_x,
        origin_y,
        text_rgb,
        0,
        ph,
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_buffer_glyphs_clipped(
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    buffer: &Buffer,
    pixmap: &mut Pixmap,
    origin_x: f32,
    origin_y: f32,
    text_rgb: [u8; 3],
    clip_y_min: i32,
    clip_y_max: i32,
) {
    let pw = pixmap.width() as i32;
    let ph = pixmap.height() as i32;
    let y_lo = clip_y_min.max(0);
    let y_hi = clip_y_max.min(ph);
    let pixels = pixmap.pixels_mut();

    for run in buffer.layout_runs() {
        for glyph in run.glyphs.iter() {
            let physical = glyph.physical((origin_x, origin_y + run.line_y), 1.0);
            let rgb = glyph
                .color_opt
                .map(|c| [c.r(), c.g(), c.b()])
                .unwrap_or(text_rgb);
            let Some(img) = swash_cache.get_image(font_system, physical.cache_key) else {
                continue;
            };
            let gx0 = physical.x + img.placement.left;
            let gy0 = physical.y - img.placement.top;
            let gw = img.placement.width as i32;
            let gh = img.placement.height as i32;
            if gw <= 0 || gh <= 0 {
                continue;
            }

            match img.content {
                SwashContent::Mask => {
                    for row in 0..gh {
                        let py = gy0 + row;
                        if py < y_lo || py >= y_hi {
                            continue;
                        }
                        for col in 0..gw {
                            let px = gx0 + col;
                            if px < 0 || px >= pw {
                                continue;
                            }
                            let a = img.data[(row * gw + col) as usize];
                            if a == 0 {
                                continue;
                            }
                            let dst = &mut pixels[(py * pw + px) as usize];
                            blend_straight_pixel(dst, rgb[0], rgb[1], rgb[2], a);
                        }
                    }
                }
                SwashContent::SubpixelMask => {
                    for row in 0..gh {
                        let py = gy0 + row;
                        if py < y_lo || py >= y_hi {
                            continue;
                        }
                        for col in 0..gw {
                            let px = gx0 + col;
                            if px < 0 || px >= pw {
                                continue;
                            }
                            let idx = ((row * gw + col) as usize) * 4;
                            let a = ((img.data[idx] as u16
                                + img.data[idx + 1] as u16
                                + img.data[idx + 2] as u16)
                                / 3) as u8;
                            if a == 0 {
                                continue;
                            }
                            let dst = &mut pixels[(py * pw + px) as usize];
                            blend_straight_pixel(dst, rgb[0], rgb[1], rgb[2], a);
                        }
                    }
                }
                SwashContent::Color => {
                    for row in 0..gh {
                        let py = gy0 + row;
                        if py < y_lo || py >= y_hi {
                            continue;
                        }
                        for col in 0..gw {
                            let px = gx0 + col;
                            if px < 0 || px >= pw {
                                continue;
                            }
                            let idx = ((row * gw + col) as usize) * 4;
                            let r = img.data[idx];
                            let g = img.data[idx + 1];
                            let b = img.data[idx + 2];
                            let a = img.data[idx + 3];
                            if a == 0 {
                                continue;
                            }
                            let dst = &mut pixels[(py * pw + px) as usize];
                            blend_straight_pixel(dst, r, g, b, a);
                        }
                    }
                }
            }
        }
    }
}

#[inline]
fn blend_straight_pixel(dst: &mut PremultipliedColorU8, sr: u8, sg: u8, sb: u8, sa: u8) {
    let a = sa as u16;
    let sr_p = (sr as u16 * a + 127) / 255;
    let sg_p = (sg as u16 * a + 127) / 255;
    let sb_p = (sb as u16 * a + 127) / 255;

    let inv_a = 255 - a;
    let out_r = (sr_p + (dst.red() as u16 * inv_a + 127) / 255).min(255) as u8;
    let out_g = (sg_p + (dst.green() as u16 * inv_a + 127) / 255).min(255) as u8;
    let out_b = (sb_p + (dst.blue() as u16 * inv_a + 127) / 255).min(255) as u8;
    let out_a = (a + (dst.alpha() as u16 * inv_a + 127) / 255).min(255) as u8;

    if let Some(c) = PremultipliedColorU8::from_rgba(out_r, out_g, out_b, out_a) {
        *dst = c;
    }
}
