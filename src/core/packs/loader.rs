use super::manifest::{
    embedded_default_pngs, parse_persona_sections, LocalizedQuips, PackManifest, PackQuips,
    QuipLine, DEFAULT_PACK_TOML, DEFAULT_PERSONA_MD, DEFAULT_QUIPS_TOML,
};
use super::validate::{
    parse_sprite_filename, read_pack_text_if_present, resolve_safe_pack_entry, validate_pack_dir,
    validate_relative_subpath, MAX_PERSONA_BYTES, MAX_QUIPS_BYTES,
};
use crate::core::i18n::Language;
use crate::core::mood::{Mood, ALL_MOODS};
use crate::core::status::TrackInfo;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

#[derive(Debug, Clone)]
pub enum PackSpriteSource {
    Embedded(&'static [u8]),
    External(PathBuf),
}

#[derive(Debug, Clone)]
pub struct ActivePack {
    pub manifest: PackManifest,
    pub is_builtin: bool,
    persona_md: Option<String>,
    quips: Option<PackQuips>,
    sprites: HashMap<Mood, Vec<PackSpriteSource>>,
    custom_sprite_moods: usize,
}

impl ActivePack {
    pub fn id(&self) -> &str {
        &self.manifest.id
    }

    pub fn name(&self) -> &str {
        &self.manifest.name
    }

    pub fn custom_sprite_moods(&self) -> usize {
        self.custom_sprite_moods
    }

    pub fn sprites_for_mood(&self, mood: Mood) -> &[PackSpriteSource] {
        self.sprites.get(&mood).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn persona_for_lang(&self, lang: Language) -> String {
        if let Some(md) = self.persona_md.as_deref() {
            if let Some(section) = parse_persona_sections(md, lang) {
                return section;
            }
        }
        parse_persona_sections(DEFAULT_PERSONA_MD, lang).unwrap_or_else(|| {
            "You are Hakimi, a lively purple-haired catgirl desktop pet.".to_string()
        })
    }

    fn pick_localized_str<'a>(
        &'a self,
        lang: Language,
        get: impl Fn(&'a LocalizedQuips) -> Option<&'a str>,
    ) -> Option<&'a str> {
        if self.is_builtin {
            return None;
        }
        let q = self.quips.as_ref()?;
        q.for_lang(lang)
            .and_then(&get)
            .or_else(|| get(&q.default))
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    fn pick_localized_slice<'a>(
        &'a self,
        lang: Language,
        get: impl Fn(&'a LocalizedQuips) -> &'a [QuipLine],
    ) -> Option<&'a [QuipLine]> {
        if self.is_builtin {
            return None;
        }
        let q = self.quips.as_ref()?;
        if let Some(sec) = q.for_lang(lang) {
            let s = get(sec);
            if !s.is_empty() {
                return Some(s);
            }
        }
        let def = get(&q.default);
        (!def.is_empty()).then_some(def)
    }

    pub fn welcome_override(&self, lang: Language) -> Option<&str> {
        self.pick_localized_str(lang, |q| q.welcome.as_deref())
    }

    pub fn wake_override(&self, lang: Language) -> Option<&str> {
        self.pick_localized_str(lang, |q| q.wake.as_deref())
    }

    pub fn pomo_done_override(&self, lang: Language) -> Option<&str> {
        self.pick_localized_str(lang, |q| q.pomo_done.as_deref())
    }

    pub fn late_night_override(&self, lang: Language, hour: u32, min: u32) -> Option<String> {
        if self.is_builtin {
            return None;
        }
        let q = self.quips.as_ref()?;
        let lines = q
            .for_lang(lang)
            .map(|s| s.late_night.as_slice())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                (!q.default.late_night.is_empty()).then_some(q.default.late_night.as_slice())
            })?;
        let raw = &lines[fastrand::usize(..lines.len())];
        Some(apply_simple_placeholders(
            raw,
            &[
                ("{hour:02}", &format!("{hour:02}")),
                ("{min:02}", &format!("{min:02}")),
                ("{hour}", &hour.to_string()),
                ("{min}", &min.to_string()),
            ],
        ))
    }

    pub fn drag_drop_override(
        &self,
        lang: Language,
        avoid: Option<&str>,
    ) -> Option<(Mood, String)> {
        let pool = self.pick_localized_slice(lang, |q| &q.drag_drop)?;
        pick_quip_line(pool, avoid, &[])
    }

    pub fn poke_override(
        &self,
        lang: Language,
        poke_streak: u32,
        daily_pokes: u32,
        media_playing: bool,
        track: Option<&TrackInfo>,
        avoid: Option<&str>,
    ) -> Option<(Mood, String)> {
        let pool = if media_playing {
            self.pick_localized_slice(lang, |q| &q.poke_media)?
        } else if poke_streak >= 3 {
            self.pick_localized_slice(lang, |q| &q.poke_streak)
                .or_else(|| self.pick_localized_slice(lang, |q| &q.poke))?
        } else {
            self.pick_localized_slice(lang, |q| &q.poke)?
        };
        let streak_str = poke_streak.to_string();
        let daily_str = daily_pokes.to_string();
        let track_str = track
            .map(TrackInfo::format_short)
            .filter(|s| !s.is_empty())
            .unwrap_or_default();
        pick_quip_line(
            pool,
            avoid,
            &[
                ("{streak}", &streak_str),
                ("{daily}", &daily_str),
                ("{track}", &track_str),
            ],
        )
    }
}

