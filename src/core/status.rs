#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HwStatus {
    pub gpu_temp: Option<i32>,
    pub cpu_temp: Option<i32>,
    pub ram_pct: Option<u8>,
    pub dgpu_asleep: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackInfo {
    pub title: String,
    pub artist: Option<String>,
}

impl TrackInfo {
    pub fn format_short(&self) -> String {
        let title = truncate_chars(&self.title, 24);
        match &self.artist {
            Some(a) if !a.trim().is_empty() => {
                format!("《{}》— {}", title, truncate_chars(a.trim(), 16))
            }
            _ => format!("《{}》", title),
        }
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}

#[cfg(test)]
mod tests {
    use super::TrackInfo;

    #[test]
    fn track_info_format_short_handles_artist_and_truncation() {
        let no_artist = TrackInfo {
            title: "Song".to_string(),
            artist: None,
        };
        assert_eq!(no_artist.format_short(), "《Song》");

        let blank_artist = TrackInfo {
            title: "Song".to_string(),
            artist: Some("   ".to_string()),
        };
        assert_eq!(blank_artist.format_short(), "《Song》");

        let with_artist = TrackInfo {
            title: "123456789012345678901234567890".to_string(),
            artist: Some("ABCDEFGHIJKLMNOPQR".to_string()),
        };
        assert_eq!(
            with_artist.format_short(),
            "《123456789012345678901234…》— ABCDEFGHIJKLMNOP…"
        );
    }
}
