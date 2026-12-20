use crate::core::config::{
    AI_FORMAT_OPTIONS, AI_PROVIDERS, ApiKeySource, AppConfig, normalize_api_format,
    normalize_provider_id,
};
use crate::core::i18n::{
    Language, format_about_update_status, format_memory_turns_badge, format_pomo_tile_sub,
    ui_strings,
};
use crate::core::mood::BubbleStyle;
use crate::core::pet::{
    AiDialogAction, AiDialogState, AiDialogTurn, MenuAction, MenuPage, Rect, SliderKind,
};
use crate::core::update::{APP_AUTHOR, APP_REPO_SHORT, APP_VERSION, UpdateStatus};
use crate::platform::HwStatus;
use crate::render::theme::{self, col};
use cosmic_text::{
    Attrs, Buffer, Color as CtColor, Family, FontSystem, Metrics, Shaping, Style as CtStyle,
    SwashCache, SwashContent, Weight, Wrap, fontdb,
};
use std::collections::HashMap;
use tiny_skia::{
    Color, FillRule, Paint, Path, PathBuilder, Pixmap, PixmapPaint, PremultipliedColorU8,
    Rect as SkRect, Stroke, Transform,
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

#[derive(Debug, Clone)]
pub struct AiDialogHitTarget {
    pub rect: Rect,
    pub action: AiDialogAction,
}

pub struct CachedDialog {
    pub graphic: CachedGraphic,
    pub targets: Vec<AiDialogHitTarget>,
    pub max_scroll_y: i32,
}

#[derive(Hash, PartialEq, Eq, Clone)]
struct AiDialogKey {
    lang: Language,
    title: String,
    summary: String,
    turns: Vec<AiDialogTurn>,
    copied: bool,
    cmd_copied: bool,
    follow_up_open: bool,
    loading: bool,
    status_hint: Option<String>,
    scroll_y: i32,
    hovered_idx: Option<usize>,
    scale_120: u32,
}

pub struct AiDialogRenderInput<'a> {
    pub lang: Language,
    pub dialog: &'a AiDialogState,
    pub hovered_idx: Option<usize>,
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
    ai_enabled: bool,
    ai_provider: String,
    ai_format: String,
    ai_model: String,
    ai_key_src: u8,
    ai_poke_100: i32,
    ai_cooldown_sec: u64,
    ai_react_mask: u8,
    ai_memory_turns: usize,
    ai_memory_used: usize,
    update_status: UpdateStatus,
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
    pub ai_memory_used: usize,
    pub update_status: &'a UpdateStatus,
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
    last_menu_key: Option<MenuKey>,
    dialog_cache: HashMap<AiDialogKey, CachedDialog>,
    last_dialog_key: Option<AiDialogKey>,
}

impl TextRenderer {
    pub fn new() -> Self {
        Self {
            font_system: load_essential_font_system(),
            swash_cache: SwashCache::new(),
            bubble_cache: HashMap::new(),
            menu_cache: HashMap::new(),
            last_menu_key: None,
            dialog_cache: HashMap::new(),
            last_dialog_key: None,
        }
    }

    pub fn last_cached_menu(&self) -> Option<&CachedMenu> {
        self.last_menu_key
            .as_ref()
            .and_then(|k| self.menu_cache.get(k))
    }

    pub fn last_cached_dialog(&self) -> Option<&CachedDialog> {
        self.last_dialog_key
            .as_ref()
            .and_then(|k| self.dialog_cache.get(k))
    }

