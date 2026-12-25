pub mod sprites;
pub mod text;
pub mod theme;

use crate::core::pet::{PetState, SurfaceLayout};
use crate::render::sprites::SpriteStore;
use crate::render::text::{
    AiDialogHitTarget, AiDialogRenderInput, MenuHitTarget, MenuRenderInput, TextRenderer,
};
use tiny_skia::{Color, FilterQuality, Pixmap, PixmapPaint, Transform};

pub struct FrameLayout {
    pub layout: SurfaceLayout,
    pub menu_targets: Vec<MenuHitTarget>,
    pub dialog_targets: Vec<AiDialogHitTarget>,
    pub dialog_max_scroll_y: i32,
    pub phys_w: u32,
    pub phys_h: u32,
}

pub struct Renderer {
    sprites: SpriteStore,
    text: TextRenderer,
    canvas: Pixmap,
}

pub fn release_heap_to_os() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
}

impl Renderer {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::new_with_lang(crate::core::i18n::Language::detect_system())
    }

    pub fn new_with_lang(lang: crate::core::i18n::Language) -> Self {
        Self {
            sprites: SpriteStore::load(),
            text: TextRenderer::new_with_lang(lang),
            canvas: Pixmap::new(256, 256).unwrap(),
        }
    }

    pub fn reload_pack_assets(&mut self) {
        self.sprites
            .reload_from_pack(&crate::core::packs::active_pack());
        self.text.clear_caches();
        release_heap_to_os();
    }

    pub fn compute_frame_layout(&mut self, pet: &PetState, monitor_scale: f64) -> FrameLayout {
        if pet.is_hidden() {
            if self.text.trim_unused_caches(false, false, false) {
                release_heap_to_os();
            }
            let layout = pet.compute_layout(None, None, None);
            return FrameLayout {
                layout,
                menu_targets: Vec::new(),
                dialog_targets: Vec::new(),
                dialog_max_scroll_y: 0,
                phys_w: 1,
                phys_h: 1,
            };
        }

        let keep_bubble = pet.ai_dialog.is_none() && pet.bubble.is_some();
        let keep_dialog = !pet.menu_open && !pet.stealth && pet.ai_dialog.is_some();
        if self
            .text
            .trim_unused_caches(keep_bubble, pet.menu_open, keep_dialog)
        {
            release_heap_to_os();
        }

        let av = pet.avatar_size();
        self.sprites.set_target_size(av, monitor_scale);

        let bubble_size = if pet.ai_dialog.is_some() {
            None
        } else {
            pet.bubble
                .as_ref()
                .map(|b| self.text.measure_bubble_size(&b.text, monitor_scale))
        };

        let (menu_size, menu_targets) = if pet.menu_open {
            let input = MenuRenderInput {
                lang: pet.lang(),
                page: pet.menu_page,
                roast_disabled: pet.roast_disabled,
                autostart_enabled: pet.autostart_enabled,
                config: &pet.config,
                hw: &pet.hw_status,
                media_playing: pet.media_playing,
                pomodoro_rem_secs: pet.pomodoro_remaining_secs(),
                hovered_idx: pet.menu_hover,
                ai_memory_used: if matches!(
                    pet.menu_page,
                    crate::core::pet::MenuPage::AiSettings | crate::core::pet::MenuPage::AiMemory
                ) {
                    pet.ai_memory_used_turns()
                } else {
                    0
                },
                confirm_clear_memory: pet.confirm_clear_memory,
                confirm_clear_pack_memory: pet.confirm_clear_pack_memory,
                discovered_packs: &pet.discovered_packs,
                pack_status_hint: pet.pack_status_hint.as_deref(),
                pack_revision: crate::core::packs::pack_revision(),
                update_status: &pet.update_status,
            };
            let m = self.text.get_menu(&input, monitor_scale);
            (
                Some((m.graphic.logical_w, m.graphic.logical_h)),
                m.targets.clone(),
            )
        } else {
            (None, Vec::new())
        };

        let (dialog_size, dialog_targets, dialog_max_scroll_y) = if !pet.menu_open && !pet.stealth {
            if let Some(dlg) = &pet.ai_dialog {
                let input = AiDialogRenderInput {
                    lang: pet.lang(),
                    dialog: dlg,
                    hovered_idx: pet.ai_dialog_hover,
                };
                let d = self.text.get_ai_dialog(&input, monitor_scale);
                (
                    Some((d.graphic.logical_w, d.graphic.logical_h)),
                    d.targets.clone(),
                    d.max_scroll_y,
                )
            } else {
                (None, Vec::new(), 0)
            }
        } else {
            (None, Vec::new(), 0)
        };

        let layout = pet.compute_layout(bubble_size, menu_size, dialog_size);
        let phys_w = ((layout.surf_w as f64) * monitor_scale).round().max(1.0) as u32;
        let phys_h = ((layout.surf_h as f64) * monitor_scale).round().max(1.0) as u32;

        FrameLayout {
            layout,
            menu_targets,
            dialog_targets,
            dialog_max_scroll_y,
            phys_w,
            phys_h,
        }
    }

    pub fn render_frame(
        &mut self,
        pet: &PetState,
        frame: &FrameLayout,
        monitor_scale: f64,
        float_px: i32,
    ) -> &[u8] {
        if self.canvas.width() != frame.phys_w || self.canvas.height() != frame.phys_h {
            self.canvas = Pixmap::new(frame.phys_w.max(1), frame.phys_h.max(1))
                .unwrap_or_else(|| Pixmap::new(1, 1).unwrap());
        }
        self.canvas.fill(Color::TRANSPARENT);

        if pet.is_hidden() {
            return self.canvas.data();
        }

        // 1. Speech bubble with pointer tail & fade-in/out alpha
        if let (Some(b), Some(rect)) = (&pet.bubble, frame.layout.bubble_rect) {
            let alpha = pet.bubble_alpha();
            if alpha > 0.01 {
                let g = self.text.get_bubble(
                    &b.text,
                    b.style,
                    frame.layout.bubble_above,
                    frame.layout.bubble_tail_x_in_bubble,
                    monitor_scale,
                );
                let px = ((rect.x as f64) * monitor_scale).round() as i32;
                let py = ((rect.y as f64) * monitor_scale).round() as i32;
                let paint = PixmapPaint {
                    opacity: alpha,
                    ..PixmapPaint::default()
                };
                self.canvas.draw_pixmap(
                    px,
                    py,
                    g.pixmap.as_ref(),
                    &paint,
                    Transform::identity(),
                    None,
                );
            }
        }

        // 2. Avatar sprite with squash-and-stretch + drag/music tilt
        if let Some(sprite) = self
            .sprites
            .get_or_load(pet.effective_sprite_mood(), pet.mood_variant_seed)
        {
            let av = pet.avatar_size();
            let float_headroom = frame.layout.avatar_rect.h - av;
            let ax = ((frame.layout.avatar_visual_x as f64) * monitor_scale) as f32;
            let ay = (((frame.layout.avatar_rect.y + float_headroom - float_px) as f64)
                * monitor_scale) as f32;

            let (sx, sy, angle_rad) = pet.avatar_transform_params();
            let opacity = if pet.stealth {
                pet.config.stealth_opacity
            } else {
                pet.config.normal_opacity
            };

            let is_identity =
                (sx - 1.0).abs() < 0.001 && (sy - 1.0).abs() < 0.001 && angle_rad.abs() < 0.001;

            if is_identity {
                let paint = PixmapPaint {
                    opacity,
                    ..PixmapPaint::default()
                };
                self.canvas.draw_pixmap(
                    ax.round() as i32,
                    ay.round() as i32,
                    sprite.as_ref(),
                    &paint,
                    Transform::identity(),
                    None,
                );
            } else {
                let w = sprite.width() as f32;
                let h = sprite.height() as f32;
                let pivot_x = ax + w * 0.5;
                let pivot_y = ay + h * 0.78;
                let tr = Transform::from_translate(-w * 0.5, -h * 0.78)
                    .post_scale(sx, sy)
                    .post_rotate(angle_rad.to_degrees())
                    .post_translate(pivot_x, pivot_y);
                let paint = PixmapPaint {
                    opacity,
                    quality: FilterQuality::Bilinear,
                    ..PixmapPaint::default()
                };
                self.canvas
                    .draw_pixmap(0, 0, sprite.as_ref(), &paint, tr, None);
            }
        }

        // 3. Material 3 Context / Settings Card
        if pet.menu_open {
            if let Some(rect) = frame.layout.menu_rect {
                let px = ((rect.x as f64) * monitor_scale).round() as i32;
                let py = ((rect.y as f64) * monitor_scale).round() as i32;
                if let Some(m) = self.text.last_cached_menu() {
                    self.canvas.draw_pixmap(
                        px,
                        py,
                        m.graphic.pixmap.as_ref(),
                        &PixmapPaint::default(),
                        Transform::identity(),
                        None,
                    );
                } else {
                    let input = MenuRenderInput {
                        lang: pet.lang(),
                        page: pet.menu_page,
                        roast_disabled: pet.roast_disabled,
                        autostart_enabled: pet.autostart_enabled,
                        config: &pet.config,
                        hw: &pet.hw_status,
                        media_playing: pet.media_playing,
                        pomodoro_rem_secs: pet.pomodoro_remaining_secs(),
                        hovered_idx: pet.menu_hover,
                        ai_memory_used: if matches!(
                            pet.menu_page,
                            crate::core::pet::MenuPage::AiSettings
                                | crate::core::pet::MenuPage::AiMemory
                        ) {
                            pet.ai_memory_used_turns()
                        } else {
                            0
                        },
                        confirm_clear_memory: pet.confirm_clear_memory,
                        confirm_clear_pack_memory: pet.confirm_clear_pack_memory,
                        discovered_packs: &pet.discovered_packs,
                        pack_status_hint: pet.pack_status_hint.as_deref(),
                        pack_revision: crate::core::packs::pack_revision(),
                        update_status: &pet.update_status,
                    };
                    let m = self.text.get_menu(&input, monitor_scale);
                    self.canvas.draw_pixmap(
                        px,
                        py,
                        m.graphic.pixmap.as_ref(),
                        &PixmapPaint::default(),
                        Transform::identity(),
                        None,
                    );
                }
            }
        }

        // 4. AI Detailed Diagnosis Dialog (hidden temporarily while menu is open or stealth)
        if !pet.menu_open && !pet.stealth {
            if let (Some(dlg), Some(rect)) = (&pet.ai_dialog, frame.layout.dialog_rect) {
                let px = ((rect.x as f64) * monitor_scale).round() as i32;
                let py = ((rect.y as f64) * monitor_scale).round() as i32;
                if let Some(d) = self.text.last_cached_dialog() {
                    self.canvas.draw_pixmap(
                        px,
                        py,
                        d.graphic.pixmap.as_ref(),
                        &PixmapPaint::default(),
                        Transform::identity(),
                        None,
                    );
                } else {
                    let input = AiDialogRenderInput {
                        lang: pet.lang(),
                        dialog: dlg,
                        hovered_idx: pet.ai_dialog_hover,
                    };
                    let d = self.text.get_ai_dialog(&input, monitor_scale);
                    self.canvas.draw_pixmap(
                        px,
                        py,
                        d.graphic.pixmap.as_ref(),
                        &PixmapPaint::default(),
                        Transform::identity(),
                        None,
                    );
                }
            }
        }

        self.canvas.data()
    }
}