fn apply_simple_placeholders(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for &(needle, val) in vars {
        if out.contains(needle) {
            out = out.replace(needle, val);
        }
    }
    out
}

fn pick_quip_line(
    pool: &[QuipLine],
    avoid: Option<&str>,
    vars: &[(&str, &str)],
) -> Option<(Mood, String)> {
    if pool.is_empty() {
        return None;
    }
    let rendered: Vec<(Mood, String)> = pool
        .iter()
        .filter_map(|line| {
            let mood = Mood::from_str(&line.mood).ok()?;
            let text = apply_simple_placeholders(line.text.trim(), vars);
            (!text.is_empty()).then_some((mood, text))
        })
        .collect();
    if rendered.is_empty() {
        return None;
    }
    if rendered.len() == 1 {
        return Some(rendered[0].clone());
    }
    if let Some(prev) = avoid {
        let candidates: Vec<&(Mood, String)> = rendered.iter().filter(|(_, t)| t != prev).collect();
        if !candidates.is_empty() {
            return Some(candidates[fastrand::usize(..candidates.len())].clone());
        }
    }
    Some(rendered[fastrand::usize(..rendered.len())].clone())
}

fn build_embedded_sprites_map() -> HashMap<Mood, Vec<PackSpriteSource>> {
    let mut map = HashMap::with_capacity(ALL_MOODS.len());
    for mood in ALL_MOODS {
        let variants: Vec<PackSpriteSource> = embedded_default_pngs(mood)
            .iter()
            .copied()
            .map(PackSpriteSource::Embedded)
            .collect();
        map.insert(mood, variants);
    }
    map
}

pub fn load_builtin_pack() -> ActivePack {
    let manifest: PackManifest = toml::from_str(DEFAULT_PACK_TOML)
        .expect("built-in packs/hakimi/pack.toml must be valid TOML");
    let _default_quips: PackQuips = toml::from_str(DEFAULT_QUIPS_TOML)
        .expect("built-in packs/hakimi/quips.toml must be valid TOML");
    ActivePack {
        manifest,
        is_builtin: true,
        persona_md: Some(DEFAULT_PERSONA_MD.to_string()),
        quips: None,
        sprites: build_embedded_sprites_map(),
        custom_sprite_moods: ALL_MOODS.len(),
    }
}

pub fn load_external_pack_from_dir(
    dir: &Path,
    expected_id: Option<&str>,
) -> Result<(ActivePack, Vec<String>), String> {
    let report = validate_pack_dir(dir).map_err(|errs| errs.join("; "))?;
    if let Some(want) = expected_id {
        if report.manifest.id != want {
            return Err(format!(
                "pack directory '{}' declares mismatched id '{}' (expected '{want}')",
                dir.display(),
                report.manifest.id
            ));
        }
    }
    let root_canon = fs::canonicalize(dir)
        .map_err(|e| format!("failed to canonicalize pack dir {}: {e}", dir.display()))?;

    let persona_md = match report.manifest.persona.as_deref() {
        Some(rel) => read_pack_text_if_present(&root_canon, rel, MAX_PERSONA_BYTES)?,
        None => None,
    };
    let quips = match report.manifest.quips.as_deref() {
        Some(rel) => read_pack_text_if_present(&root_canon, rel, MAX_QUIPS_BYTES)?
            .map(|raw| toml::from_str::<PackQuips>(&raw))
            .transpose()
            .map_err(|e| format!("failed to parse quips.toml: {e}"))?,
        None => None,
    };

    let mut sprites = build_embedded_sprites_map();
    let mut custom_mood_files: HashMap<Mood, Vec<(u8, PathBuf)>> = HashMap::new();
    if let Some(sprites_rel_raw) = report.manifest.sprites_dir.as_deref() {
        let rel = validate_relative_subpath(sprites_rel_raw)?;
        if let Some(sdir) = resolve_safe_pack_entry(&root_canon, &rel)? {
            if sdir.is_dir() {
                let entries = fs::read_dir(&sdir)
                    .map_err(|e| format!("failed to read {}: {e}", sdir.display()))?;
                for entry in entries.flatten() {
                    let name_os = entry.file_name();
                    let Some(name) = name_os.to_str() else {
                        continue;
                    };
                    if let Some((mood, variant_idx)) = parse_sprite_filename(name) {
                        let ep = entry.path();
                        if ep.is_file() {
                            custom_mood_files
                                .entry(mood)
                                .or_default()
                                .push((variant_idx, ep));
                        }
                    }
                }
            }
        }
    }

    let custom_sprite_moods = custom_mood_files.len();
    for (mood, mut files) in custom_mood_files {
        files.sort_by_key(|(idx, _)| *idx);
        let ext_sources: Vec<PackSpriteSource> = files
            .into_iter()
            .map(|(_, path)| PackSpriteSource::External(path))
            .collect();
        if !ext_sources.is_empty() {
            sprites.insert(mood, ext_sources);
        }
    }

    for warn in &report.warnings {
        eprintln!(
            "[hakimi-pet] warning (pack '{}'): {warn}",
            report.manifest.id
        );
    }

    Ok((
        ActivePack {
            manifest: report.manifest,
            is_builtin: false,
            persona_md,
            quips,
            sprites,
            custom_sprite_moods,
        },
        report.warnings,
    ))
}