    pub fn get_ai_dialog(&mut self, input: &AiDialogRenderInput<'_>, scale: f64) -> &CachedDialog {
        let scale_120 = (scale * 120.0).round().max(60.0) as u32;
        let key = AiDialogKey {
            lang: input.lang,
            title: input.dialog.title.clone(),
            summary: input.dialog.summary.clone(),
            turns: input.dialog.turns.clone(),
            copied: input.dialog.copied,
            cmd_copied: input.dialog.cmd_copied,
            follow_up_open: input.dialog.follow_up_open,
            loading: input.dialog.loading,
            status_hint: input.dialog.status_hint.clone(),
            scroll_y: input.dialog.scroll_y,
            hovered_idx: input.hovered_idx,
            scale_120,
        };
        if !self.dialog_cache.contains_key(&key) {
            let dlg = self.render_ai_dialog(input, scale as f32);
            if self.dialog_cache.len() > 8 {
                self.dialog_cache.clear();
            }
            self.dialog_cache.insert(key.clone(), dlg);
        }
        self.last_dialog_key = Some(key.clone());
        &self.dialog_cache[&key]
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
            ai_enabled: input.config.ai.enabled,
            ai_provider: input.config.ai.provider.clone(),
            ai_format: input.config.ai.api_format.clone(),
            ai_model: input.config.ai.model.clone(),
            ai_key_src: key_src_code(input.config.ai.resolved_api_key_with_source().1),
            ai_poke_100: (input.config.ai.poke_chance * 100.0).round() as i32,
            ai_cooldown_sec: input.config.ai.cooldown_sec,
            ai_react_mask: ai_react_mask(&input.config.ai),
            ai_memory_turns: input.config.ai.memory_turns,
            ai_memory_used: input.ai_memory_used,
            update_status: input.update_status.clone(),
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
                MenuPage::AiSettings => self.render_ai_settings(input, scale as f32),
                MenuPage::AiProviders => self.render_ai_providers(input, scale as f32),
                MenuPage::AiFormats => self.render_ai_formats(input, scale as f32),
                MenuPage::AiModels => self.render_ai_models(input, scale as f32),
                MenuPage::About => self.render_about(input, scale as f32),
            };
            if self.menu_cache.len() > 24 {
                self.menu_cache.clear();
            }
            self.menu_cache.insert(key.clone(), menu);
        }
        self.last_menu_key = Some(key.clone());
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

    #[allow(clippy::too_many_arguments)]
    fn shape_rich_markdown(
        &mut self,
        text: &str,
        font_size: f32,
        line_height: f32,
        max_w: f32,
        base_weight: Weight,
        base_rgb: [u8; 3],
    ) -> (Buffer, f32, f32) {
        let md_spans = parse_inline_markdown(text);
        let mut buffer = Buffer::new(&mut self.font_system, Metrics::new(font_size, line_height));
        buffer.set_wrap(Wrap::WordOrGlyph);
        buffer.set_size(Some(max_w.max(24.0)), None);

        let default_attrs = Attrs::new()
            .family(Family::SansSerif)
            .weight(base_weight)
            .color(CtColor::rgb(base_rgb[0], base_rgb[1], base_rgb[2]));

        let rich_spans: Vec<(&str, Attrs<'_>)> = md_spans
            .iter()
            .map(|span| {
                let attrs = match span.kind {
                    MdSpanKind::Normal => default_attrs.clone(),
                    MdSpanKind::Bold => Attrs::new()
                        .family(Family::SansSerif)
                        .weight(Weight::BOLD)
                        .color(CtColor::rgb(244, 247, 255)),
                    MdSpanKind::Italic => Attrs::new()
                        .family(Family::SansSerif)
                        .weight(base_weight)
                        .style(CtStyle::Italic)
                        .color(CtColor::rgb(200, 211, 245)),
                    MdSpanKind::BoldItalic => Attrs::new()
                        .family(Family::SansSerif)
                        .weight(Weight::BOLD)
                        .style(CtStyle::Italic)
                        .color(CtColor::rgb(244, 247, 255)),
                    MdSpanKind::Code => Attrs::new()
                        .family(Family::SansSerif)
                        .weight(Weight::MEDIUM)
                        .color(CtColor::rgb(125, 207, 255)),
                    MdSpanKind::Link => Attrs::new()
                        .family(Family::SansSerif)
                        .weight(Weight::MEDIUM)
                        .color(CtColor::rgb(122, 162, 247)),
                    MdSpanKind::Strike => Attrs::new()
                        .family(Family::SansSerif)
                        .weight(Weight::NORMAL)
                        .color(CtColor::rgb(
                            theme::TEXT_SECONDARY[0],
                            theme::TEXT_SECONDARY[1],
                            theme::TEXT_SECONDARY[2],
                        )),
                };
                (span.text.as_str(), attrs)
            })
            .collect();

        if rich_spans.is_empty() {
            buffer.set_text("", &default_attrs, Shaping::Advanced, None);
        } else {
            buffer.set_rich_text(rich_spans, &default_attrs, Shaping::Advanced, None);
        }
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

        let (mut pixmap, logical_w, logical_h) = begin_card_pixmap(card_w, card_h, radius, scale);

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
            + switch_h * 6.0
            + gap * 5.0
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

        // Row 5: Split AI Companion row (left opens AiSettings, right toggles AI switch)
        let aiy = cur_y + 4.0 * (switch_h + gap);
        let right_w = 52.0 * scale;
        let seg_gap = 4.0 * scale;
        let left_w = inner_w - right_w - seg_gap;
        let left_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(&mut pixmap, x0, aiy, left_w, switch_h, 12.0 * scale, left_bg);

        let badge_txt = if input.config.ai.is_configured() {
            format!("{} ▸", input.config.ai.provider_label(input.lang))
        } else {
            format!("{} ▸", ui.badge_configure)
        };
        let (bb, bw, _) = self.shape_text(&badge_txt, 10.0 * scale, 14.0 * scale, 82.0 * scale, Weight::BOLD);
        let pill_w = (bw + 12.0 * scale).min(88.0 * scale);
        let pill_x = x0 + left_w - pill_w - 6.0 * scale;
        draw_filled_rounded(
            &mut pixmap,
            pill_x,
            aiy + 7.0 * scale,
            pill_w,
            20.0 * scale,
            10.0 * scale,
            col(theme::PRIMARY_CONTAINER),
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &bb,
            &mut pixmap,
            pill_x + 6.0 * scale,
            aiy + 10.0 * scale,
            [204, 210, 255],
        );

        let (alb, _, _) =
            self.shape_text(ui.sw_ai, 11.5 * scale, 16.0 * scale, left_w - pill_w - 18.0 * scale, Weight::MEDIUM);
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &alb,
            &mut pixmap,
            x0 + 10.0 * scale,
            aiy + 9.0 * scale,
            theme::TEXT_PRIMARY,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(x0, aiy, left_w, switch_h, scale),
            action: MenuAction::OpenAiSettings,
        });
        idx_counter += 1;

        let right_x = x0 + left_w + seg_gap;
        let right_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(&mut pixmap, right_x, aiy, right_w, switch_h, 12.0 * scale, right_bg);
        draw_m3_switch(
            &mut pixmap,
            right_x + (right_w - 38.0 * scale) * 0.5,
            aiy + (switch_h - 20.0 * scale) * 0.5,
            input.config.ai.enabled,
            scale * 0.90,
        );
        targets.push(MenuHitTarget::Click {
            rect: scaled_rect(right_x, aiy, right_w, switch_h, scale),
            action: MenuAction::ToggleAi,
        });
        idx_counter += 1;

        // Row 6: About & Update check
        let about_y = cur_y + 5.0 * (switch_h + gap);
        let about_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(&mut pixmap, x0, about_y, inner_w, switch_h, 12.0 * scale, about_bg);
        let has_update = matches!(input.update_status, UpdateStatus::Available { .. });
        let ab_badge = if has_update {
            format!("{} ▸", ui.badge_update_new)
        } else {
            format!("v{APP_VERSION} ▸")
        };
        let (abb, abw, _) =
            self.shape_text(&ab_badge, 10.0 * scale, 14.0 * scale, 90.0 * scale, Weight::BOLD);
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

    fn render_ai_settings(&mut self, input: &MenuRenderInput<'_>, scale: f32) -> CachedMenu {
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
            action: MenuAction::OpenSettings,
        });
        idx_counter += 1;

        let (ht, hw_t, _) =
            self.shape_text(ui.ai_settings_title, 12.5 * scale, 18.0 * scale, 118.0 * scale, Weight::BOLD);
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
        draw_filled_rounded(&mut pixmap, tst_x, cur_y, tst_w, header_h, 15.0 * scale, tst_bg);
        let (tb, tw, _) = self.shape_text(ui.btn_test, 11.5 * scale, 16.0 * scale, tst_w, Weight::BOLD);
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
        let (sb, sw, _) = self.shape_text(status_txt, 10.0 * scale, 14.0 * scale, 56.0 * scale, Weight::BOLD);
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
        let (e1, _, _) =
            self.shape_text(ui.ai_row_enable, 11.5 * scale, 16.0 * scale, sb_x - x0 - 16.0 * scale, Weight::MEDIUM);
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
        let (pl, _, _) =
            self.shape_text(ui.ai_row_provider, 11.5 * scale, 16.0 * scale, 96.0 * scale, Weight::MEDIUM);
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
        let (pb, pw, _) = self.shape_text(&p_txt, 11.0 * scale, 15.0 * scale, 124.0 * scale, Weight::BOLD);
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
        let (fb, fw, _) = self.shape_text(&fmt_txt, 10.5 * scale, 15.0 * scale, fmt_w - 8.0 * scale, Weight::BOLD);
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
        draw_filled_rounded(&mut pixmap, mdl_x, cur_y, mdl_w, row_h, 12.0 * scale, mdl_bg);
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
        let (mb, _, _) = self.shape_text(&m_txt, 10.5 * scale, 15.0 * scale, mdl_w - 14.0 * scale, Weight::MEDIUM);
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
            let (bt, btw, _) = self.shape_text(label, 11.0 * scale, 15.0 * scale, half_w - 10.0 * scale, Weight::BOLD);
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

        // Row 5: Split Memory turns cycle + Clear button
        let clear_w = 68.0 * scale;
        let mem_w = inner_w - clear_w - gap;
        let mem_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(&mut pixmap, x0, cur_y, mem_w, row_h, 12.0 * scale, mem_bg);
        let mem_badge = format_memory_turns_badge(input.lang, ai.memory_turns, input.ai_memory_used);
        let (mbb, mbw, _) = self.shape_text(&mem_badge, 10.0 * scale, 14.0 * scale, 64.0 * scale, Weight::BOLD);
        let mpill_w = (mbw + 12.0 * scale).min(70.0 * scale);
        let mpill_x = x0 + mem_w - mpill_w - 6.0 * scale;
        let mpill_bg = if ai.memory_turns > 0 {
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
            if ai.memory_turns > 0 {
                [204, 210, 255]
            } else {
                theme::TEXT_SECONDARY
            },
        );
        let (mlb, _, _) = self.shape_text(
            ui.ai_row_memory,
            11.0 * scale,
            15.0 * scale,
            mem_w - mpill_w - 18.0 * scale,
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
            action: MenuAction::CycleAiMemoryTurns,
        });
        idx_counter += 1;

        let clr_x = x0 + mem_w + gap;
        let clr_bg = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            col(theme::SURFACE_TONAL)
        };
        draw_filled_rounded(&mut pixmap, clr_x, cur_y, clear_w, row_h, 12.0 * scale, clr_bg);
        let (clb, clw, _) = self.shape_text(
            ui.btn_clear_short,
            10.5 * scale,
            15.0 * scale,
            clear_w - 8.0 * scale,
            Weight::BOLD,
        );
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &clb,
            &mut pixmap,
            clr_x + ((clear_w - clw) * 0.5).max(4.0 * scale),
            cur_y + 9.5 * scale,
            theme::TEXT_PRIMARY,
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
            let (lb, _, _) =
                self.shape_text(label, 11.0 * scale, 15.0 * scale, inner_w - 64.0 * scale, Weight::MEDIUM);
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &lb,
                &mut pixmap,
                x0 + 12.0 * scale,
                sy + 5.5 * scale,
                theme::TEXT_PRIMARY,
            );
            let (vb, vw, _) =
                self.shape_text(val_txt, 11.0 * scale, 15.0 * scale, 56.0 * scale, Weight::BOLD);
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
            draw_circle(&mut pixmap, thumb_x, thumb_y, 7.5 * scale, col(theme::PRIMARY));
            draw_circle(&mut pixmap, thumb_x, thumb_y, 5.2 * scale, col(theme::SLIDER_THUMB));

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
            (ui.chip_poke, ai.react_to_poke, MenuAction::ToggleAiReactPoke),
            (ui.chip_media, ai.react_to_media, MenuAction::ToggleAiReactMedia),
            (ui.chip_alerts, ai.react_to_alerts, MenuAction::ToggleAiReactAlerts),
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
            let (cb, cw, _) = self.shape_text(label, 11.0 * scale, 15.0 * scale, chip3_w - 8.0 * scale, Weight::BOLD);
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
            (ui.chip_pomo, ai.react_to_pomodoro, MenuAction::ToggleAiReactPomodoro),
            (ui.chip_night, ai.react_to_late_night, MenuAction::ToggleAiReactLateNight),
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
            let (cb, cw, _) = self.shape_text(label, 11.0 * scale, 15.0 * scale, half_w - 8.0 * scale, Weight::BOLD);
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

    fn render_ai_providers(&mut self, input: &MenuRenderInput<'_>, scale: f32) -> CachedMenu {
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
            action: MenuAction::OpenAiSettings,
        });
        idx_counter += 1;

        let title_area_x = x0 + back_w + 6.0 * scale;
        let title_area_w = inner_w - back_w - 6.0 * scale;
        let (ht, hw_t, _) =
            self.shape_text(ui.ai_providers_title, 12.5 * scale, 18.0 * scale, title_area_w, Weight::BOLD);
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
                if selected { Weight::BOLD } else { Weight::MEDIUM },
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

    fn render_ai_formats(&mut self, input: &MenuRenderInput<'_>, scale: f32) -> CachedMenu {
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
                if hovered { [22, 24, 38] } else { [214, 222, 255] }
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
            let (tb, _, _) =
                self.shape_text(&t_txt, 11.5 * scale, 15.0 * scale, inner_w - 20.0 * scale, Weight::BOLD);
            draw_buffer_glyphs(
                &mut self.font_system,
                &mut self.swash_cache,
                &tb,
                &mut pixmap,
                x0 + 12.0 * scale,
                cur_y + 5.5 * scale,
                fg_t,
            );
            let (sb, _, _) =
                self.shape_text(sub, 9.5 * scale, 13.0 * scale, inner_w - 20.0 * scale, Weight::NORMAL);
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

    fn render_ai_models(&mut self, input: &MenuRenderInput<'_>, scale: f32) -> CachedMenu {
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
            action: MenuAction::OpenAiSettings,
        });
        idx_counter += 1;

        let (ht, hw_t, _) =
            self.shape_text(ui.ai_models_title, 12.5 * scale, 18.0 * scale, 116.0 * scale, Weight::BOLD);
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
        draw_filled_rounded(&mut pixmap, pst_x, cur_y, pst_w, header_h, 15.0 * scale, pst_bg);
        let (pb, pw, _) =
            self.shape_text(ui.btn_paste_short, 11.0 * scale, 16.0 * scale, pst_w, Weight::BOLD);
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
                if hovered { [22, 24, 38] } else { [214, 222, 255] }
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
                if selected { Weight::BOLD } else { Weight::MEDIUM },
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

    fn render_ai_dialog(&mut self, input: &AiDialogRenderInput<'_>, scale: f32) -> CachedDialog {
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
                    let marker_w = if is_ordered { 18.0 * scale } else { 12.0 * scale };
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
            + summary_layout.as_ref().map(|(_, h)| *h + gap).unwrap_or(0.0)
            + body_box_h
            + hint_layout.as_ref().map(|(_, h, _, _)| gap + *h).unwrap_or(0.0)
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
            rect: scaled_rect(close_x, cur_y + (header_h - close_sz) * 0.5, close_sz, close_sz, scale),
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
            draw_filled_rounded(&mut pixmap, x0, cur_y, inner_w, sh, 12.0 * scale, col(strip_bg));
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
                (AiDialogAction::FollowUpExplain, ui.btn_followup_explain, false),
                (AiDialogAction::FollowUpAlternative, ui.btn_followup_alt, false),
                (AiDialogAction::FollowUpClipboard, ui.btn_followup_clip, false),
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
                draw_filled_rounded(&mut pixmap, cx, cy, chip_w, drawer_row_h, 11.0 * scale, col(bg));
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
        draw_filled_rounded(&mut pixmap, x0, cur_y, btn_w, footer_h, 17.0 * scale, copy_bg);
        let copy_lbl = if input.dialog.copied {
            ui.btn_copied
        } else {
            ui.btn_copy_fix
        };
        let (cb, cw, _) =
            self.shape_text(copy_lbl, 11.2 * scale, 16.0 * scale, btn_w - 8.0 * scale, Weight::BOLD);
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
        draw_filled_rounded(&mut pixmap, fu_x, cur_y, btn_w, footer_h, 17.0 * scale, fu_bg);
        let fu_lbl = format!(
            "{} {}",
            ui.btn_follow_up,
            if input.dialog.follow_up_open {
                "▴"
            } else {
                "▾"
            }
        );
        let (fb, fw, _) =
            self.shape_text(&fu_lbl, 11.2 * scale, 16.0 * scale, btn_w - 8.0 * scale, Weight::MEDIUM);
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

    fn render_about(&mut self, input: &MenuRenderInput<'_>, scale: f32) -> CachedMenu {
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
        let (vb, vw, _) =
            self.shape_text(&ver_txt, 10.5 * scale, 15.0 * scale, 68.0 * scale, Weight::BOLD);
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
        let (al, _, _) =
            self.shape_text(ui.about_author, 11.5 * scale, 16.0 * scale, 96.0 * scale, Weight::MEDIUM);
        draw_buffer_glyphs(
            &mut self.font_system,
            &mut self.swash_cache,
            &al,
            &mut pixmap,
            x0 + 12.0 * scale,
            cur_y + 9.0 * scale,
            theme::TEXT_PRIMARY,
        );
        let (avb, avw, _) =
            self.shape_text(APP_AUTHOR, 11.5 * scale, 16.0 * scale, 120.0 * scale, Weight::BOLD);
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
        draw_filled_rounded(&mut pixmap, x0, cur_y, inner_w, row_h, 12.0 * scale, repo_bg);
        let (rl, _, _) =
            self.shape_text(ui.about_repo, 11.5 * scale, 16.0 * scale, 84.0 * scale, Weight::MEDIUM);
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
        let status_action = if is_avail {
            MenuAction::OpenReleaseUrl
        } else {
            MenuAction::CheckUpdate
        };
        let (st_bg, st_fg) = match input.update_status {
            UpdateStatus::UpToDate { .. } => (col([40, 62, 54, 235]), [158, 206, 106]),
            UpdateStatus::Available { .. } => (col([76, 42, 58, 235]), [255, 168, 184]),
            UpdateStatus::Checking => (col(theme::PRIMARY_CONTAINER), [125, 207, 255]),
            UpdateStatus::Idle | UpdateStatus::Error(_) => (col(theme::SURFACE_TONAL), theme::TEXT_SECONDARY),
        };
        let st_fill = if input.hovered_idx == Some(idx_counter) {
            col(theme::SURFACE_TONAL_HOVER)
        } else {
            st_bg
        };
        draw_filled_rounded(&mut pixmap, x0, cur_y, inner_w, status_h, 12.0 * scale, st_fill);
        let status_txt = format_about_update_status(input.lang, input.update_status, APP_VERSION);
        let (stb, stw, _) =
            self.shape_text(&status_txt, 10.5 * scale, 15.0 * scale, inner_w - 18.0 * scale, Weight::MEDIUM);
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

        // 3 & 4. Bottom buttons: Check Update | Releases
        let half_w = (inner_w - gap) * 0.5;
        let buttons: [(&str, MenuAction, bool); 2] = [
            (ui.btn_check_update, MenuAction::CheckUpdate, true),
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
                if hovered { [22, 24, 38] } else { [214, 222, 255] }
            } else {
                theme::TEXT_PRIMARY
            };
            draw_filled_rounded(&mut pixmap, bx, cur_y, half_w, row_h, 12.0 * scale, bg);
            let (bt, btw, _) =
                self.shape_text(label, 11.0 * scale, 15.0 * scale, half_w - 8.0 * scale, Weight::BOLD);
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
}

fn key_src_code(src: ApiKeySource) -> u8 {
    match src {
        ApiKeySource::Missing => 0,
        ApiKeySource::Config => 1,
        ApiKeySource::Env(_) => 2,
        ApiKeySource::LoopbackNoKey => 3,
    }
}

fn ai_react_mask(ai: &crate::core::config::AiConfig) -> u8 {
    (ai.react_to_poke as u8)
        | ((ai.react_to_media as u8) << 1)
        | ((ai.react_to_alerts as u8) << 2)
        | ((ai.react_to_pomodoro as u8) << 3)
        | ((ai.react_to_late_night as u8) << 4)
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

fn begin_card_pixmap(card_w: f32, card_h: f32, radius: f32, scale: f32) -> (Pixmap, i32, i32) {
    let shadow = SHADOW_PAD * scale;
    let total_w = (card_w + shadow * 2.0).ceil() as u32;
    let total_h = (card_h + shadow * 2.0).ceil() as u32;
    let logical_w = (total_w as f32 / scale).ceil() as i32;
    let logical_h = (total_h as f32 / scale).ceil() as i32;

    let mut pixmap = Pixmap::new(total_w.max(1), total_h.max(1))
        .unwrap_or_else(|| Pixmap::new(1, 1).unwrap());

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
    let ph = pixmap.height() as i32;
    draw_buffer_glyphs_clipped(font_system, swash_cache, buffer, pixmap, origin_x, origin_y, text_rgb, 0, ph);
}

#[allow(clippy::too_many_arguments)]
fn draw_buffer_glyphs_clipped(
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MdSpanKind {
    Normal,
    Bold,
    Italic,
    BoldItalic,
    Code,
    Link,
    Strike,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MdSpan {
    text: String,
    kind: MdSpanKind,
}

fn push_md_span(out: &mut Vec<MdSpan>, text: &str, kind: MdSpanKind) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut() {
        if last.kind == kind {
            last.text.push_str(text);
            return;
        }
    }
    out.push(MdSpan {
        text: text.to_string(),
        kind,
    });
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric()
}

fn parse_inline_markdown(input: &str) -> Vec<MdSpan> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut i = 0usize;
    let bytes = input.as_bytes();

    while i < bytes.len() {
        let rest = &input[i..];

        // Backslash escape
        if rest.starts_with('\\') && rest.len() > 1 {
            if let Some(next_ch) = rest[1..].chars().next() {
                if matches!(next_ch, '\\' | '*' | '_' | '`' | '~' | '[' | ']' | '#') {
                    buf.push(next_ch);
                    i += 1 + next_ch.len_utf8();
                    continue;
                }
            }
        }

        // Inline code `...`
        if let Some(after) = rest.strip_prefix('`') {
            if let Some(end) = after.find('`') {
                push_md_span(&mut out, &buf, MdSpanKind::Normal);
                buf.clear();
                let code = &after[..end];
                push_md_span(&mut out, code, MdSpanKind::Code);
                i += end + 2;
                continue;
            }
        }

        // Link [label](url)
        if let Some(after) = rest.strip_prefix('[') {
            if let Some(mid) = after.find("](") {
                let after_mid = &after[mid + 2..];
                if let Some(end) = after_mid.find(')') {
                    let label = &after[..mid];
                    let url = &after_mid[..end];
                    if !label.is_empty() && !url.contains('\n') {
                        push_md_span(&mut out, &buf, MdSpanKind::Normal);
                        buf.clear();
                        push_md_span(&mut out, label, MdSpanKind::Link);
                        i += 1 + mid + 2 + end + 1;
                        continue;
                    }
                }
            }
        }

        // ***bold italic***
        if let Some(after) = rest.strip_prefix("***") {
            if let Some(end) = after.find("***") {
                if end > 0 {
                    push_md_span(&mut out, &buf, MdSpanKind::Normal);
                    buf.clear();
                    push_md_span(&mut out, &after[..end], MdSpanKind::BoldItalic);
                    i += end + 6;
                    continue;
                }
            }
        }

        // **bold** or __bold__
        let mut matched_bold = false;
        for delim in ["**", "__"] {
            if let Some(after) = rest.strip_prefix(delim) {
                if let Some(end) = after.find(delim) {
                    if end > 0 && !after[..end].starts_with(' ') {
                        push_md_span(&mut out, &buf, MdSpanKind::Normal);
                        buf.clear();
                        push_md_span(&mut out, &after[..end], MdSpanKind::Bold);
                        i += end + 4;
                        matched_bold = true;
                        break;
                    }
                }
            }
        }
        if matched_bold {
            continue;
        }

        // ~~strike~~
        if let Some(after) = rest.strip_prefix("~~") {
            if let Some(end) = after.find("~~") {
                if end > 0 {
                    push_md_span(&mut out, &buf, MdSpanKind::Normal);
                    buf.clear();
                    push_md_span(&mut out, &after[..end], MdSpanKind::Strike);
                    i += end + 4;
                    continue;
                }
            }
        }

        // *italic*
        if let Some(after) = rest.strip_prefix('*') {
            if !after.starts_with(' ') {
                if let Some(end) = after.find('*') {
                    let inner = &after[..end];
                    if !inner.is_empty() && !inner.starts_with(' ') && !inner.ends_with(' ') {
                        push_md_span(&mut out, &buf, MdSpanKind::Normal);
                        buf.clear();
                        push_md_span(&mut out, inner, MdSpanKind::Italic);
                        i += end + 2;
                        continue;
                    }
                }
            }
        }

        // _italic_ (guarded against snake_case identifiers like foo_bar_baz)
        if let Some(after) = rest.strip_prefix('_') {
            let prev_is_word = input[..i].chars().next_back().is_some_and(is_word_char);
            if !prev_is_word {
                if let Some(end) = after.find('_') {
                    let inner = &after[..end];
                    let next_idx = i + end + 2;
                    let next_is_word = input[next_idx..].chars().next().is_some_and(is_word_char);
                    if !inner.is_empty()
                        && !inner.starts_with(' ')
                        && !inner.ends_with(' ')
                        && !next_is_word
                    {
                        push_md_span(&mut out, &buf, MdSpanKind::Normal);
                        buf.clear();
                        push_md_span(&mut out, inner, MdSpanKind::Italic);
                        i = next_idx;
                        continue;
                    }
                }
            }
        }

        let ch = rest.chars().next().unwrap();
        buf.push(ch);
        i += ch.len_utf8();
    }

    push_md_span(&mut out, &buf, MdSpanKind::Normal);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum DialogBlock {
    TurnDivider(String),
    Heading { level: u8, text: String },
    CodeBlock { lang: Option<String>, code: String },
    Blockquote(String),
    HorizontalRule,
    Bullet { marker: String, indent: u8, text: String },
    Paragraph(String),
}

fn parse_ordered_marker(trimmed: &str) -> Option<(String, &str)> {
    let mut digits_end = 0usize;
    for (i, ch) in trimmed.char_indices() {
        if ch.is_ascii_digit() {
            digits_end = i + 1;
        } else {
            break;
        }
    }
    if digits_end == 0 || digits_end > 3 {
        return None;
    }
    let rest = &trimmed[digits_end..];
    if let Some(after) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
        let marker = format!("{}.", &trimmed[..digits_end]);
        return Some((marker, after.trim()));
    }
    None
}

fn is_horizontal_rule(trimmed: &str) -> bool {
    let mut count = 0usize;
    let mut kind: Option<char> = None;
    for ch in trimmed.chars() {
        if ch == ' ' {
            continue;
        }
        if !matches!(ch, '-' | '*' | '_') {
            return false;
        }
        match kind {
            None => kind = Some(ch),
            Some(k) if k != ch => return false,
            _ => {}
        }
        count += 1;
    }
    count >= 3
}

fn is_standalone_section_label(trimmed: &str) -> Option<String> {
    if trimmed.len() > 48 || trimmed.chars().count() > 22 {
        return None;
    }
    if trimmed.starts_with('【') && trimmed.ends_with('】') && trimmed.chars().count() >= 3 {
        let inner = trimmed
            .trim_start_matches('【')
            .trim_end_matches('】')
            .trim();
        if !inner.is_empty() {
            return Some(inner.to_string());
        }
    }
    let bare = trimmed
        .strip_suffix('：')
        .or_else(|| trimmed.strip_suffix(':'))?
        .trim();
    if bare.is_empty() {
        return None;
    }
    let lower = bare.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "root cause"
            | "cause"
            | "reason"
            | "fix"
            | "fix steps"
            | "solution"
            | "steps"
            | "verify"
            | "verification"
            | "note"
            | "notes"
            | "summary"
            | "原因"
            | "根本原因"
            | "问题"
            | "問題"
            | "修复"
            | "修復"
            | "修复步骤"
            | "修復步驟"
            | "解决方案"
            | "解決方案"
            | "验证"
            | "驗證"
            | "建议"
            | "建議"
            | "说明"
            | "說明"
            | "修正手順"
            | "確認"
            | "注意点"
            | "注意"
    ) {
        Some(bare.to_string())
    } else {
        None
    }
}

fn parse_markdown_blocks(text: &str) -> Vec<DialogBlock> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.lines().collect();
    let mut blocks = Vec::new();
    let mut i = 0usize;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // Fenced code block ```lang ... ```
        if let Some(after_fence) = trimmed.strip_prefix("```") {
            let lang_str = after_fence.split_whitespace().next().unwrap_or("");
            let lang = if lang_str.is_empty() {
                None
            } else {
                Some(lang_str.to_string())
            };
            i += 1;
            let mut code_lines = Vec::new();
            while i < lines.len() {
                if lines[i].trim().starts_with("```") {
                    i += 1;
                    break;
                }
                code_lines.push(lines[i]);
                i += 1;
            }
            let code = code_lines.join("\n").trim_end().to_string();
            if !code.is_empty() {
                blocks.push(DialogBlock::CodeBlock { lang, code });
            }
            continue;
        }

        // Horizontal rule
        if is_horizontal_rule(trimmed) {
            blocks.push(DialogBlock::HorizontalRule);
            i += 1;
            continue;
        }

        // Markdown heading (# .. ####)
        let hash_count = trimmed.bytes().take_while(|&b| b == b'#').count();
        if (1..=4).contains(&hash_count) && trimmed.as_bytes().get(hash_count) == Some(&b' ') {
            let h_text = trimmed[hash_count + 1..].trim().to_string();
            if !h_text.is_empty() {
                blocks.push(DialogBlock::Heading {
                    level: hash_count as u8,
                    text: h_text,
                });
            }
            i += 1;
            continue;
        }

        // Standalone section label (e.g. "原因：" or "【修复】")
        if let Some(label) = is_standalone_section_label(trimmed) {
            blocks.push(DialogBlock::Heading {
                level: 2,
                text: label,
            });
            i += 1;
            continue;
        }

        // Blockquote (> ...)
        if trimmed.starts_with('>') {
            let mut q_lines = Vec::new();
            while i < lines.len() {
                let qt = lines[i].trim();
                if let Some(rest) = qt.strip_prefix('>') {
                    let body = rest.trim();
                    if !body.is_empty() {
                        q_lines.push(body);
                    }
                    i += 1;
                } else {
                    break;
                }
            }
            if !q_lines.is_empty() {
                blocks.push(DialogBlock::Blockquote(q_lines.join(" ")));
            }
            continue;
        }

        // Unordered bullet (- , * , + , • )
        let leading_spaces = line.chars().take_while(|c| *c == ' ' || *c == '\t').count();
        let indent = if leading_spaces >= 2 { 1 } else { 0 };
        if let Some(body) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("+ "))
            .or_else(|| trimmed.strip_prefix("• "))
        {
            blocks.push(DialogBlock::Bullet {
                marker: "•".to_string(),
                indent,
                text: body.trim().to_string(),
            });
            i += 1;
            continue;
        }

        // Ordered list (1. , 2) )
        if let Some((marker, body)) = parse_ordered_marker(trimmed) {
            blocks.push(DialogBlock::Bullet {
                marker,
                indent,
                text: body.to_string(),
            });
            i += 1;
            continue;
        }

        // Paragraph: collect consecutive plain lines
        let mut p_lines = vec![trimmed];
        i += 1;
        while i < lines.len() {
            let next_raw = lines[i];
            let nt = next_raw.trim();
            let hc = nt.bytes().take_while(|&b| b == b'#').count();
            if nt.is_empty()
                || nt.starts_with("```")
                || nt.starts_with('>')
                || is_horizontal_rule(nt)
                || is_standalone_section_label(nt).is_some()
                || ((1..=4).contains(&hc) && nt.as_bytes().get(hc) == Some(&b' '))
                || nt.starts_with("- ")
                || nt.starts_with("* ")
                || nt.starts_with("+ ")
                || nt.starts_with("• ")
                || parse_ordered_marker(nt).is_some()
            {
                break;
            }
            p_lines.push(nt);
            i += 1;
        }
        blocks.push(DialogBlock::Paragraph(p_lines.join(" ")));
    }

    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_markdown_handles_styles_code_links_and_snake_case() {
        let spans = parse_inline_markdown(
            "Use `cargo test` with **bold**, *italic*, ~~old~~, [docs](https://example.com), and foo_bar_baz.",
        );
        assert!(spans.iter().any(|s| s.kind == MdSpanKind::Code && s.text == "cargo test"));
        assert!(spans.iter().any(|s| s.kind == MdSpanKind::Bold && s.text == "bold"));
        assert!(spans.iter().any(|s| s.kind == MdSpanKind::Italic && s.text == "italic"));
        assert!(spans.iter().any(|s| s.kind == MdSpanKind::Strike && s.text == "old"));
        assert!(spans.iter().any(|s| s.kind == MdSpanKind::Link && s.text == "docs"));
        assert!(
            spans
                .iter()
                .any(|s| s.kind == MdSpanKind::Normal && s.text.contains("foo_bar_baz"))
        );
    }

    #[test]
    fn block_markdown_parses_headings_code_quotes_rules_and_lists() {
        let md = "## 原因\n\
缺少依赖。\n\n\
> 提示：**先备份**配置\n\n\
---\n\
- 主项\n  - 子项\n\
1. 第一步\n\n\
```bash\n\
cargo check --all-targets\n\
```";
        let blocks = parse_markdown_blocks(md);
        assert_eq!(
            blocks[0],
            DialogBlock::Heading {
                level: 2,
                text: "原因".to_string()
            }
        );
        assert_eq!(blocks[1], DialogBlock::Paragraph("缺少依赖。".to_string()));
        assert_eq!(
            blocks[2],
            DialogBlock::Blockquote("提示：**先备份**配置".to_string())
        );
        assert_eq!(blocks[3], DialogBlock::HorizontalRule);
        assert_eq!(
            blocks[4],
            DialogBlock::Bullet {
                marker: "•".to_string(),
                indent: 0,
                text: "主项".to_string()
            }
        );
        assert_eq!(
            blocks[5],
            DialogBlock::Bullet {
                marker: "•".to_string(),
                indent: 1,
                text: "子项".to_string()
            }
        );
        assert_eq!(
            blocks[6],
            DialogBlock::Bullet {
                marker: "1.".to_string(),
                indent: 0,
                text: "第一步".to_string()
            }
        );
        assert_eq!(
            blocks[7],
            DialogBlock::CodeBlock {
                lang: Some("bash".to_string()),
                code: "cargo check --all-targets".to_string()
            }
        );
    }
}
