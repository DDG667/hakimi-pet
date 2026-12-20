use crate::core::config::AppConfig;
use crate::core::i18n::{Language, format_pomo_tile_sub, ui_strings};
use crate::core::mood::BubbleStyle;
use crate::core::pet::{MenuAction, MenuPage, Rect, SliderKind};
use crate::platform::HwStatus;
use crate::render::theme::{self, col};
use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, Weight, Wrap,
    fontdb,
};
use std::collections::HashMap;
use tiny_skia::{
    Color, FillRule, Paint, Path, PathBuilder, Pixmap, PremultipliedColorU8, Rect as SkRect,
    Stroke, Transform,
};

const SHADOW_PAD: f32 = 8.0;
const BUBBLE_TAIL_H: f32 = 7.0;

pub struct CachedGraphic {
    pub pixmap: Pixmap,
    pub logical_w: i32,
    pub logical_h: i32,
}

#[derive(Debug, Clone)]
pub enum MenuHitTarget {
    Click {
        rect: Rect,
        action: MenuAction,
    },
    Slider {
        rect: Rect,
        track_rect: Rect,
        kind: SliderKind,
    },
}

pub struct CachedMenu {
    pub graphic: CachedGraphic,
    pub targets: Vec<MenuHitTarget>,
}

#[derive(Hash, PartialEq, Eq, Clone)]
struct BubbleKey {
    text: String,
    style: BubbleStyle,
    above: bool,
    tail_x: i32,
    scale_120: u32,
}

#[derive(Hash, PartialEq, Eq, Clone)]
struct MenuKey {
    lang: Language,
    page: MenuPage,
    roast_disabled: bool,
    scale_100: i32,
    normal_op_100: i32,
    stealth_op_100: i32,
    auto_hide_fs: bool,
    media_toast: bool,
    late_night: bool,
    animations: bool,
    status_pill: String,
    pomodoro_mins_rem: Option<u64>,
    hovered_idx: Option<usize>,
    scale_120: u32,
}

pub struct MenuRenderInput<'a> {
    pub lang: Language,
    pub page: MenuPage,
    pub roast_disabled: bool,
    pub config: &'a AppConfig,
    pub hw: &'a HwStatus,
    pub media_playing: bool,
    pub pomodoro_rem_secs: Option<u64>,
    pub hovered_idx: Option<usize>,
}

fn load_essential_font_system() -> FontSystem {
    let mut db = fontdb::Database::new();
    let mut loaded = 0usize;

    #[cfg(not(target_os = "windows"))]
    let candidates = [
        "/usr/share/fonts/noto/NotoSans-Medium.ttf",
        "/usr/share/fonts/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Medium.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc",
        "/usr/share/fonts/noto/NotoColorEmoji.ttf",
    ];

    #[cfg(target_os = "windows")]
    let candidates = [
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\msyhbd.ttc",
        r"C:\Windows\Fonts\YuGothM.ttc",
        r"C:\Windows\Fonts\meiryo.ttc",
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\seguiemj.ttf",
    ];

    for path in candidates {
        if std::path::Path::new(path).exists() && db.load_font_file(path).is_ok() {
            loaded += 1;
        }
    }

    if loaded >= 2 {
        #[cfg(not(target_os = "windows"))]
        db.set_sans_serif_family("Noto Sans");
        #[cfg(target_os = "windows")]
        db.set_sans_serif_family("Microsoft YaHei");
        FontSystem::new_with_locale_and_db("zh-CN".to_string(), db)
    } else {
        FontSystem::new()
    }
}

pub struct TextRenderer {
    font_system: FontSystem,
    swash_cache: SwashCache,
    bubble_cache: HashMap<BubbleKey, CachedGraphic>,
    menu_cache: HashMap<MenuKey, CachedMenu>,
}

impl TextRenderer {
    pub fn new() -> Self {
        Self {
            font_system: load_essential_font_system(),
            swash_cache: SwashCache::new(),
            bubble_cache: HashMap::new(),
            menu_cache: HashMap::new(),
        }
    }

