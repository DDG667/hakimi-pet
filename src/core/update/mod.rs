mod apply;
mod archive;
mod sha256;

pub use apply::{
    cleanup_stale_update_artifacts, run_windows_update_helper, spawn_detached_restart, ReplaceMode,
};
pub use sha256::{parse_sha256sums, sha256_bytes};

use crate::core::config::{extract_url_host, redact_url_secrets};
use apply::{check_install_dir_writable, create_private_staging_dir, replace_binary_at};
use archive::{extract_binary_from_tar_gz, extract_binary_from_zip};
use serde_json::Value;
use std::fs;
use std::io::Read;
use std::time::Duration;

const MAX_UPDATE_RESPONSE_BYTES: u64 = 256 * 1024;
const MAX_CHECKSUM_BYTES: u64 = 64 * 1024;
const MAX_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_REDIRECT_HOPS: usize = 5;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_AUTHOR: &str = "DDG667";
pub const APP_REPO_SHORT: &str = "DDG667/hakimi-pet";
pub const APP_REPO_URL: &str = "https://github.com/DDG667/hakimi-pet";
pub const APP_RELEASES_URL: &str = "https://github.com/DDG667/hakimi-pet/releases/latest";
const GITHUB_LATEST_API: &str = "https://api.github.com/repos/DDG667/hakimi-pet/releases/latest";

const ALLOWED_UPDATE_HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "github-releases.githubusercontent.com",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UpdateStage {
    Downloading,
    Verifying,
    Installing,
}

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
    Updating {
        latest: String,
        stage: UpdateStage,
    },
    Restarting {
        latest: String,
    },
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub html_url: String,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub checksum_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateOutcome {
    AlreadyUpToDate { latest: String },
    UpdatedAndRestarting { latest: String, mode: ReplaceMode },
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

/// Strictly validates that a download/redirect URL uses HTTPS, has no embedded userinfo,
/// and targets an exact allowlisted GitHub release host.
pub fn validate_github_release_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.to_ascii_lowercase().starts_with("https://") {
        return Err(format!(
            "refused non-HTTPS update URL: {}",
            redact_url_secrets(trimmed)
        ));
    }
    let Some(host) = extract_url_host(trimmed) else {
        return Err(format!(
            "invalid update URL (bad host or embedded credentials): {}",
            redact_url_secrets(trimmed)
        ));
    };
    if !ALLOWED_UPDATE_HOSTS.contains(&host.as_str()) {
        return Err(format!("refused untrusted update host: {host}"));
    }
    Ok(())
}

pub fn expected_release_asset(os: &str, arch: &str) -> Option<(&'static str, &'static str)> {
    match (os, arch) {
        ("linux", "x86_64") => Some(("hakimi-pet-linux-x86_64.tar.gz", "hakimi-pet")),
        ("windows", "x86_64") => Some(("hakimi-pet-windows-x86_64.zip", "hakimi-pet.exe")),
        _ => None,
    }
}

fn resolve_redirect_url(base: &str, location: &str) -> Result<String, String> {
    let loc = location.trim();
    if loc.starts_with("https://") || loc.starts_with("http://") {
        return Ok(loc.to_string());
    }
    if loc.starts_with('/') {
        let host = extract_url_host(base).ok_or_else(|| "invalid base URL".to_string())?;
        return Ok(format!("https://{host}{loc}"));
    }
    Err("refused relative redirect URL without leading '/'".to_string())
}

