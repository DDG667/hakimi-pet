use crate::core::mood::{ALL_MOODS, Mood};
use image::{RgbaImage, imageops::FilterType};
use std::collections::HashMap;
use std::path::PathBuf;
use tiny_skia::{Pixmap, PremultipliedColorU8};

fn embedded_png(mood: Mood) -> &'static [u8] {
    match mood {
        Mood::Wink => include_bytes!("../../sprites/wink.png"),
        Mood::Stare => include_bytes!("../../sprites/stare.png"),
        Mood::Angry => include_bytes!("../../sprites/angry.png"),
        Mood::Sweat => include_bytes!("../../sprites/sweat.png"),
        Mood::Sparkle => include_bytes!("../../sprites/sparkle.png"),
        Mood::Sleepy => include_bytes!("../../sprites/sleepy.png"),
        Mood::Peace => include_bytes!("../../sprites/peace.png"),
        Mood::Shock => include_bytes!("../../sprites/shock.png"),
        Mood::Paw => include_bytes!("../../sprites/paw.png"),
        Mood::Drag => include_bytes!("../../sprites/drag.png"),
        Mood::Laugh => include_bytes!("../../sprites/laugh.png"),
        Mood::Music => include_bytes!("../../sprites/music.png"),
    }
}

fn external_sprite_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let mut dir = exe.parent()?;
    for _ in 0..4 {
        let candidate = dir.join("sprites");
        if candidate.is_dir() {
            return Some(candidate);
        }
        dir = dir.parent()?;
    }
    None
}

pub fn rgba_to_premultiplied_pixmap(img: &RgbaImage) -> Option<Pixmap> {
    let w = img.width();
    let h = img.height();
    let mut pixmap = Pixmap::new(w, h)?;
    let dst = pixmap.pixels_mut();
    for (src_px, dst_px) in img.pixels().zip(dst.iter_mut()) {
        let [r, g, b, a] = src_px.0;
        *dst_px = PremultipliedColorU8::from_rgba(
            ((r as u16 * a as u16 + 127) / 255) as u8,
            ((g as u16 * a as u16 + 127) / 255) as u8,
            ((b as u16 * a as u16 + 127) / 255) as u8,
            a,
        )?;
    }
    Some(pixmap)
}

pub struct SpriteStore {
    raw: HashMap<Mood, RgbaImage>,
    scaled: HashMap<Mood, Pixmap>,
    scaled_phys_size: u32,
}

impl SpriteStore {
    pub fn load() -> Self {
        let ext_dir = external_sprite_dir();
        let mut raw = HashMap::with_capacity(ALL_MOODS.len());

        for mood in ALL_MOODS {
            let mut decoded: Option<RgbaImage> = None;
            if let Some(dir) = &ext_dir {
                let path = dir.join(format!("{}.png", mood.as_str()));
                if let Ok(bytes) = std::fs::read(&path) {
                    if let Ok(img) = image::load_from_memory(&bytes) {
                        decoded = Some(img.to_rgba8());
                    }
                }
            }
            if decoded.is_none() {
                if let Ok(img) = image::load_from_memory(embedded_png(mood)) {
                    decoded = Some(img.to_rgba8());
                }
            }
            if let Some(img) = decoded {
                raw.insert(mood, img);
            }
        }

        let mut store = Self {
            raw,
            scaled: HashMap::with_capacity(ALL_MOODS.len()),
            scaled_phys_size: 0,
        };
        store.ensure_scale(136, 1.0);
        store
    }

    pub fn ensure_scale(&mut self, avatar_logical_size: i32, monitor_scale: f64) {
        let phys = ((avatar_logical_size as f64) * monitor_scale)
            .round()
            .max(32.0) as u32;
        if phys == self.scaled_phys_size && !self.scaled.is_empty() {
            return;
        }
        self.scaled.clear();
        for (&mood, img) in &self.raw {
            let resized = if img.width() == phys && img.height() == phys {
                img.clone()
            } else {
                image::imageops::resize(img, phys, phys, FilterType::Lanczos3)
            };
            if let Some(pix) = rgba_to_premultiplied_pixmap(&resized) {
                self.scaled.insert(mood, pix);
            }
        }
        self.scaled_phys_size = phys;
    }

    pub fn get(&self, mood: Mood) -> Option<&Pixmap> {
        self.scaled
            .get(&mood)
            .or_else(|| self.scaled.get(&Mood::Wink))
    }
}