    pub fn measure_bubble_size(&mut self, text: &str, scale: f64) -> (i32, i32) {
        let s = scale as f32;
        let clipped = clip_bubble_text(text);
        let (_, text_w, text_h) = self.shape_text(&clipped, 13.5 * s, 19.5 * s, 248.0 * s, Weight::MEDIUM);
        let box_w = text_w + 28.0 * s;
        let box_h = text_h + 20.0 * s;
        let total_w = (box_w + SHADOW_PAD * 2.0 * s).ceil() as u32;
        let total_h = (box_h + (SHADOW_PAD * 2.0 + BUBBLE_TAIL_H) * s).ceil() as u32;
        (
            (total_w as f32 / s).ceil() as i32,
            (total_h as f32 / s).ceil() as i32,
        )
    }

    pub fn get_bubble(
        &mut self,
        text: &str,
        style: BubbleStyle,
        above: bool,
        tail_x: i32,
        scale: f64,
    ) -> &CachedGraphic {
        let clipped = clip_bubble_text(text);
        let scale_120 = (scale * 120.0).round().max(60.0) as u32;
        let key = BubbleKey {
            text: clipped.clone(),
            style,
            above,
            tail_x,
            scale_120,
        };
        if !self.bubble_cache.contains_key(&key) {
            let graphic = self.render_bubble(&clipped, style, above, tail_x as f32, scale as f32);
            if self.bubble_cache.len() > 32 {
                self.bubble_cache.clear();
            }
            self.bubble_cache.insert(key.clone(), graphic);
        }
        &self.bubble_cache[&key]
    }

    pub fn get_menu(&mut self, input: &MenuRenderInput<'_>, scale: f64) -> &CachedMenu {
        let scale_120 = (scale * 120.0).round().max(60.0) as u32;
        let status_pill =
            format_status_pill(input.lang, input.hw, input.media_playing, input.pomodoro_rem_secs);
        let key = MenuKey {
            lang: input.lang,
            page: input.page,
            roast_disabled: input.roast_disabled,
            scale_100: (input.config.scale * 100.0).round() as i32,
            normal_op_100: (input.config.normal_opacity * 100.0).round() as i32,
            stealth_op_100: (input.config.stealth_opacity * 100.0).round() as i32,
            auto_hide_fs: input.config.auto_hide_fullscreen,
            media_toast: input.config.media_toast,
            late_night: input.config.late_night_care,
            animations: input.config.animations,
            status_pill: status_pill.clone(),
            pomodoro_mins_rem: input.pomodoro_rem_secs.map(|s| s / 60),
            hovered_idx: input.hovered_idx,
            scale_120,
        };

        if !self.menu_cache.contains_key(&key) {
            let menu = match input.page {
                MenuPage::QuickActions => {
                    self.render_quick_actions(input, &status_pill, scale as f32)
                }
                MenuPage::Settings => self.render_settings(input, scale as f32),
            };
            if self.menu_cache.len() > 24 {
                self.menu_cache.clear();
            }
            self.menu_cache.insert(key.clone(), menu);
        }
        &self.menu_cache[&key]
    }

    fn shape_text(
        &mut self,
        text: &str,
        font_size: f32,
        line_height: f32,
        max_w: f32,
        weight: Weight,
    ) -> (Buffer, f32, f32) {
        let mut buffer = Buffer::new(&mut self.font_system, Metrics::new(font_size, line_height));
        buffer.set_wrap(Wrap::WordOrGlyph);
        buffer.set_size(Some(max_w), None);

        let attrs = Attrs::new().family(Family::SansSerif).weight(weight);
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.font_system, false);