#[cfg(test)]
impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

/// Converts premultiplied RGBA8888 (`tiny_skia::Pixmap::data()`) into premultiplied BGRA8888
/// expected by Wayland `wl_shm::Format::Argb8888` (LE) and Win32 `UpdateLayeredWindow`.
#[inline]
pub fn copy_rgba_to_bgra(src_rgba: &[u8], dst_bgra: &mut [u8]) {
    debug_assert_eq!(src_rgba.len(), dst_bgra.len());
    for (src, dst) in src_rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(dst_bgra.as_chunks_mut::<4>().0.iter_mut())
    {
        dst[0] = src[2];
        dst[1] = src[1];
        dst[2] = src[0];
        dst[3] = src[3];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::config::AppConfig;
    use crate::core::mood::Mood;
    use crate::core::pet::MenuPage;

    #[test]
    fn renders_cjk_and_color_emoji_bubble_with_avatar_and_menu() {
        let mut renderer = Renderer::new();
        let mut pet = PetState::new(16, 12, false, AppConfig::default());
        pet.show_message("🔥 显卡 80°C · 内存 45%，喵~", Mood::Angry, 6);
        pet.menu_open = true;
        pet.menu_page = MenuPage::QuickActions;
        pet.menu_hover = Some(1);

        let frame = renderer.compute_frame_layout(&pet, 1.6);
        assert!(frame.phys_w > 200);
        assert!(frame.phys_h > 200);
        assert_eq!(frame.menu_targets.len(), 7);

        if let Some(b) = &mut pet.bubble {
            b.shown_at = std::time::Instant::now() - std::time::Duration::from_secs(1);
        }
        let rgba = renderer.render_frame(&pet, &frame, 1.6, 3);
        assert_eq!(rgba.len(), (frame.phys_w * frame.phys_h * 4) as usize);

        let opaque_count = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] > 200)
            .count();
        assert!(opaque_count > 5000, "too few opaque pixels: {opaque_count}");

        let b_rect = frame.layout.bubble_rect.expect("bubble rect missing");
        let bx0 = ((b_rect.x as f64) * 1.6) as usize;
        let by0 = ((b_rect.y as f64) * 1.6) as usize;
        let bw = ((b_rect.w as f64) * 1.6) as usize;
        let bh = ((b_rect.h as f64) * 1.6) as usize;
        let mut warm_color_pixels = 0usize;
        for y in by0..(by0 + bh).min(frame.phys_h as usize) {
            for x in bx0..(bx0 + bw).min(frame.phys_w as usize) {
                let i = (y * frame.phys_w as usize + x) * 4;
                let (r, g, b, a) = (rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]);
                if a > 180 && r > 180 && r > b.saturating_add(40) && g < 200 {
                    warm_color_pixels += 1;
                }
            }
        }
        assert!(
            warm_color_pixels > 20,
            "expected colored border/emoji pixels in bubble, found {warm_color_pixels}"
        );

        // Regression test: very short bubbles ("hi", "OK") must not panic in tail_cx clamp.
        for short_txt in ["hi", "OK", "!"] {
            let mut short_pet = PetState::new(16, 12, false, AppConfig::default());
            short_pet.show_message(short_txt, Mood::Wink, 4);
            let sf = renderer.compute_frame_layout(&short_pet, 1.6);
            let s_rgba = renderer.render_frame(&short_pet, &sf, 1.6, 0);
            assert_eq!(s_rgba.len(), (sf.phys_w * sf.phys_h * 4) as usize);
        }

        // Verify Settings (14), About (5), AiSettings (17), AiProviders (23), AiFormats (7), & AiModels across all 4 languages
        let expected_providers = 1 + crate::core::config::AI_PROVIDERS.len();
        let expected_formats = 1 + crate::core::config::AI_FORMAT_OPTIONS.len();
        let expected_models = 2 + pet.config.ai.selectable_models().len();
        for lang_code in ["zh-CN", "zh-TW", "en", "ja"] {
            pet.config.language = lang_code.to_string();
            pet.menu_page = MenuPage::Settings;
            let settings_frame = renderer.compute_frame_layout(&pet, 1.6);
            assert_eq!(settings_frame.menu_targets.len(), 17);
            let s_rgba = renderer.render_frame(&pet, &settings_frame, 1.6, 0);
            assert_eq!(
                s_rgba.len(),
                (settings_frame.phys_w * settings_frame.phys_h * 4) as usize
            );

            pet.discovered_packs = crate::core::packs::discover_packs_in(std::path::Path::new(""));
            pet.menu_page = MenuPage::Packs;
            let packs_frame = renderer.compute_frame_layout(&pet, 1.6);
            assert!(packs_frame.menu_targets.len() >= 4);
            let pk_rgba = renderer.render_frame(&pet, &packs_frame, 1.6, 0);
            assert_eq!(
                pk_rgba.len(),
                (packs_frame.phys_w * packs_frame.phys_h * 4) as usize
            );

            pet.menu_page = MenuPage::HwSettings;
            let hw_frame = renderer.compute_frame_layout(&pet, 1.6);
            assert_eq!(hw_frame.menu_targets.len(), 9);
            let hw_rgba = renderer.render_frame(&pet, &hw_frame, 1.6, 0);
            assert_eq!(
                hw_rgba.len(),
                (hw_frame.phys_w * hw_frame.phys_h * 4) as usize
            );

            pet.menu_page = MenuPage::About;
            let about_frame = renderer.compute_frame_layout(&pet, 1.6);
            assert_eq!(about_frame.menu_targets.len(), 5);
            let ab_rgba = renderer.render_frame(&pet, &about_frame, 1.6, 0);
            assert_eq!(
                ab_rgba.len(),
                (about_frame.phys_w * about_frame.phys_h * 4) as usize
            );

            pet.menu_page = MenuPage::AiSettings;
            let ai_frame = renderer.compute_frame_layout(&pet, 1.6);
            assert_eq!(ai_frame.menu_targets.len(), 17);
            let a_rgba = renderer.render_frame(&pet, &ai_frame, 1.6, 0);
            assert_eq!(
                a_rgba.len(),
                (ai_frame.phys_w * ai_frame.phys_h * 4) as usize
            );

            pet.menu_page = MenuPage::AiProviders;
            let prov_frame = renderer.compute_frame_layout(&pet, 1.6);
            assert_eq!(prov_frame.menu_targets.len(), expected_providers);
            let p_rgba = renderer.render_frame(&pet, &prov_frame, 1.6, 0);
            assert_eq!(
                p_rgba.len(),
                (prov_frame.phys_w * prov_frame.phys_h * 4) as usize
            );

            pet.menu_page = MenuPage::AiFormats;
            let fmt_frame = renderer.compute_frame_layout(&pet, 1.6);
            assert_eq!(fmt_frame.menu_targets.len(), expected_formats);
            let f_rgba = renderer.render_frame(&pet, &fmt_frame, 1.6, 0);
            assert_eq!(
                f_rgba.len(),
                (fmt_frame.phys_w * fmt_frame.phys_h * 4) as usize
            );

            pet.menu_page = MenuPage::AiModels;
            let mdl_frame = renderer.compute_frame_layout(&pet, 1.6);
            assert_eq!(mdl_frame.menu_targets.len(), expected_models);
            let m_rgba = renderer.render_frame(&pet, &mdl_frame, 1.6, 0);
            assert_eq!(
                m_rgba.len(),
                (mdl_frame.phys_w * mdl_frame.phys_h * 4) as usize
            );

            // AiMemory: 1 back + 8 turns + 7 context + 7 summary + 5 ratio + 1 clear = 29 (30 when confirming)
            pet.menu_page = MenuPage::AiMemory;
            pet.confirm_clear_memory = false;
            let mem_frame = renderer.compute_frame_layout(&pet, 1.6);
            assert_eq!(mem_frame.menu_targets.len(), 29);
            let mem_rgba = renderer.render_frame(&pet, &mem_frame, 1.6, 0);
            assert_eq!(
                mem_rgba.len(),
                (mem_frame.phys_w * mem_frame.phys_h * 4) as usize
            );

            pet.confirm_clear_memory = true;
            let mem_confirm_frame = renderer.compute_frame_layout(&pet, 1.6);
            assert_eq!(mem_confirm_frame.menu_targets.len(), 30);
            pet.confirm_clear_memory = false;
        }

        // Verify AI Diagnosis Dialog across all 4 languages (Markdown + follow-up drawer + multi-turn + loading)
        use crate::core::pet::{AiDialogAction, AiDialogState, AiDialogTurn};
        pet.menu_open = false;
        let mut md_detail = String::from(
            "## 原因\n\
**缺少依赖** `pkg-config`，导致编译失败。\n\n\
> *建议先检查系统包管理器*\n\n\
## 修复步骤\n\
```bash\n\
sudo pacman -S pkgconf\n\
cargo check --all-targets\n\
```\n",
        );
        for i in 1..=16 {
            md_detail.push_str(&format!(
                "- Step {i}: Run `cargo check` and verify output.\n"
            ));
        }
        for lang_code in ["zh-CN", "zh-TW", "en", "ja"] {
            pet.config.language = lang_code.to_string();
            let ui = crate::core::i18n::ui_strings(pet.lang());
            pet.ai_dialog = Some(AiDialogState {
                title: ui.ai_dialog_title.to_string(),
                summary: "编译出错啦，喵~".to_string(),
                detail: md_detail.clone(),
                turns: vec![
                    AiDialogTurn {
                        user_label: None,
                        detail: md_detail.clone(),
                    },
                    AiDialogTurn {
                        user_label: Some(ui.btn_followup_explain.to_string()),
                        detail: "### 补充说明\n- 这是第二轮追问的 **Markdown** 回复。".to_string(),
                    },
                ],
                copy_text: md_detail.clone(),
                copied: lang_code == "en",
                cmd_copied: lang_code == "ja",
                follow_up_open: lang_code != "zh-CN",
                loading: lang_code == "zh-TW",
                status_hint: if lang_code == "ja" {
                    Some(ui.ai_followup_cmd_hint.to_string())
                } else {
                    None
                },
                pending_user_label: None,
                dialog_session_id: String::new(),
                dialog_summary: String::new(),
                dialog_history: Vec::new(),
                scroll_y: 40,
                max_scroll_y: 0,
            });
            let dlg_frame = renderer.compute_frame_layout(&pet, 1.6);
            if lang_code == "zh-CN" {
                assert_eq!(dlg_frame.dialog_targets.len(), 4);
                assert_eq!(dlg_frame.dialog_targets[0].action, AiDialogAction::Close);
                assert_eq!(dlg_frame.dialog_targets[1].action, AiDialogAction::Copy);
                assert_eq!(
                    dlg_frame.dialog_targets[2].action,
                    AiDialogAction::ToggleFollowUp
                );
                assert_eq!(dlg_frame.dialog_targets[3].action, AiDialogAction::Close);
            } else {
                assert_eq!(dlg_frame.dialog_targets.len(), 8);
                assert_eq!(
                    dlg_frame.dialog_targets[1].action,
                    AiDialogAction::FollowUpExplain
                );
                assert_eq!(
                    dlg_frame.dialog_targets[2].action,
                    AiDialogAction::FollowUpAlternative
                );
                assert_eq!(
                    dlg_frame.dialog_targets[3].action,
                    AiDialogAction::FollowUpClipboard
                );
                assert_eq!(
                    dlg_frame.dialog_targets[4].action,
                    AiDialogAction::CopyTerminalAsk
                );
            }
            assert!(
                dlg_frame.dialog_max_scroll_y > 0,
                "expected scrollable detail"
            );
            assert!(dlg_frame.layout.dialog_rect.is_some());
            assert!(dlg_frame.layout.bubble_rect.is_none());
            let d_rgba = renderer.render_frame(&pet, &dlg_frame, 1.6, 0);
            assert_eq!(
                d_rgba.len(),
                (dlg_frame.phys_w * dlg_frame.phys_h * 4) as usize
            );
        }
    }
}
