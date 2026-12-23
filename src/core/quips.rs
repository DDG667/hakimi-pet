use crate::core::config::AppConfig;
use crate::core::i18n::{pick_localized_quip, Language};
use crate::core::mood::Mood;
use crate::core::status::{HwStatus, TrackInfo};

pub fn pick_short_click_quip(
    hw: &HwStatus,
    cfg: &AppConfig,
    poke_streak: u32,
    daily_pokes: u32,
    media_playing: bool,
    track: Option<&TrackInfo>,
    avoid: Option<&str>,
) -> (Mood, String) {
    let lang: Language = cfg.resolved_language();
    if poke_streak < 3 && !media_playing && !cfg.custom_quips.is_empty() && fastrand::f64() < 0.25 {
        let idx = fastrand::usize(..cfg.custom_quips.len());
        let candidate = &cfg.custom_quips[idx];
        if avoid != Some(candidate.as_str()) {
            let moods = [Mood::Sparkle, Mood::Love, Mood::Wink, Mood::Coffee];
            let mood = moods[fastrand::usize(..moods.len())];
            return (mood, candidate.clone());
        }
    }
    if let Some(pack_quip) = crate::core::packs::active_pack().poke_override(
        lang,
        poke_streak,
        daily_pokes,
        media_playing,
        track,
        avoid,
    ) {
        return pack_quip;
    }
    pick_localized_quip(
        lang,
        hw,
        poke_streak,
        daily_pokes,
        media_playing,
        track,
        avoid,
    )
}
