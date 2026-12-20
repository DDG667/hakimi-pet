use serde_json::Value;
use std::time::Duration;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_AUTHOR: &str = "DDG667";
pub const APP_REPO_SHORT: &str = "DDG667/hakimi-pet";
pub const APP_REPO_URL: &str = "https://github.com/DDG667/hakimi-pet";
pub const APP_RELEASES_URL: &str = "https://github.com/DDG667/hakimi-pet/releases/latest";
const GITHUB_LATEST_API: &str = "https://api.github.com/repos/DDG667/hakimi-pet/releases/latest";

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate {
        latest: String,
    },
    Available {
        latest: String,
        url: String,
    },
    Error(String),
}

pub fn parse_semver_tuple(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let core = stripped.split(['-', '+']).next().unwrap_or(stripped).trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = match parts.next() {
        Some(p) => p.parse::<u64>().ok()?,
        None => 0,
    };
    Some((major, minor, patch))
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    match (parse_semver_tuple(latest), parse_semver_tuple(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

pub fn check_latest_release() -> UpdateStatus {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(8))
        .try_proxy_from_env(true)
        .build();

    let resp = agent
        .get(GITHUB_LATEST_API)
        .set(
            "User-Agent",
            concat!("hakimi-pet/", env!("CARGO_PKG_VERSION")),
        )
        .set("Accept", "application/vnd.github+json")
        .call();

    let resp = match resp {
        Ok(r) => r,
        Err(ureq::Error::Status(code, _)) => {
            return UpdateStatus::Error(format!("HTTP {code}"));
        }
        Err(ureq::Error::Transport(t)) => {
            return UpdateStatus::Error(format!("{t}"));
        }
    };

    let body: Value = match resp.into_json() {
        Ok(v) => v,
        Err(e) => return UpdateStatus::Error(format!("invalid JSON: {e}")),
    };

    let tag = body
        .get("tag_name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");
    if tag.is_empty() {
        return UpdateStatus::Error("missing tag_name".to_string());
    }
    let url = body
        .get("html_url")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(APP_RELEASES_URL)
        .to_string();

    if is_newer_version(tag, APP_VERSION) {
        UpdateStatus::Available {
            latest: tag.to_string(),
            url,
        }
    } else {
        UpdateStatus::UpToDate {
            latest: tag.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix_and_prerelease() {
        assert_eq!(parse_semver_tuple("v0.5.2"), Some((0, 5, 2)));
        assert_eq!(parse_semver_tuple("V1.2"), Some((1, 2, 0)));
        assert_eq!(parse_semver_tuple("0.5.3-rc.1+build"), Some((0, 5, 3)));
        assert_eq!(parse_semver_tuple("not-a-ver"), None);

        assert!(is_newer_version("v0.5.3", "0.5.2"));
        assert!(is_newer_version("v0.6.0", "0.5.9"));
        assert!(is_newer_version("1.0.0", "0.9.9"));
        assert!(!is_newer_version("v0.5.2", "0.5.2"));
        assert!(!is_newer_version("v0.5.0", "0.5.2"));
        assert!(!is_newer_version("bad", "0.5.2"));
    }
}
