mod ai_settings;
mod bubble;
mod dialog;
mod markdown;
mod menu;
mod primitives;
#[cfg(test)]
mod tests;

use crate::core::config::AppConfig;
use crate::core::i18n::Language;
use crate::core::mood::BubbleStyle;
use crate::core::pet::{
    AiDialogAction, AiDialogState, AiDialogTurn, MenuAction, MenuPage, Rect, SliderKind,
};
use crate::core::update::UpdateStatus;
use crate::platform::HwStatus;
use crate::render::theme;
use ai_settings::{ai_react_mask, key_src_code};
use bubble::clip_bubble_text;
#[cfg(target_os = "android")]
use cosmic_text::Fallback;
use cosmic_text::{
    fontdb, Attrs, Buffer, Color as CtColor, Family, FontSystem, Metrics, Shaping,
    Style as CtStyle, SwashCache, Weight, Wrap,
};
use markdown::{parse_inline_markdown, MdSpanKind};
use menu::format_status_pill;
use std::collections::HashMap;
use tiny_skia::Pixmap;
#[cfg(target_os = "android")]
use unicode_script::Script;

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
    autostart_enabled: bool,
    hw_monitor: bool,
    gpu_alert_temp: i32,
    ram_alert_pct: u8,
    hw_poll_sec: u64,
    hw_alert_cooldown_sec: u64,
    hw_gpu_alert: bool,
    hw_ram_alert: bool,
    ai_enabled: bool,
    ai_provider: String,
    ai_format: String,
    ai_base_url: String,
    ai_model: String,
    pomodoro_mins: u64,
    ai_key_src: u8,
    ai_poke_100: i32,
    ai_cooldown_sec: u64,
    ai_react_mask: u8,
    ai_memory_turns: usize,
    ai_memory_unlimited: bool,
    ai_memory_context_chars: usize,
    ai_memory_summary_chars: usize,
    ai_memory_compact_ratio: u8,
    ai_memory_used: usize,
    confirm_clear_memory: bool,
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
    pub autostart_enabled: bool,
    pub config: &'a AppConfig,
    pub hw: &'a HwStatus,
    pub media_playing: bool,
    pub pomodoro_rem_secs: Option<u64>,
    pub hovered_idx: Option<usize>,
    pub ai_memory_used: usize,
    pub confirm_clear_memory: bool,
    pub update_status: &'a UpdateStatus,
}

/// Android system emoji fonts are COLR v1 vector fonts which swash cannot rasterize,
/// so strip emoji/VS16 codepoints that would otherwise render as tofu boxes.
#[cfg(target_os = "android")]
fn sanitize_android_text(text: &str) -> std::borrow::Cow<'_, str> {
    fn keep(c: char) -> bool {
        let cp = c as u32;
        if cp == 0xFE0F || cp == 0xFE0E {
            return false;
        }
        if (0x1F000..=0x1FAFF).contains(&cp) {
            return false;
        }
        !matches!(
            cp,
            0x2615 | 0x2699 | 0x26A0 | 0x26A1 | 0x2705 | 0x2728 | 0x274C | 0x23F1
        )
    }
    if text.chars().all(keep) {
        return std::borrow::Cow::Borrowed(text);
    }
    std::borrow::Cow::Owned(text.chars().filter(|&c| keep(c)).collect())
}

#[cfg(not(target_os = "android"))]
fn sanitize_android_text(text: &str) -> std::borrow::Cow<'_, str> {
    std::borrow::Cow::Borrowed(text)
}