fn fetch_github_bytes(
    start_url: &str,
    accept: Option<&str>,
    max_bytes: u64,
    read_timeout: Duration,
) -> Result<Vec<u8>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(6))
        .timeout(read_timeout)
        .redirects(0)
        .try_proxy_from_env(true)
        .build();

    let mut current_url = start_url.to_string();
    for hop in 0..=MAX_REDIRECT_HOPS {
        validate_github_release_url(&current_url)?;
        let mut req = agent.get(&current_url).set(
            "User-Agent",
            concat!("hakimi-pet/", env!("CARGO_PKG_VERSION")),
        );
        if let Some(a) = accept {
            req = req.set("Accept", a);
        }
        let resp = match req.call() {
            Ok(r) => r,
            Err(ureq::Error::Status(403 | 429, _)) => {
                return Err("GitHub rate limit reached (HTTP 403/429); try again later".to_string());
            }
            Err(ureq::Error::Status(code, _)) => {
                return Err(format!("HTTP {code}"));
            }
            Err(ureq::Error::Transport(t)) => {
                return Err(redact_url_secrets(&t.to_string()));
            }
        };

        let status = resp.status();
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            if hop >= MAX_REDIRECT_HOPS {
                return Err("too many redirects while downloading update".to_string());
            }
            let Some(loc) = resp.header("Location") else {
                return Err(format!("redirect HTTP {status} missing Location header"));
            };
            let next = resolve_redirect_url(&current_url, loc)?;
            validate_github_release_url(&next)?;
            current_url = next;
            continue;
        }

        let mut bytes = Vec::new();
        resp.into_reader()
            .take(max_bytes + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("read failed: {e}"))?;
        if bytes.len() as u64 > max_bytes {
            return Err("update response exceeded size limit".to_string());
        }
        return Ok(bytes);
    }
    Err("too many redirects while downloading update".to_string())
}

pub fn parse_release_json(bytes: &[u8], os: &str, arch: &str) -> Result<ReleaseInfo, String> {
    let body: Value = serde_json::from_slice(bytes).map_err(|e| format!("invalid JSON: {e}"))?;
    let tag_name = body
        .get("tag_name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    if tag_name.is_empty() {
        return Err("missing tag_name".to_string());
    }
    let html_url = body
        .get("html_url")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| *s == APP_REPO_URL || s.starts_with("https://github.com/DDG667/hakimi-pet/"))
        .unwrap_or(APP_RELEASES_URL)
        .to_string();

    let expected = expected_release_asset(os, arch).map(|(a, _)| a);
    let mut asset_name = None;
    let mut asset_url = None;
    let mut sha_all_url = None;
    let mut sha_single_url = None;

    if let Some(assets) = body.get("assets").and_then(|v| v.as_array()) {
        for asset in assets {
            let Some(name) = asset.get("name").and_then(|v| v.as_str()).map(str::trim) else {
                continue;
            };
            let Some(url) = asset
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .map(str::trim)
            else {
                continue;
            };
            if let Some(target_asset) = expected {
                if name == target_asset {
                    asset_name = Some(name.to_string());
                    asset_url = Some(url.to_string());
                } else if name == "SHA256SUMS" {
                    sha_all_url = Some(url.to_string());
                } else if name == format!("{target_asset}.sha256") {
                    sha_single_url = Some(url.to_string());
                }
            }
        }
    }

    Ok(ReleaseInfo {
        tag_name,
        html_url,
        asset_name,
        asset_url,
        checksum_url: sha_all_url.or(sha_single_url),
    })
}

pub fn fetch_latest_release_info() -> Result<ReleaseInfo, String> {
    let bytes = fetch_github_bytes(
        GITHUB_LATEST_API,
        Some("application/vnd.github+json"),
        MAX_UPDATE_RESPONSE_BYTES,
        Duration::from_secs(10),
    )?;
    parse_release_json(&bytes, std::env::consts::OS, std::env::consts::ARCH)
}

pub fn check_latest_release() -> UpdateStatus {
    match fetch_latest_release_info() {
        Ok(info) => {
            if is_newer_version(&info.tag_name, APP_VERSION) {
                UpdateStatus::Available {
                    latest: info.tag_name,
                    url: info.html_url,
                }
            } else {
                UpdateStatus::UpToDate {
                    latest: info.tag_name,
                }
            }
        }
        Err(e) => UpdateStatus::Error(e),
    }
}