        let mut measured_w: f32 = 0.0;
        let mut line_count: usize = 0;
        for run in buffer.layout_runs() {
            measured_w = measured_w.max(run.line_w);
            line_count += 1;
        }
        let measured_h = (line_count.max(1) as f32) * line_height;
        (buffer, measured_w.ceil().max(12.0), measured_h.ceil())
    }

    fn render_bubble(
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
            BubbleStyle::Normal => (col(theme::BUBBLE_NORMAL_BG), col(theme::BUBBLE_NORMAL_BORDER), (10, 12, 22)),
            BubbleStyle::Roast => (col(theme::BUBBLE_ROAST_BG), col(theme::BUBBLE_ROAST_BORDER), (14, 10, 24)),
            BubbleStyle::Angry => (col(theme::BUBBLE_ANGRY_BG), col(theme::BUBBLE_ANGRY_BORDER), (22, 8, 16)),
        };

        let box_x = shadow;
        let box_y = if above { shadow } else { shadow + tail_h };
        let tail_cx = (tail_x_logical * scale).clamp(box_x + radius + 8.0 * scale, box_x + box_w - radius - 8.0 * scale);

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
                pixmap.stroke_path(&edge_path, &stroke_paint, &stroke, Transform::identity(), None);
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

    fn render_quick_actions(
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

        let total_w = (card_w + shadow * 2.0).ceil() as u32;
        let total_h = (card_h + shadow * 2.0).ceil() as u32;
        let logical_w = (total_w as f32 / scale).ceil() as i32;
        let logical_h = (total_h as f32 / scale).ceil() as i32;

        let mut pixmap = Pixmap::new(total_w.max(1), total_h.max(1))
            .unwrap_or_else(|| Pixmap::new(1, 1).unwrap());

        draw_soft_shadow(
            &mut pixmap,
            RoundRect {
                x: shadow,
                y: shadow,
                w: card_w,
                h: card_h,
                r: radius,
            },
            (8, 10, 18),
            scale,
        );
        draw_rounded_box(
            &mut pixmap,
            RoundRect {
                x: shadow,
                y: shadow,
                w: card_w,
                h: card_h,
                r: radius,
            },
            col(theme::SURFACE_CONTAINER),
            col(theme::OUTLINE_SUBTLE),
            1.25 * scale,
        );

        let x0 = shadow + pad;
        let mut cur_y = shadow + pad;

        let ui = ui_strings(input.lang);

        // 1. Header
        let (title_buf, _, _) =
            self.shape_text(ui.app_title, 13.5 * scale, 18.0 * scale, 120.0 * scale, Weight::BOLD);
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &title_buf,
            &mut pixmap,
            x0 + 2.0 * scale,
            cur_y + 4.0 * scale,
            theme::TEXT_PRIMARY,
        );

        let (pill_buf, pill_tw, _) =
            self.shape_text(status_pill, 11.0 * scale, 15.0 * scale, 145.0 * scale, Weight::MEDIUM);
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
        let pom_sub =
            format_pomo_tile_sub(input.lang, input.pomodoro_rem_secs, input.config.pomodoro_mins);
        let pom_active = input.pomodoro_rem_secs.is_some();

        let tiles: [(&str, &str, bool, MenuAction); 4] = [
            (ui.tile_sleep_title, ui.tile_sleep_sub, false, MenuAction::EnterStealth),
            (ui.tile_pose_title, ui.tile_pose_sub, false, MenuAction::RandomPose),
            (ui.tile_pomo_title, &pom_sub, pom_active, MenuAction::TogglePomodoro),
            (ui.tile_settings_title, ui.tile_settings_sub, false, MenuAction::OpenSettings),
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

            let (tb, _, _) =
                self.shape_text(title, 12.5 * scale, 16.0 * scale, tile_w - 18.0 * scale, Weight::BOLD);
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &tb,
                &mut pixmap,
                tx + 11.0 * scale,
                ty + 9.0 * scale,
                theme::TEXT_PRIMARY,
            );

            let (sb, _, _) =
                self.shape_text(sub, 10.5 * scale, 14.0 * scale, tile_w - 18.0 * scale, Weight::MEDIUM);
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &sb,
                &mut pixmap,
                tx + 11.0 * scale,
                ty + 30.0 * scale,
                if *active { [204, 210, 255] } else { theme::TEXT_SECONDARY },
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
        draw_filled_rounded(&mut pixmap, x0, cur_y, switch_w, switch_h, 14.0 * scale, row_bg);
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
            let (lb, lw, _) =
                self.shape_text(label, 12.5 * scale, 17.0 * scale, tile_w - 16.0 * scale, Weight::BOLD);
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &lb,
                &mut pixmap,
                bx + (tile_w - lw) * 0.5,
                cur_y + 9.0 * scale,
                if *is_danger { [247, 150, 170] } else { theme::TEXT_PRIMARY },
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

    fn render_settings(&mut self, input: &MenuRenderInput<'_>, scale: f32) -> CachedMenu {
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
            + switch_h * 4.0
            + gap * 3.0
            + pad;

        let total_w = (card_w + shadow * 2.0).ceil() as u32;
        let total_h = (card_h + shadow * 2.0).ceil() as u32;
        let logical_w = (total_w as f32 / scale).ceil() as i32;
        let logical_h = (total_h as f32 / scale).ceil() as i32;

        let mut pixmap = Pixmap::new(total_w.max(1), total_h.max(1))
            .unwrap_or_else(|| Pixmap::new(1, 1).unwrap());

        draw_soft_shadow(
            &mut pixmap,
            RoundRect {
                x: shadow,
                y: shadow,
                w: card_w,
                h: card_h,
                r: radius,
            },
            (8, 10, 18),
            scale,
        );
        draw_rounded_box(
            &mut pixmap,
            RoundRect {
                x: shadow,
                y: shadow,
                w: card_w,
                h: card_h,
                r: radius,
            },
            col(theme::SURFACE_CONTAINER),
            col(theme::OUTLINE_SUBTLE),
            1.25 * scale,
        );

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
        draw_filled_rounded(&mut pixmap, x0, cur_y, back_w, header_h, 15.0 * scale, back_bg);
        let (bb, bw, _) = self.shape_text(ui.btn_back, 11.5 * scale, 16.0 * scale, back_w, Weight::BOLD);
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

        let (ht, hw_t, _) =
            self.shape_text(ui.settings_title, 13.0 * scale, 18.0 * scale, 110.0 * scale, Weight::BOLD);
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
        draw_filled_rounded(&mut pixmap, rst_x, cur_y, rst_w, header_h, 15.0 * scale, rst_bg);
        let (rb, rw, _) = self.shape_text(ui.btn_defaults, 11.5 * scale, 16.0 * scale, rst_w, Weight::MEDIUM);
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
        draw_filled_rounded(&mut pixmap, x0, cur_y, inner_w, lang_row_h, 12.0 * scale, lang_bg);
        let (lb, _, _) =
            self.shape_text(ui.row_language, 12.0 * scale, 16.0 * scale, inner_w - 92.0 * scale, Weight::MEDIUM);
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
            let bg = if input.hovered_idx == Some(idx_counter) {
                col(theme::SURFACE_TONAL_HOVER)
            } else {
                col(theme::SURFACE_TONAL)
            };
            draw_filled_rounded(&mut pixmap, x0, sy, inner_w, slider_h, 14.0 * scale, bg);

            let (lb, _, _) =
                self.shape_text(label, 11.5 * scale, 15.0 * scale, inner_w - 70.0 * scale, Weight::MEDIUM);
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &lb,
                &mut pixmap,
                x0 + 12.0 * scale,
                sy + 6.0 * scale,
                theme::TEXT_PRIMARY,
            );

            let (vb, vw, _) =
                self.shape_text(val_txt, 11.5 * scale, 15.0 * scale, 60.0 * scale, Weight::BOLD);
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &vb,
                &mut pixmap,
                x0 + inner_w - 12.0 * scale - vw,
                sy + 6.0 * scale,
                [125, 207, 255],
            );

            let track_x = x0 + 14.0 * scale;
            let track_w = inner_w - 28.0 * scale;
            let track_y = sy + 30.0 * scale;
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
            draw_circle(&mut pixmap, thumb_x, thumb_y, 7.5 * scale, col(theme::PRIMARY));
            draw_circle(&mut pixmap, thumb_x, thumb_y, 5.2 * scale, col(theme::SLIDER_THUMB));

            targets.push(MenuHitTarget::Slider {
                rect: scaled_rect(x0, sy, inner_w, slider_h, scale),
                track_rect: scaled_rect(track_x, sy + 20.0 * scale, track_w, 24.0 * scale, scale),
                kind: *kind,
            });
            idx_counter += 1;
        }

        cur_y += slider_h * 3.0 + gap * 2.0 + 10.0 * scale;

        // 4 Material 3 Switches
        let switches: [(&str, bool, MenuAction); 4] = [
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
        ];

        for (i, (label, on, action)) in switches.iter().enumerate() {
            let swy = cur_y + (i as f32) * (switch_h + gap);
            let bg = if input.hovered_idx == Some(idx_counter) {
                col(theme::SURFACE_TONAL_HOVER)
            } else {
                col(theme::SURFACE_TONAL)
            };
            draw_filled_rounded(&mut pixmap, x0, swy, inner_w, switch_h, 12.0 * scale, bg);
            let (lb, _, _) =
                self.shape_text(label, 12.0 * scale, 16.0 * scale, inner_w - 64.0 * scale, Weight::MEDIUM);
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

fn format_status_pill(lang: Language, hw: &HwStatus, media_playing: bool, pom_rem: Option<u64>) -> String {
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

fn clip_bubble_text(text: &str) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(180).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

fn scaled_rect(x: f32, y: f32, w: f32, h: f32, scale: f32) -> Rect {
    Rect::new(
        (x / scale).floor() as i32,
        (y / scale).floor() as i32,
        (w / scale).ceil() as i32,
        (h / scale).ceil() as i32,
    )
}

fn draw_m3_switch(pixmap: &mut Pixmap, x: f32, y: f32, on: bool, scale: f32) {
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
    let thumb_cx = if on { x + w - 11.0 * scale } else { x + 11.0 * scale };
    let thumb_cy = y + h * 0.5;
    let thumb_col = if on {
        col(theme::SWITCH_THUMB_ON)
    } else {
        col(theme::SWITCH_THUMB_OFF)
    };
    draw_circle(pixmap, thumb_cx, thumb_cy, thumb_r, thumb_col);
}

fn draw_circle(pixmap: &mut Pixmap, cx: f32, cy: f32, r: f32, color: Color) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
        let mut paint = Paint::default();
        paint.set_color(color);
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

fn draw_filled_rounded(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, fill: Color) {
    if let Some(path) = rounded_rect_path(x, y, w, h, r) {
        let mut paint = Paint::default();
        paint.set_color(fill);
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

#[derive(Clone, Copy)]
struct RoundRect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
}

fn draw_rounded_stroke(pixmap: &mut Pixmap, rect: RoundRect, border: Color, border_w: f32) {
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

fn draw_soft_shadow(pixmap: &mut Pixmap, rect: RoundRect, rgb: (u8, u8, u8), scale: f32) {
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
            pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
}

fn draw_rounded_box(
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

fn draw_buffer_glyphs(
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    buffer: &Buffer,
    pixmap: &mut Pixmap,
    origin_x: f32,
    origin_y: f32,
    text_rgb: [u8; 3],
) {
    let pw = pixmap.width() as i32;
    let ph = pixmap.height() as i32;
    let pixels = pixmap.pixels_mut();

    for run in buffer.layout_runs() {
        for glyph in run.glyphs.iter() {
            let physical = glyph.physical((origin_x, origin_y + run.line_y), 1.0);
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
                        if py < 0 || py >= ph {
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
                            blend_straight_pixel(dst, text_rgb[0], text_rgb[1], text_rgb[2], a);
                        }
                    }
                }
                SwashContent::SubpixelMask => {
                    for row in 0..gh {
                        let py = gy0 + row;
                        if py < 0 || py >= ph {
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
                            blend_straight_pixel(dst, text_rgb[0], text_rgb[1], text_rgb[2], a);
                        }
                    }
                }
                SwashContent::Color => {
                    for row in 0..gh {
                        let py = gy0 + row;
                        if py < 0 || py >= ph {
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
