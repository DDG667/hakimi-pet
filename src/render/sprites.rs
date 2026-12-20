use crate::core::mood::{Mood, ALL_MOODS};
use image::{imageops::FilterType, RgbaImage};
use std::collections::HashMap;
use std::path::PathBuf;
use tiny_skia::{Pixmap, PremultipliedColorU8};

fn embedded_pngs(mood: Mood) -> &'static [&'static [u8]] {
    match mood {
        Mood::Wink => &[include_bytes!("../../sprites/wink.png")],
        Mood::Stare => &[include_bytes!("../../sprites/stare.png")],
        Mood::Angry => &[include_bytes!("../../sprites/angry.png")],
        Mood::Sweat => &[
            include_bytes!("../../sprites/sweat.png"),
            include_bytes!("../../sprites/sweat_2.png"),
        ],
        Mood::Sparkle => &[
            include_bytes!("../../sprites/sparkle.png"),
            include_bytes!("../../sprites/sparkle_2.png"),
        ],
        Mood::Sleepy => &[include_bytes!("../../sprites/sleepy.png")],
        Mood::Peace => &[include_bytes!("../../sprites/peace.png")],
        Mood::Shock => &[include_bytes!("../../sprites/shock.png")],
        Mood::Paw => &[include_bytes!("../../sprites/paw.png")],
        Mood::Drag => &[include_bytes!("../../sprites/drag.png")],
        Mood::Laugh => &[include_bytes!("../../sprites/laugh.png")],
        Mood::Music => &[include_bytes!("../../sprites/music.png")],
        Mood::Think => &[include_bytes!("../../sprites/think.png")],
        Mood::Shy => &[include_bytes!("../../sprites/shy.png")],
        Mood::Cry => &[include_bytes!("../../sprites/cry.png")],
        Mood::Yawn => &[include_bytes!("../../sprites/yawn.png")],
        Mood::Love => &[include_bytes!("../../sprites/love.png")],
        Mood::Coffee => &[include_bytes!("../../sprites/coffee.png")],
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

#[derive(Clone)]
enum SpriteSource {
    Embedded(&'static [u8]),
    External(PathBuf),
}

impl SpriteSource {
    fn decode(&self) -> Option<RgbaImage> {
        match self {
            SpriteSource::Embedded(bytes) => {
                image::load_from_memory(bytes).ok().map(|i| i.to_rgba8())
            }
            SpriteSource::External(path) => {
                let bytes = std::fs::read(path).ok()?;
                image::load_from_memory(&bytes).ok().map(|i| i.to_rgba8())
            }
        }
    }
}

pub struct SpriteStore {
    sources: HashMap<Mood, Vec<SpriteSource>>,
    scaled: HashMap<(Mood, usize), Pixmap>,
    last_decoded: Option<((Mood, usize), RgbaImage)>,
    scaled_phys_size: u32,
}

impl SpriteStore {
    pub fn load() -> Self {
        let ext_dir = external_sprite_dir();
        let mut sources = HashMap::with_capacity(ALL_MOODS.len());

        for mood in ALL_MOODS {
            let embedded = embedded_pngs(mood);
            let mut variants = Vec::with_capacity(embedded.len());

            for (idx, bytes) in embedded.iter().enumerate() {
                let ext = ext_dir.as_ref().and_then(|dir| {
                    let filename = if idx == 0 {
                        format!("{}.png", mood.as_str())
                    } else {
                        format!("{}_{}.png", mood.as_str(), idx + 1)
                    };
                    let path = dir.join(filename);
                    path.is_file().then_some(path)
                });
                match ext {
                    Some(path) => variants.push(SpriteSource::External(path)),
                    None => variants.push(SpriteSource::Embedded(bytes)),
                }
            }

            if let Some(dir) = &ext_dir {
                for n in (embedded.len() + 1)..=8 {
                    let path = dir.join(format!("{}_{}.png", mood.as_str(), n));
                    if !path.is_file() {
                        break;
                    }
                    variants.push(SpriteSource::External(path));
                }
            }

            if !variants.is_empty() {
                sources.insert(mood, variants);
            }
        }

        Self {
            sources,
            scaled: HashMap::with_capacity(4),
            last_decoded: None,
            scaled_phys_size: 136,
        }
    }

    pub fn set_target_size(&mut self, avatar_logical_size: i32, monitor_scale: f64) {
        let phys = ((avatar_logical_size as f64) * monitor_scale)
            .round()
            .max(32.0) as u32;
        if phys != self.scaled_phys_size {
            self.scaled.clear();
            self.scaled_phys_size = phys;
        }
    }

    pub fn get_or_load(&mut self, mood: Mood, variant_seed: u64) -> Option<&Pixmap> {
        let resolved_mood = if self.sources.contains_key(&mood) {
            mood
        } else {
            Mood::Wink
        };
        let variants = self.sources.get(&resolved_mood)?;
        if variants.is_empty() {
            return None;
        }
        let idx = (variant_seed as usize) % variants.len();
        let key = (resolved_mood, idx);
        if !self.scaled.contains_key(&key) {
            let phys = self.scaled_phys_size.max(32);
            let cached_match = self.last_decoded.as_ref().is_some_and(|(k, _)| *k == key);
            if !cached_match {
                let decoded = variants[idx].decode().or_else(|| {
                    let fallback = embedded_pngs(resolved_mood)
                        .get(idx)
                        .copied()
                        .or_else(|| embedded_pngs(Mood::Wink).first().copied())?;
                    image::load_from_memory(fallback).ok().map(|i| i.to_rgba8())
                })?;
                self.last_decoded = Some((key, decoded));
            }
            let (_, img) = self.last_decoded.as_ref()?;
            let pix = if img.width() == phys && img.height() == phys {
                rgba_to_premultiplied_pixmap(img)?
            } else {
                let resized = image::imageops::resize(img, phys, phys, FilterType::Lanczos3);
                rgba_to_premultiplied_pixmap(&resized)?
            };
            self.scaled.insert(key, pix);
        }
        self.scaled.get(&key)
    }

    #[cfg(test)]
    pub fn variant_count(&self, mood: Mood) -> usize {
        self.sources.get(&mood).map_or(0, Vec::len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_all_18_moods_with_multi_variants() {
        let mut store = SpriteStore::load();
        assert_eq!(ALL_MOODS.len(), 18);
        assert_eq!(store.sources.len(), ALL_MOODS.len());
        assert!(
            store.scaled.is_empty(),
            "lazy loader must not decode on startup"
        );
        assert_eq!(store.variant_count(Mood::Sweat), 2);
        assert_eq!(store.variant_count(Mood::Sparkle), 2);

        let total_variants: usize = ALL_MOODS.iter().map(|&m| store.variant_count(m)).sum();
        assert!(total_variants >= 20);

        store.set_target_size(136, 1.0);
        for mood in ALL_MOODS {
            let count = store.variant_count(mood);
            for idx in 0..count {
                let pix = store
                    .get_or_load(mood, idx as u64)
                    .expect("missing scaled mood pixmap");
                assert!(pix.width() >= 32 && pix.height() >= 32);
            }
        }

        let sweat0 = store.get_or_load(Mood::Sweat, 0).unwrap().data().to_vec();
        let sweat1 = store.get_or_load(Mood::Sweat, 1).unwrap().data().to_vec();
        assert_ne!(sweat0, sweat1);

        let sparkle0 = store.get_or_load(Mood::Sparkle, 0).unwrap().data().to_vec();
        let sparkle1 = store.get_or_load(Mood::Sparkle, 1).unwrap().data().to_vec();
        assert_ne!(sparkle0, sparkle1);
    }
}