fn load_essential_font_system(lang: Language) -> FontSystem {
    let mut db = fontdb::Database::new();
    let mut has_latin = false;
    let mut has_cjk = false;

    #[cfg(target_os = "android")]
    let (latin_candidates, cjk_candidates, emoji_candidates): (&[&str], &[&str], &[&str]) = (
        &[
            "/system/fonts/Roboto-Regular.ttf",
            "/system/fonts/Roboto-Medium.ttf",
            "/system/fonts/Roboto-Bold.ttf",
        ],
        &[
            "/system/fonts/NotoSansCJK-Regular.ttc",
            "/system/fonts/NotoSansCJK-Medium.ttc",
            "/system/fonts/NotoSansSC-Regular.otf",
            "/system/fonts/NotoSansHans-Regular.otf",
            "/system/fonts/NotoSansTC-Regular.otf",
        ],
        &[
            "/system/fonts/NotoColorEmoji.ttf",
            "/system/fonts/NotoColorEmojiCompat.ttf",
            "/system/fonts/NotoSansSymbols-Regular-Subsetted.ttf",
            "/system/fonts/NotoSansSymbols-Regular-Subsetted2.ttf",
            "/system/fonts/NotoSansSymbols2-Regular.ttf",
        ],
    );

    #[cfg(all(not(target_os = "windows"), not(target_os = "android")))]
    let (latin_candidates, cjk_candidates, emoji_candidates): (&[&str], &[&str], &[&str]) = (
        &[
            "/usr/share/fonts/noto/NotoSans-Medium.ttf",
            "/usr/share/fonts/noto/NotoSans-Bold.ttf",
            "/usr/share/fonts/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/google-noto/NotoSans-Regular.ttf",
        ],
        &[
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Medium.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/wenquanyi/wqy-zenhei/wqy-zenhei.ttc",
        ],
        &[
            "/usr/share/fonts/noto/NotoColorEmoji.ttf",
            "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
        ],
    );

    #[cfg(target_os = "windows")]
    let (latin_candidates, cjk_candidates, emoji_candidates): (&[&str], &[&str], &[&str]) = (
        &[
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\segoeuib.ttf",
        ],
        &[
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\msyhbd.ttc",
            r"C:\Windows\Fonts\YuGothM.ttc",
            r"C:\Windows\Fonts\meiryo.ttc",
        ],
        &[r"C:\Windows\Fonts\seguiemj.ttf"],
    );

    for path in latin_candidates {
        if std::path::Path::new(path).exists() && db.load_font_file(path).is_ok() {
            has_latin = true;
        }
    }
    for path in cjk_candidates {
        if std::path::Path::new(path).exists() && db.load_font_file(path).is_ok() {
            has_cjk = true;
        }
    }
    for path in emoji_candidates {
        if std::path::Path::new(path).exists() {
            let res = db.load_font_file(path);
            #[cfg(target_os = "android")]
            if let Err(e) = res {
                eprintln!("[hakimi-pet] font load failed {path}: {e}");
            }
            #[cfg(not(target_os = "android"))]
            let _ = res;
        }
    }

    if !has_latin || !has_cjk {
        #[cfg(target_os = "android")]
        {
            let _ = db.load_fonts_dir("/system/fonts");
        }
        #[cfg(not(target_os = "android"))]
        db.load_system_fonts();
    }

    #[cfg(target_os = "android")]
    {
        let families: Vec<String> = db
            .faces()
            .flat_map(|f| f.families.iter().map(|(name, _)| name.clone()))
            .collect();
        let preferred: &[&str] = match lang {
            Language::Ja => &["Noto Sans CJK JP", "Noto Sans JP"],
            Language::ZhTw => &["Noto Sans CJK TC", "Noto Sans TC"],
            Language::ZhCn => &["Noto Sans CJK SC", "Noto Sans SC", "Noto Sans Hans"],
            Language::En => &["Roboto", "Noto Sans CJK US", "Noto Sans"],
        };
        let fallback_order = [
            "Noto Sans CJK SC",
            "Noto Sans CJK JP",
            "Noto Sans SC",
            "Roboto",
            "Noto Sans",
        ];
        let chosen = preferred
            .iter()
            .chain(fallback_order.iter())
            .find(|cand| families.iter().any(|f| f == *cand))
            .map(|s| (*s).to_string())
            .or_else(|| families.first().cloned());
        if let Some(family) = chosen {
            db.set_sans_serif_family(family);
        }
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "android")))]
    if has_latin {
        db.set_sans_serif_family("Noto Sans");
    }
    #[cfg(target_os = "windows")]
    if has_cjk {
        db.set_sans_serif_family(match lang {
            Language::Ja => "Yu Gothic",
            _ => "Microsoft YaHei",
        });
    }

    #[cfg(target_os = "android")]
    {
        FontSystem::new_with_locale_and_db_and_fallback(
            lang.code().to_string(),
            db,
            AndroidFallback,
        )
    }
    #[cfg(not(target_os = "android"))]
    {
        FontSystem::new_with_locale_and_db(lang.code().to_string(), db)
    }
}

#[cfg(target_os = "android")]
#[derive(Debug)]
struct AndroidFallback;

#[cfg(target_os = "android")]
impl Fallback for AndroidFallback {
    fn common_fallback(&self) -> &[&'static str] {
        &[
            "Noto Sans Symbols",
            "Noto Sans Symbols2",
            "Noto Color Emoji",
            "Roboto",
            "Noto Sans CJK SC",
            "Noto Sans CJK JP",
            "Noto Sans CJK TC",
        ]
    }

    fn forbidden_fallback(&self) -> &[&'static str] {
        &[]
    }

