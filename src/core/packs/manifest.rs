use crate::core::i18n::Language;
use crate::core::mood::Mood;
use serde::{Deserialize, Serialize};

pub const DEFAULT_PACK_ID: &str = "hakimi";
pub const CURRENT_PACK_SCHEMA_VERSION: u32 = 1;

pub const DEFAULT_PACK_TOML: &str = include_str!("../../../packs/hakimi/pack.toml");
pub const DEFAULT_PERSONA_MD: &str = include_str!("../../../packs/hakimi/persona.md");
pub const DEFAULT_QUIPS_TOML: &str = include_str!("../../../packs/hakimi/quips.toml");

pub fn embedded_default_pngs(mood: Mood) -> &'static [&'static [u8]] {
    match mood {
        Mood::Wink => &[include_bytes!("../../../packs/hakimi/sprites/wink.png")],
        Mood::Stare => &[include_bytes!("../../../packs/hakimi/sprites/stare.png")],
        Mood::Angry => &[include_bytes!("../../../packs/hakimi/sprites/angry.png")],
        Mood::Sweat => &[
            include_bytes!("../../../packs/hakimi/sprites/sweat.png"),
            include_bytes!("../../../packs/hakimi/sprites/sweat_2.png"),
        ],
        Mood::Sparkle => &[
            include_bytes!("../../../packs/hakimi/sprites/sparkle.png"),
            include_bytes!("../../../packs/hakimi/sprites/sparkle_2.png"),
        ],
        Mood::Sleepy => &[include_bytes!("../../../packs/hakimi/sprites/sleepy.png")],
        Mood::Peace => &[include_bytes!("../../../packs/hakimi/sprites/peace.png")],
        Mood::Shock => &[include_bytes!("../../../packs/hakimi/sprites/shock.png")],
        Mood::Paw => &[include_bytes!("../../../packs/hakimi/sprites/paw.png")],
        Mood::Drag => &[include_bytes!("../../../packs/hakimi/sprites/drag.png")],
        Mood::Laugh => &[include_bytes!("../../../packs/hakimi/sprites/laugh.png")],
        Mood::Music => &[include_bytes!("../../../packs/hakimi/sprites/music.png")],
        Mood::Think => &[include_bytes!("../../../packs/hakimi/sprites/think.png")],
        Mood::Shy => &[include_bytes!("../../../packs/hakimi/sprites/shy.png")],
        Mood::Cry => &[include_bytes!("../../../packs/hakimi/sprites/cry.png")],
        Mood::Yawn => &[include_bytes!("../../../packs/hakimi/sprites/yawn.png")],
        Mood::Love => &[include_bytes!("../../../packs/hakimi/sprites/love.png")],
        Mood::Coffee => &[include_bytes!("../../../packs/hakimi/sprites/coffee.png")],
        Mood::ThinkingDrag => &[include_bytes!(
            "../../../packs/hakimi/sprites/thinking_drag.png"
        )],
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PackManifest {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub persona: Option<String>,
    #[serde(default)]
    pub quips: Option<String>,
    #[serde(default)]
    pub sprites_dir: Option<String>,
    #[serde(default)]
    pub recommended_size: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct QuipLine {
    pub mood: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct LocalizedQuips {
    pub welcome: Option<String>,
    pub wake: Option<String>,
    pub pomo_done: Option<String>,
    pub late_night: Vec<String>,
    pub drag_drop: Vec<QuipLine>,
    pub poke: Vec<QuipLine>,
    pub poke_streak: Vec<QuipLine>,
    pub poke_media: Vec<QuipLine>,
}

impl LocalizedQuips {
    pub fn iter_all_lines(&self) -> impl Iterator<Item = &QuipLine> {
        self.drag_drop
            .iter()
            .chain(self.poke.iter())
            .chain(self.poke_streak.iter())
            .chain(self.poke_media.iter())
    }
}

/// Pure-data quip override table. Supports optional top-level default fields as well as
/// per-language sections `[zh-CN]`, `[zh-TW]`, `[en]`, and `[ja]`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct PackQuips {
    #[serde(flatten)]
    pub default: LocalizedQuips,
    #[serde(rename = "zh-CN")]
    pub zh_cn: Option<LocalizedQuips>,
    #[serde(rename = "zh-TW")]
    pub zh_tw: Option<LocalizedQuips>,
    pub en: Option<LocalizedQuips>,
    pub ja: Option<LocalizedQuips>,
}

impl PackQuips {
    pub fn for_lang(&self, lang: Language) -> Option<&LocalizedQuips> {
        match lang {
            Language::ZhCn => self.zh_cn.as_ref(),
            Language::ZhTw => self.zh_tw.as_ref(),
            Language::En => self.en.as_ref(),
            Language::Ja => self.ja.as_ref(),
        }
    }

    pub fn iter_sections(&self) -> impl Iterator<Item = (&'static str, &LocalizedQuips)> {
        [
            Some(("default", &self.default)),
            self.zh_cn.as_ref().map(|s| ("zh-CN", s)),
            self.zh_tw.as_ref().map(|s| ("zh-TW", s)),
            self.en.as_ref().map(|s| ("en", s)),
            self.ja.as_ref().map(|s| ("ja", s)),
        ]
        .into_iter()
        .flatten()
    }
}

/// Extracts a language-specific section from `persona.md` (`## zh-CN`, `## zh-TW`, `## en`,
/// `## ja`, or `## default`). If the file contains no language headings, returns the full trimmed
/// markdown so single-language persona files work out of the box.
pub fn parse_persona_sections(markdown: &str, lang: Language) -> Option<String> {
    let target = lang.code();
    let mut saw_lang_heading = false;
    let mut current: Option<&'static str> = None;
    let mut target_buf = String::new();
    let mut default_buf = String::new();
    let mut first_buf = String::new();
    let mut first_tag: Option<&'static str> = None;

    for line in markdown.lines() {
        let trimmed = line.trim();
        if let Some(heading) = trimmed.strip_prefix("##") {
            let tag = heading.trim().trim_start_matches('#').trim();
            let norm = match tag.to_ascii_lowercase().replace('_', "-").as_str() {
                "zh-cn" | "zh-hans" | "zh" | "cn" => Some("zh-CN"),
                "zh-tw" | "zh-hk" | "zh-hant" | "tw" | "hk" => Some("zh-TW"),
                "en" | "english" => Some("en"),
                "ja" | "jp" | "japanese" => Some("ja"),
                "default" => Some("default"),
                _ => None,
            };
            if let Some(lang_tag) = norm {
                saw_lang_heading = true;
                current = Some(lang_tag);
                if first_tag.is_none() {
                    first_tag = Some(lang_tag);
                }
                continue;
            }
        }
        if let Some(cur) = current {
            if cur == target {
                target_buf.push_str(line);
                target_buf.push('\n');
            }
            if cur == "default" {
                default_buf.push_str(line);
                default_buf.push('\n');
            }
            if Some(cur) == first_tag {
                first_buf.push_str(line);
                first_buf.push('\n');
            }
        }
    }

    if !saw_lang_heading {
        let full = markdown.trim();
        return (!full.is_empty()).then(|| full.to_string());
    }

    for candidate in [target_buf, default_buf, first_buf] {
        let trimmed = candidate.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    None
}
