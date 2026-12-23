use crate::core::i18n::Language;
use cosmic_text::{fontdb, FontSystem};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

#[derive(Debug, Clone)]
pub enum FontSource {
    File(PathBuf),
    Bytes(Arc<[u8]>),
}

#[derive(Debug, Clone)]
pub struct FontConfig {
    pub custom_fonts: Vec<FontSource>,
    pub sans_serif_family: Option<String>,
    pub use_platform_candidates: bool,
    pub allow_system_scan: bool,
}

impl Default for FontConfig {
    fn default() -> Self {
        Self {
            custom_fonts: Vec::new(),
            sans_serif_family: None,
            use_platform_candidates: true,
            allow_system_scan: true,
        }
    }
}

static FONT_CONFIG_OVERRIDE: OnceLock<FontConfig> = OnceLock::new();

/// Inject host-supplied font configuration (e.g. bundled assets on mobile).
pub fn init_font_config(config: FontConfig) -> Result<(), FontConfig> {
    FONT_CONFIG_OVERRIDE.set(config)
}

pub fn font_config() -> FontConfig {
    FONT_CONFIG_OVERRIDE.get().cloned().unwrap_or_default()
}

struct PlatformFontCandidates {
    latin: &'static [&'static str],
    cjk: &'static [&'static str],
    emoji: &'static [&'static str],
}

fn platform_font_candidates() -> PlatformFontCandidates {
    #[cfg(target_os = "linux")]
    {
        PlatformFontCandidates {
            latin: &[
                "/usr/share/fonts/noto/NotoSans-Medium.ttf",
                "/usr/share/fonts/noto/NotoSans-Bold.ttf",
                "/usr/share/fonts/noto/NotoSans-Regular.ttf",
                "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
                "/usr/share/fonts/google-noto/NotoSans-Regular.ttf",
            ],
            cjk: &[
                "/usr/share/fonts/noto-cjk/NotoSansCJK-Medium.ttc",
                "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/wenquanyi/wqy-zenhei/wqy-zenhei.ttc",
            ],
            emoji: &[
                "/usr/share/fonts/noto/NotoColorEmoji.ttf",
                "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
            ],
        }
    }

    #[cfg(target_os = "android")]
    {
        PlatformFontCandidates {
            latin: &[
                "/system/fonts/Roboto-Regular.ttf",
                "/system/fonts/Roboto-Medium.ttf",
                "/system/fonts/Roboto-Bold.ttf",
                "/system/fonts/RobotoStatic-Regular.ttf",
                "/system/fonts/DroidSans.ttf",
            ],
            cjk: &[
                "/system/fonts/NotoSansCJK-Regular.ttc",
                "/system/fonts/NotoSansSC-Regular.otf",
                "/system/fonts/NotoSansTC-Regular.otf",
                "/system/fonts/NotoSansJP-Regular.otf",
                "/system/fonts/DroidSansFallback.ttf",
            ],
            emoji: &["/system/fonts/NotoColorEmoji.ttf"],
        }
    }

    #[cfg(target_os = "windows")]
    {
        PlatformFontCandidates {
            latin: &[
                r"C:\Windows\Fonts\segoeui.ttf",
                r"C:\Windows\Fonts\segoeuib.ttf",
            ],
            cjk: &[
                r"C:\Windows\Fonts\msyh.ttc",
                r"C:\Windows\Fonts\msyhbd.ttc",
                r"C:\Windows\Fonts\YuGothM.ttc",
                r"C:\Windows\Fonts\meiryo.ttc",
            ],
            emoji: &[r"C:\Windows\Fonts\seguiemj.ttf"],
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "android", target_os = "windows")))]
    {
        PlatformFontCandidates {
            latin: &[],
            cjk: &[],
            emoji: &[],
        }
    }
}

fn default_sans_serif_family(
    lang: Language,
    has_latin: bool,
    has_cjk: bool,
) -> Option<&'static str> {
    #[cfg(target_os = "linux")]
    {
        let _ = (lang, has_cjk);
        has_latin.then_some("Noto Sans")
    }
    #[cfg(target_os = "android")]
    {
        let _ = (lang, has_cjk);
        has_latin.then_some("Roboto")
    }
    #[cfg(target_os = "windows")]
    {
        let _ = has_latin;
        has_cjk.then_some(match lang {
            Language::Ja => "Yu Gothic",
            _ => "Microsoft YaHei",
        })
    }
    #[cfg(not(any(target_os = "linux", target_os = "android", target_os = "windows")))]
    {
        let _ = (lang, has_latin, has_cjk);
        None
    }
}

/// Resolve fonts using priority:
/// 1. Explicit injected fonts (`config.custom_fonts`)
/// 2. Platform candidate paths (`platform_font_candidates`)
/// 3. Full system font scan (when `allow_system_scan` is true)
pub fn try_load_font_system(lang: Language, config: &FontConfig) -> Result<FontSystem, String> {
    let mut db = fontdb::Database::new();
    let mut has_custom = false;
    let mut has_latin = false;
    let mut has_cjk = false;

    for source in &config.custom_fonts {
        match source {
            FontSource::Bytes(bytes) => {
                if !bytes.is_empty() {
                    let before = db.len();
                    db.load_font_data(bytes.to_vec());
                    if db.len() > before {
                        has_custom = true;
                    }
                }
            }
            FontSource::File(path) => {
                if path.exists() && db.load_font_file(path).is_ok() {
                    has_custom = true;
                }
            }
        }
    }

    if config.use_platform_candidates {
        let candidates = platform_font_candidates();
        for path in candidates.latin {
            if std::path::Path::new(path).exists() && db.load_font_file(path).is_ok() {
                has_latin = true;
            }
        }
        for path in candidates.cjk {
            if std::path::Path::new(path).exists() && db.load_font_file(path).is_ok() {
                has_cjk = true;
            }
        }
        for path in candidates.emoji {
            if std::path::Path::new(path).exists() {
                let _ = db.load_font_file(path);
            }
        }
    }

    if config.allow_system_scan && (!has_latin || !has_cjk) {
        db.load_system_fonts();
    }

    if let Some(family) = config
        .sans_serif_family
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        db.set_sans_serif_family(family);
    } else if let Some(family) = default_sans_serif_family(lang, has_latin, has_cjk) {
        db.set_sans_serif_family(family);
    }

    if db.is_empty() && !has_custom {
        return Err(
            "no usable fonts found from custom sources, platform candidates, or system font scan"
                .to_string(),
        );
    }

    Ok(FontSystem::new_with_locale_and_db(
        lang.code().to_string(),
        db,
    ))
}

pub(super) fn load_essential_font_system(lang: Language) -> FontSystem {
    match try_load_font_system(lang, &font_config()) {
        Ok(fs) => fs,
        Err(err) => {
            eprintln!("[hakimi-pet] font loading warning: {err}");
            FontSystem::new_with_locale_and_db(lang.code().to_string(), fontdb::Database::new())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn try_load_font_system_errors_when_no_sources_enabled() {
        let cfg = FontConfig {
            custom_fonts: vec![FontSource::File(PathBuf::from(
                "/nonexistent/hakimi-missing-font.ttf",
            ))],
            sans_serif_family: None,
            use_platform_candidates: false,
            allow_system_scan: false,
        };
        let err =
            try_load_font_system(Language::En, &cfg).expect_err("expected missing font error");
        assert!(err.contains("no usable fonts"));
    }

    #[test]
    fn try_load_font_system_succeeds_with_default_config() {
        let res = try_load_font_system(Language::En, &FontConfig::default());
        assert!(res.is_ok(), "default font config failed: {:?}", res.err());
    }
}
