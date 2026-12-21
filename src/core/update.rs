use crate::core::config::redact_url_secrets;
use serde_json::Value;
use std::io::Read;
use std::time::Duration;

const MAX_UPDATE_RESPONSE_BYTES: u64 = 256 * 1024;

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
    let l_tuple = parse_semver_tuple(latest);
    let c_tuple = parse_semver_tuple(current);
    match (l_tuple, c_tuple) {
        (Some(l), Some(c)) if l != c => l > c,
        (Some(_), Some(_)) => {
            let l_pre = is_prerelease(latest);
            let c_pre = is_prerelease(current);
            !l_pre && c_pre
        }
        _ => false,
    }
}

fn is_prerelease(raw: &str) -> bool {
    let core = raw.trim().split('+').next().unwrap_or("");
    core.contains('-')
}

pub fn check_latest_release() -> UpdateStatus {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout(Duration::from_secs(8))
        .redirects(0)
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
            return UpdateStatus::Error(redact_url_secrets(&t.to_string()));
        }
    };

    let mut bytes = Vec::new();
    if let Err(e) = resp
        .into_reader()
        .take(MAX_UPDATE_RESPONSE_BYTES + 1)
        .read_to_end(&mut bytes)
    {
        return UpdateStatus::Error(format!("read failed: {e}"));
    }
    if bytes.len() as u64 > MAX_UPDATE_RESPONSE_BYTES {
        return UpdateStatus::Error("response too large".to_string());
    }

    let body: Value = match serde_json::from_slice(&bytes) {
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
        .filter(|s| *s == APP_REPO_URL || s.starts_with("https://github.com/DDG667/hakimi-pet/"))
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