/// Download, SHA-256 verify, safely extract, atomically replace, and trigger restart.
pub fn perform_self_update<F>(
    mut on_stage: F,
    launched_from_daemon: bool,
) -> Result<UpdateOutcome, String>
where
    F: FnMut(UpdateStatus),
{
    let info = fetch_latest_release_info()?;
    if !is_newer_version(&info.tag_name, APP_VERSION) {
        return Ok(UpdateOutcome::AlreadyUpToDate {
            latest: info.tag_name,
        });
    }
    let Some((expected_asset, expected_bin)) =
        expected_release_asset(std::env::consts::OS, std::env::consts::ARCH)
    else {
        return Err(format!(
            "auto-update is not supported for {}-{} (download manually at {})",
            std::env::consts::OS,
            std::env::consts::ARCH,
            info.html_url
        ));
    };
    let asset_url = info.asset_url.ok_or_else(|| {
        format!(
            "release {} is missing asset {expected_asset} (download manually at {})",
            info.tag_name, info.html_url
        )
    })?;
    let checksum_url = info.checksum_url.ok_or_else(|| {
        format!(
            "release {} is missing SHA256SUMS checksum file; refusing unverified update",
            info.tag_name
        )
    })?;
    validate_github_release_url(&asset_url)?;
    validate_github_release_url(&checksum_url)?;

    let target_exe = std::env::current_exe()
        .and_then(fs::canonicalize)
        .map_err(|e| format!("cannot locate current executable: {e}"))?;
    check_install_dir_writable(&target_exe)?;

    on_stage(UpdateStatus::Updating {
        latest: info.tag_name.clone(),
        stage: UpdateStage::Downloading,
    });
    let checksum_bytes = fetch_github_bytes(
        &checksum_url,
        None,
        MAX_CHECKSUM_BYTES,
        Duration::from_secs(15),
    )?;
    let checksum_text = String::from_utf8(checksum_bytes)
        .map_err(|_| "checksum file is not valid UTF-8".to_string())?;
    let expected_hash = parse_sha256sums(&checksum_text, expected_asset)?;

    let archive_bytes = fetch_github_bytes(
        &asset_url,
        None,
        MAX_ARCHIVE_BYTES,
        Duration::from_secs(120),
    )?;

    on_stage(UpdateStatus::Updating {
        latest: info.tag_name.clone(),
        stage: UpdateStage::Verifying,
    });
    let actual_hash = sha256_bytes(&archive_bytes);
    if actual_hash != expected_hash {
        return Err(format!(
            "SHA-256 verification failed for {expected_asset} (expected {expected_hash}, got {actual_hash})"
        ));
    }

    on_stage(UpdateStatus::Updating {
        latest: info.tag_name.clone(),
        stage: UpdateStage::Installing,
    });
    let staging_dir = create_private_staging_dir("hakimi-pet-update")?;
    let extract_res = if expected_asset.ends_with(".tar.gz") {
        extract_binary_from_tar_gz(&archive_bytes, expected_bin, &staging_dir)
    } else if expected_asset.ends_with(".zip") {
        extract_binary_from_zip(&archive_bytes, expected_bin, &staging_dir)
    } else {
        Err(format!("unsupported archive format: {expected_asset}"))
    };
    let staged_bin = match extract_res {
        Ok(p) => p,
        Err(e) => {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(e);
        }
    };

    let replace_res = replace_binary_at(&target_exe, &staged_bin, launched_from_daemon);
    let _ = fs::remove_dir_all(&staging_dir);
    let mode = replace_res?;

    if launched_from_daemon && mode == ReplaceMode::Immediate {
        on_stage(UpdateStatus::Restarting {
            latest: info.tag_name.clone(),
        });
        spawn_detached_restart(&target_exe)?;
    }

    Ok(UpdateOutcome::UpdatedAndRestarting {
        latest: info.tag_name,
        mode,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use archive::{
        extract_binary_from_tar_gz, extract_binary_from_zip, validate_archive_entry_path,
    };
    use flate2::write::{DeflateEncoder, GzEncoder};
    use flate2::{Compression, Crc};
    use std::io::Write;

    #[test]
    fn semver_comparison_handles_v_prefix_and_prerelease() {
        assert_eq!(parse_semver_tuple("v0.5.2"), Some((0, 5, 2)));
        assert_eq!(parse_semver_tuple("V1.2"), Some((1, 2, 0)));
        assert_eq!(parse_semver_tuple("0.5.3-rc.1+build"), Some((0, 5, 3)));
        assert_eq!(parse_semver_tuple("not-a-ver"), None);

        assert!(is_newer_version("v0.5.3", "0.5.2"));
        assert!(is_newer_version("v0.5.10", "0.5.9"));
        assert!(is_newer_version("v0.6.0", "0.5.9"));
        assert!(is_newer_version("1.0.0", "0.9.9"));
        assert!(!is_newer_version("v0.5.2", "0.5.2"));
        assert!(!is_newer_version("v0.5.0", "0.5.2"));
        assert!(!is_newer_version("bad", "0.5.2"));
    }

    #[test]
    fn github_url_whitelist_and_redirect_validation() {
        assert!(validate_github_release_url(GITHUB_LATEST_API).is_ok());
        assert!(validate_github_release_url(
            "https://github.com/DDG667/hakimi-pet/releases/download/v0.5.10/SHA256SUMS"
        )
        .is_ok());
        assert!(validate_github_release_url(
            "https://objects.githubusercontent.com/github-production-release-asset/123"
        )
        .is_ok());
        assert!(
            validate_github_release_url("https://release-assets.githubusercontent.com/asset")
                .is_ok()
        );

        // Reject http, userinfo, and spoofed domains
        assert!(validate_github_release_url("http://github.com/DDG667/hakimi-pet").is_err());
        assert!(validate_github_release_url("https://user:pass@github.com/a").is_err());
        assert!(validate_github_release_url("https://github.com.evil.com/a").is_err());
        assert!(
            validate_github_release_url("https://evil-objects.githubusercontent.com/a").is_err()
        );
    }

    #[test]
    fn sha256_vectors_and_checksum_parsing() {
        assert_eq!(
            sha256_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let h_ok = sha256_bytes(b"hakimi-binary");
        let sums = format!("{h_ok}  ./hakimi-pet-linux-x86_64.tar.gz\n");
        assert_eq!(
            parse_sha256sums(&sums, "hakimi-pet-linux-x86_64.tar.gz").unwrap(),
            h_ok
        );
        let sums_bin = format!("{h_ok} *hakimi-pet-windows-x86_64.zip\n");
        assert_eq!(
            parse_sha256sums(&sums_bin, "hakimi-pet-windows-x86_64.zip").unwrap(),
            h_ok
        );
        assert!(parse_sha256sums(&sums, "missing.tar.gz").is_err());
        assert!(parse_sha256sums(
            "not-a-hash  hakimi-pet-linux-x86_64.tar.gz",
            "hakimi-pet-linux-x86_64.tar.gz"
        )
        .is_err());
        // Tampered payload hash mismatch
        let mut tampered = b"hakimi-binary".to_vec();
        tampered[0] ^= 1;
        assert_ne!(sha256_bytes(&tampered), h_ok);
    }

    fn build_tar_gz(entries: &[(&str, u8, &[u8])]) -> Vec<u8> {
        let mut tar = Vec::new();
        for &(name, typeflag, data) in entries {
            let mut hdr = [0u8; 512];
            hdr[..name.len()].copy_from_slice(name.as_bytes());
            hdr[100..108].copy_from_slice(b"0000755\0");
            hdr[124..136].copy_from_slice(format!("{:011o}\0", data.len()).as_bytes());
            hdr[148..156].fill(b' ');
            hdr[156] = typeflag;
            hdr[257..263].copy_from_slice(b"ustar\0");
            let sum: u32 = hdr.iter().map(|&b| b as u32).sum();
            hdr[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
            tar.extend_from_slice(&hdr);
            tar.extend_from_slice(data);
            let pad = (512 - (data.len() % 512)) % 512;
            tar.resize(tar.len() + pad, 0);
        }
        tar.resize(tar.len() + 1024, 0);
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&tar).unwrap();
        enc.finish().unwrap()
    }

    fn build_zip(name: &str, data: &[u8], deflate: bool, bad_crc: bool, ext_attr: u32) -> Vec<u8> {
        let mut crc = Crc::new();
        crc.update(data);
        let crc_val = if bad_crc { !crc.sum() } else { crc.sum() };
        let (method, comp) = if deflate {
            let mut e = DeflateEncoder::new(Vec::new(), Compression::default());
            e.write_all(data).unwrap();
            (8u16, e.finish().unwrap())
        } else {
            (0u16, data.to_vec())
        };
        let nb = name.as_bytes();
        let mut out = Vec::new();
        // Local file header
        out.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&crc_val.to_le_bytes());
        out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(nb);
        out.extend_from_slice(&comp);

        let cd_off = out.len() as u32;
        out.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
        out.extend_from_slice(&((3u16 << 8) | 20u16).to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&crc_val.to_le_bytes());
        out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&ext_attr.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(nb);
        let cd_size = (out.len() as u32) - cd_off;

        out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn archive_extraction_and_traversal_symlink_crc_guards() {
        assert!(validate_archive_entry_path("../evil").is_err());
        assert!(validate_archive_entry_path("/etc/passwd").is_err());
        assert!(validate_archive_entry_path("a/../../b").is_err());
        assert!(validate_archive_entry_path("C:\\evil.exe").is_err());
        assert!(validate_archive_entry_path("./hakimi-pet").is_ok());

        let tmp = create_private_staging_dir("hakimi-arch-test").unwrap();

        let good_tgz = build_tar_gz(&[("./hakimi-pet", b'0', b"ELF_FAKE_BIN")]);
        let bin = extract_binary_from_tar_gz(&good_tgz, "hakimi-pet", &tmp).unwrap();
        assert_eq!(fs::read(&bin).unwrap(), b"ELF_FAKE_BIN");
        let _ = fs::remove_file(&bin);

        let evil_tgz = build_tar_gz(&[("../evil", b'0', b"bad")]);
        assert!(extract_binary_from_tar_gz(&evil_tgz, "hakimi-pet", &tmp).is_err());
        let sym_tgz = build_tar_gz(&[("hakimi-pet", b'2', b"")]);
        assert!(extract_binary_from_tar_gz(&sym_tgz, "hakimi-pet", &tmp).is_err());

        let good_zip = build_zip("hakimi-pet.exe", b"MZ_FAKE_EXE", true, false, 0);
        let zbin = extract_binary_from_zip(&good_zip, "hakimi-pet.exe", &tmp).unwrap();
        assert_eq!(fs::read(&zbin).unwrap(), b"MZ_FAKE_EXE");
        let _ = fs::remove_file(&zbin);

        let bad_crc_zip = build_zip("hakimi-pet.exe", b"MZ_FAKE_EXE", true, true, 0);
        assert!(extract_binary_from_zip(&bad_crc_zip, "hakimi-pet.exe", &tmp).is_err());
        let sym_zip = build_zip("hakimi-pet.exe", b"x", false, false, 0o120777u32 << 16);
        assert!(extract_binary_from_zip(&sym_zip, "hakimi-pet.exe", &tmp).is_err());
        let trav_zip = build_zip("../evil.exe", b"x", false, false, 0);
        assert!(extract_binary_from_zip(&trav_zip, "hakimi-pet.exe", &tmp).is_err());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn replace_binary_preserves_original_on_error() {
        let tmp = create_private_staging_dir("hakimi-replace-test").unwrap();
        let target = tmp.join("hakimi-pet");
        let staged = tmp.join("staged-new");
        fs::write(&target, b"old-binary").unwrap();
        fs::write(&staged, b"new-binary").unwrap();

        let mode = replace_binary_at(&target, &staged, false).unwrap();
        assert_eq!(mode, ReplaceMode::Immediate);
        assert_eq!(fs::read(&target).unwrap(), b"new-binary");

        // Failure case: missing staged file leaves target intact
        assert!(replace_binary_at(&target, &tmp.join("missing"), false).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"new-binary");

        let _ = fs::remove_dir_all(&tmp);
    }
}