    fn script_fallback(&self, script: Script, locale: &str) -> &[&'static str] {
        match script {
            Script::Han => match locale {
                "ja" => &["Noto Sans CJK JP"],
                "zh-TW" | "zh-HK" => &["Noto Sans CJK TC"],
                _ => &["Noto Sans CJK SC"],
            },
            Script::Hiragana | Script::Katakana => &["Noto Sans CJK JP"],
            Script::Bopomofo => &["Noto Sans CJK TC"],
            _ => &[],
        }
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
    pub fn new_with_lang(lang: Language) -> Self {
        Self {
            font_system: load_essential_font_system(lang),
            swash_cache: SwashCache::new(),
            bubble_cache: HashMap::new(),
            menu_cache: HashMap::new(),
            last_menu_key: None,
            dialog_cache: HashMap::new(),
            last_dialog_key: None,
        }
    }

    pub fn trim_unused_caches(
        &mut self,
        keep_bubble: bool,
        keep_menu: bool,
        keep_dialog: bool,
    ) -> bool {
        let mut freed = false;
        let mut freed_large = false;
        if !keep_bubble && !self.bubble_cache.is_empty() {
            self.bubble_cache.clear();
            self.bubble_cache.shrink_to_fit();
            freed = true;
        }
        if !keep_menu && !self.menu_cache.is_empty() {
            self.menu_cache.clear();
            self.menu_cache.shrink_to_fit();
            self.last_menu_key = None;
            freed = true;
            freed_large = true;
        }
        if !keep_dialog && !self.dialog_cache.is_empty() {
            self.dialog_cache.clear();
            self.dialog_cache.shrink_to_fit();
            self.last_dialog_key = None;
            freed = true;
            freed_large = true;
        }
        if freed_large {
            self.swash_cache = SwashCache::new();
        }
        freed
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
            self.dialog_cache.clear();
            self.dialog_cache.insert(key.clone(), dlg);
        }
        self.last_dialog_key = Some(key.clone());
        &self.dialog_cache[&key]
    }

    pub fn measure_bubble_size(&mut self, text: &str, scale: f64) -> (i32, i32) {
        let s = scale as f32;
        let clipped = clip_bubble_text(text);
        let (_, text_w, text_h) =
            self.shape_text(&clipped, 13.5 * s, 19.5 * s, 248.0 * s, Weight::MEDIUM);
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
            if self.bubble_cache.len() >= 2 {
                self.bubble_cache.clear();
            }
            self.bubble_cache.insert(key.clone(), graphic);
        }
        &self.bubble_cache[&key]
    }

    pub fn get_menu(&mut self, input: &MenuRenderInput<'_>, scale: f64) -> &CachedMenu {
        let scale_120 = (scale * 120.0).round().max(60.0) as u32;
        let status_pill = format_status_pill(
            input.lang,
            input.hw,
            input.media_playing,
            input.pomodoro_rem_secs,
        );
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
            autostart_enabled: input.autostart_enabled,
            hw_monitor: input.config.hw_monitor,
            gpu_alert_temp: input.config.gpu_alert_temp,
            ram_alert_pct: input.config.ram_alert_pct,
            hw_poll_sec: input.config.hw_poll_sec,
            hw_alert_cooldown_sec: input.config.hw_alert_cooldown_sec,
            hw_gpu_alert: input.config.hw_gpu_alert,
            hw_ram_alert: input.config.hw_ram_alert,
            ai_enabled: input.config.ai.enabled,
            ai_provider: input.config.ai.provider.clone(),
            ai_format: input.config.ai.api_format.clone(),
            ai_base_url: input.config.ai.base_url.clone(),
            ai_model: input.config.ai.model.clone(),
            pomodoro_mins: input.config.pomodoro_mins,
            ai_key_src: key_src_code(input.config.ai.resolved_api_key_with_source().1),
            ai_poke_100: (input.config.ai.poke_chance * 100.0).round() as i32,
            ai_cooldown_sec: input.config.ai.cooldown_sec,
            ai_react_mask: ai_react_mask(&input.config.ai),
            ai_memory_turns: input.config.ai.memory_turns,
            ai_memory_unlimited: input.config.ai.memory_unlimited,
            ai_memory_context_chars: input.config.ai.memory_context_chars,
            ai_memory_summary_chars: input.config.ai.memory_summary_chars,
            ai_memory_compact_ratio: input.config.ai.memory_compact_ratio,
            ai_memory_used: input.ai_memory_used,
            confirm_clear_memory: input.confirm_clear_memory,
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
                MenuPage::HwSettings => self.render_hw_settings(input, scale as f32),
                MenuPage::AiSettings => self.render_ai_settings(input, scale as f32),
                MenuPage::AiProviders => self.render_ai_providers(input, scale as f32),
                MenuPage::AiFormats => self.render_ai_formats(input, scale as f32),
                MenuPage::AiModels => self.render_ai_models(input, scale as f32),
                MenuPage::AiMemory => self.render_ai_memory(input, scale as f32),
                MenuPage::About => self.render_about(input, scale as f32),
            };
            self.menu_cache.clear();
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
        let text = sanitize_android_text(text);
        let mut buffer = Buffer::new(&mut self.font_system, Metrics::new(font_size, line_height));
        buffer.set_wrap(Wrap::WordOrGlyph);
        buffer.set_size(Some(max_w), None);

        let attrs = Attrs::new().family(Family::SansSerif).weight(weight);
        buffer.set_text(text.as_ref(), &attrs, Shaping::Advanced, None);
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
        let cleaned = sanitize_android_text(text);
        let md_spans = parse_inline_markdown(cleaned.as_ref());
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
}
