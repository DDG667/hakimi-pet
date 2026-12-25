use super::manifest::{PackManifest, PackQuips, CURRENT_PACK_SCHEMA_VERSION, DEFAULT_PACK_ID};
use crate::core::mood::{Mood, ALL_MOODS};
use image::{ImageFormat, ImageReader, Limits};
use std::collections::HashSet;
use std::fs;
use std::io::{self, Cursor, Read};
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;

pub const MAX_PACK_TOML_BYTES: u64 = 64 * 1024;
pub const MAX_PERSONA_BYTES: u64 = 32 * 1024;
pub const MAX_QUIPS_BYTES: u64 = 256 * 1024;
pub const MAX_PACK_PNG_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_PACK_PNG_DIM: u32 = 1024;
pub const MAX_QUIP_TEXT_CHARS: usize = 240;

const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

const RESERVED_PACK_IDS: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

#[derive(Debug, Clone)]
pub struct PackValidationReport {
    pub manifest: PackManifest,
    pub warnings: Vec<String>,
    pub custom_sprite_moods: usize,
}

/// Validates a pack ID strictly against `[a-z0-9_-]{1,48}` and rejects reserved device names.
pub fn validate_pack_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id.len() > 48 {
        return Err(format!(
            "invalid pack id {id:?}: length must be between 1 and 48 characters"
        ));
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    {
        return Err(format!(
            "invalid pack id {id:?}: only lowercase ASCII letters, digits, '_' and '-' are allowed"
        ));
    }
    if RESERVED_PACK_IDS.contains(&id) {
        return Err(format!("invalid pack id {id:?}: reserved system name"));
    }
    Ok(())
}

/// Validates a relative path declared inside `pack.toml`, blocking absolute paths, backslashes,
/// drive prefixes, control characters, and `..` traversal components.
pub fn validate_relative_subpath(raw: &str) -> Result<PathBuf, String> {
    if raw.is_empty() {
        return Err("pack subpath cannot be empty".to_string());
    }
    if raw.contains('\0') || raw.chars().any(|c| c.is_control()) {
        return Err(format!("pack subpath contains control chars: {raw:?}"));
    }
    if raw.contains('\\') || raw.starts_with('/') {
        return Err(format!(
            "pack subpath must be relative with forward slashes: {raw:?}"
        ));
    }
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(format!(
            "pack subpath must not contain drive prefix: {raw:?}"
        ));
    }
    let path = Path::new(raw);
    if path.is_absolute() {
        return Err(format!("pack subpath must be relative: {raw:?}"));
    }
    let mut clean = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::Normal(seg) => clean.push(seg),
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("path traversal forbidden in pack subpath: {raw:?}"));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(format!("pack subpath resolves to empty path: {raw:?}"));
    }
    Ok(clean)
}

fn reject_symlink(path: &Path) -> Result<Option<fs::Metadata>, String> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(format!(
                    "symlinks are forbidden in packs: {}",
                    path.display()
                ));
            }
            Ok(Some(meta))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("failed to stat {}: {e}", path.display())),
    }
}

/// Resolves `rel` safely inside `pack_root_canon`, rejecting any symlink along the path and
/// ensuring the canonical target remains strictly inside `pack_root_canon`.
pub fn resolve_safe_pack_entry(
    pack_root_canon: &Path,
    rel: &Path,
) -> Result<Option<PathBuf>, String> {
    let mut cur = pack_root_canon.to_path_buf();
    for comp in rel.components() {
        match comp {
            Component::CurDir => continue,
            Component::Normal(seg) => cur.push(seg),
            _ => {
                return Err(format!(
                    "unsafe path component in pack entry: {}",
                    rel.display()
                ));
            }
        }
        if reject_symlink(&cur)?.is_none() {
            return Ok(None);
        }
    }
    let canon = fs::canonicalize(&cur)
        .map_err(|e| format!("failed to canonicalize {}: {e}", cur.display()))?;
    if !canon.starts_with(pack_root_canon) || canon == pack_root_canon {
        return Err(format!(
            "pack entry escapes pack root directory: {}",
            rel.display()
        ));
    }
    Ok(Some(canon))
}

pub(crate) fn read_regular_file_bounded(path: &Path, max_bytes: u64) -> Result<Vec<u8>, String> {
    let meta = reject_symlink(path)?
        .ok_or_else(|| format!("missing required file: {}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("expected regular file: {}", path.display()));
    }
    if meta.len() > max_bytes {
        return Err(format!(
            "file {} exceeds size limit ({} > {} bytes)",
            path.display(),
            meta.len(),
            max_bytes
        ));
    }
    let mut opts = fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let mut file = opts
        .open(path)
        .map_err(|e| format!("failed to open {}: {e}", path.display()))?;
    let opened_meta = file
        .metadata()
        .map_err(|e| format!("failed to stat {}: {e}", path.display()))?;
    if !opened_meta.is_file() {
        return Err(format!("expected regular file: {}", path.display()));
    }
    if opened_meta.len() > max_bytes {
        return Err(format!(
            "file {} exceeds size limit ({} > {} bytes)",
            path.display(),
            opened_meta.len(),
            max_bytes
        ));
    }
    let mut buf = Vec::new();
    file.by_ref()
        .take(max_bytes + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    if buf.len() as u64 > max_bytes {
        return Err(format!(
            "file {} exceeds size limit ({} bytes)",
            path.display(),
            max_bytes
        ));
    }
    Ok(buf)
}

fn read_utf8_file_bounded(path: &Path, max_bytes: u64) -> Result<String, String> {
    let bytes = read_regular_file_bounded(path, max_bytes)?;
    String::from_utf8(bytes).map_err(|_| format!("file is not valid UTF-8: {}", path.display()))
}

fn validate_png_file_inner(
    pack_root_canon: &Path,
    path: &Path,
    full_decode: bool,
) -> Result<(u32, u32), String> {
    let _ = reject_symlink(path)?.ok_or_else(|| format!("missing PNG file: {}", path.display()))?;
    let canon = fs::canonicalize(path)
        .map_err(|e| format!("failed to canonicalize {}: {e}", path.display()))?;
    if !canon.starts_with(pack_root_canon) {
        return Err(format!(
            "PNG escapes pack root directory: {}",
            path.display()
        ));
    }
    let bytes = read_regular_file_bounded(&canon, MAX_PACK_PNG_BYTES)?;
    if bytes.len() < 24 || &bytes[..8] != PNG_MAGIC {
        return Err(format!(
            "invalid PNG header magic in {}",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("sprite")
        ));
    }
    let mut reader = ImageReader::with_format(Cursor::new(&bytes), ImageFormat::Png);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_PACK_PNG_DIM);
    limits.max_image_height = Some(MAX_PACK_PNG_DIM);
    limits.max_alloc = Some(16 * 1024 * 1024);
    reader.limits(limits);
    let dims = if full_decode {
        let img = reader
            .decode()
            .map_err(|e| format!("failed to decode PNG {}: {e}", path.display()))?;
        (img.width(), img.height())
    } else {
        reader
            .into_dimensions()
            .map_err(|e| format!("invalid or oversized PNG {}: {e}", path.display()))?
    };
    if dims.0 == 0 || dims.1 == 0 || dims.0 > MAX_PACK_PNG_DIM || dims.1 > MAX_PACK_PNG_DIM {
        return Err(format!(
            "PNG {} dimensions {}x{} exceed limit {}x{}",
            path.display(),
            dims.0,
            dims.1,
            MAX_PACK_PNG_DIM,
            MAX_PACK_PNG_DIM
        ));
    }
    Ok(dims)
}

/// Validates a PNG file inside `pack_root_canon`: no symlink, bounded file size (`<= 2 MiB`),
/// valid PNG magic header, and safe decode with pixel dimensions within `1..=1024`.
pub fn validate_png_file(pack_root_canon: &Path, path: &Path) -> Result<(u32, u32), String> {
    validate_png_file_inner(pack_root_canon, path, true)
}

/// Opens a validated external sprite file strictly within size and dimension limits.
pub(crate) fn decode_external_png(path: &Path) -> Option<image::RgbaImage> {
    let bytes = read_regular_file_bounded(path, MAX_PACK_PNG_BYTES).ok()?;
    if bytes.len() < 24 || &bytes[..8] != PNG_MAGIC {
        return None;
    }
    let mut reader = ImageReader::with_format(Cursor::new(&bytes), ImageFormat::Png);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_PACK_PNG_DIM);
    limits.max_image_height = Some(MAX_PACK_PNG_DIM);
    limits.max_alloc = Some(16 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().ok().map(|i| i.to_rgba8())
}

/// Parses a recognized sprite filename (`<mood>.png` or `<mood>_2.png`..`<mood>_8.png`).
pub fn parse_sprite_filename(file_name: &str) -> Option<(Mood, u8)> {
    let stem = file_name.strip_suffix(".png")?;
    if let Ok(mood) = Mood::from_str(stem) {
        return Some((mood, 1));
    }
    let (base, idx_str) = stem.rsplit_once('_')?;
    let mood = Mood::from_str(base).ok()?;
    let idx = idx_str.parse::<u8>().ok()?;
    if (2..=8).contains(&idx) {
        return Some((mood, idx));
    }
    None
}

fn validate_quip_text(label: &str, text: &str, errors: &mut Vec<String>) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        errors.push(format!("quip entry '{label}' cannot be empty"));
    } else if trimmed.chars().count() > MAX_QUIP_TEXT_CHARS {
        errors.push(format!(
            "quip entry '{label}' exceeds {MAX_QUIP_TEXT_CHARS} characters"
        ));
    }
}

pub(crate) fn validate_quips_toml(raw: &str, errors: &mut Vec<String>) -> Option<PackQuips> {
    let parsed: PackQuips = match toml::from_str(raw) {
        Ok(q) => q,
        Err(e) => {
            errors.push(format!("invalid quips.toml: {e}"));
            return None;
        }
    };
    for (section, table) in parsed.iter_sections() {
        if let Some(w) = table.welcome.as_deref() {
            validate_quip_text(&format!("{section}.welcome"), w, errors);
        }
        if let Some(w) = table.wake.as_deref() {
            validate_quip_text(&format!("{section}.wake"), w, errors);
        }
        if let Some(p) = table.pomo_done.as_deref() {
            validate_quip_text(&format!("{section}.pomo_done"), p, errors);
        }
        for (i, line) in table.late_night.iter().enumerate() {
            validate_quip_text(&format!("{section}.late_night[{i}]"), line, errors);
        }
        for line in table.iter_all_lines() {
            if Mood::from_str(&line.mood).is_err() {
                errors.push(format!(
                    "invalid mood {:?} in quips.toml section '{section}'",
                    line.mood
                ));
            }
            validate_quip_text(&format!("{section}.{}", line.mood), &line.text, errors);
        }
    }
    Some(parsed)
}

pub(crate) fn validate_pack_dir_for_discovery(
    dir: &Path,
) -> Result<PackValidationReport, Vec<String>> {
    validate_pack_dir_inner(dir, false)
}

/// Validates an external character pack directory and returns either a detailed validation report
/// or a non-empty list of human/Agent-readable error messages.
pub fn validate_pack_dir(dir: &Path) -> Result<PackValidationReport, Vec<String>> {
    validate_pack_dir_inner(dir, true)
}

fn validate_pack_dir_inner(
    dir: &Path,
    full_png_decode: bool,
) -> Result<PackValidationReport, Vec<String>> {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    match reject_symlink(dir) {
        Ok(Some(meta)) if meta.is_dir() => {}
        Ok(Some(_)) => {
            return Err(vec![format!(
                "pack path is not a directory: {}",
                dir.display()
            )]);
        }
        Ok(None) => {
            return Err(vec![format!(
                "pack directory does not exist: {}",
                dir.display()
            )]);
        }
        Err(e) => return Err(vec![e]),
    }

    let root_canon = match fs::canonicalize(dir) {
        Ok(p) => p,
        Err(e) => return Err(vec![format!("failed to canonicalize pack dir: {e}")]),
    };

    let manifest_path = match resolve_safe_pack_entry(&root_canon, Path::new("pack.toml")) {
        Ok(Some(p)) => p,
        Ok(None) => {
            return Err(vec!["missing pack.toml in pack root directory".to_string()]);
        }
        Err(e) => return Err(vec![e]),
    };
    let manifest_raw = match read_utf8_file_bounded(&manifest_path, MAX_PACK_TOML_BYTES) {
        Ok(s) => s,
        Err(e) => return Err(vec![e]),
    };
    let manifest: PackManifest = match toml::from_str(&manifest_raw) {
        Ok(m) => m,
        Err(e) => return Err(vec![format!("invalid pack.toml: {e}")]),
    };

    if manifest.schema_version != CURRENT_PACK_SCHEMA_VERSION {
        errors.push(format!(
            "unsupported schema_version {} (expected {CURRENT_PACK_SCHEMA_VERSION})",
            manifest.schema_version
        ));
    }
    if let Err(e) = validate_pack_id(&manifest.id) {
        errors.push(e);
    } else if manifest.id == DEFAULT_PACK_ID {
        errors.push(
            "external packs cannot use reserved default id \"hakimi\"; pick a unique id"
                .to_string(),
        );
    }
    if manifest.name.trim().is_empty() {
        errors.push("pack.toml field 'name' cannot be empty".to_string());
    }
    if let Some(size) = manifest.recommended_size {
        if !(64..=MAX_PACK_PNG_DIM).contains(&size) {
            errors.push(format!(
                "pack.toml field 'recommended_size' ({size}) must be between 64 and {MAX_PACK_PNG_DIM}"
            ));
        }
    }

    if let Some(persona_rel_raw) = manifest.persona.as_deref() {
        match validate_relative_subpath(persona_rel_raw)
            .and_then(|rel| resolve_safe_pack_entry(&root_canon, &rel))
        {
            Ok(Some(p)) => match read_utf8_file_bounded(&p, MAX_PERSONA_BYTES) {
                Ok(text) if text.trim().is_empty() => {
                    errors.push(format!("persona file '{persona_rel_raw}' is empty"));
                }
                Ok(_) => {}
                Err(e) => errors.push(e),
            },
            Ok(None) => errors.push(format!(
                "declared persona file not found: {persona_rel_raw}"
            )),
            Err(e) => errors.push(e),
        }
    } else {
        warnings.push("persona not specified; falling back to built-in hakimi persona".to_string());
    }

    if let Some(quips_rel_raw) = manifest.quips.as_deref() {
        match validate_relative_subpath(quips_rel_raw)
            .and_then(|rel| resolve_safe_pack_entry(&root_canon, &rel))
        {
            Ok(Some(p)) => match read_utf8_file_bounded(&p, MAX_QUIPS_BYTES) {
                Ok(text) => {
                    let _ = validate_quips_toml(&text, &mut errors);
                }
                Err(e) => errors.push(e),
            },
            Ok(None) => errors.push(format!("declared quips file not found: {quips_rel_raw}")),
            Err(e) => errors.push(e),
        }
    } else {
        warnings.push("quips not specified; falling back to built-in hakimi quips".to_string());
    }

    let mut present_moods = HashSet::new();
    if let Some(sprites_rel_raw) = manifest.sprites_dir.as_deref() {
        match validate_relative_subpath(sprites_rel_raw)
            .and_then(|rel| resolve_safe_pack_entry(&root_canon, &rel))
        {
            Ok(None) => {
                warnings.push(format!(
                    "sprites_dir '{sprites_rel_raw}' is missing; all sprites fall back to built-in hakimi"
                ));
            }
            Ok(Some(sdir)) => match reject_symlink(&sdir) {
                Ok(Some(meta)) if meta.is_dir() => match fs::read_dir(&sdir) {
                    Ok(entries) => {
                        for entry in entries {
                            let entry = match entry {
                                Ok(e) => e,
                                Err(e) => {
                                    errors.push(format!("failed to read sprites_dir entry: {e}"));
                                    continue;
                                }
                            };
                            let ep = entry.path();
                            if let Err(e) = reject_symlink(&ep) {
                                errors.push(e);
                                continue;
                            }
                            let name_os = entry.file_name();
                            let Some(name) = name_os.to_str() else {
                                continue;
                            };
                            if let Some((mood, _variant_idx)) = parse_sprite_filename(name) {
                                match validate_png_file_inner(&root_canon, &ep, full_png_decode) {
                                    Ok(_) => {
                                        present_moods.insert(mood);
                                    }
                                    Err(e) => errors.push(e),
                                }
                            } else if name.to_ascii_lowercase().ends_with(".png") {
                                warnings.push(format!(
                                    "ignoring unrecognized PNG filename in sprites_dir: {name}"
                                ));
                            }
                        }
                    }
                    Err(e) => errors.push(format!("failed to read sprites_dir: {e}")),
                },
                Ok(_) => {
                    errors.push(format!(
                        "declared sprites_dir '{sprites_rel_raw}' is not a directory"
                    ));
                }
                Err(e) => errors.push(e),
            },
            Err(e) => errors.push(e),
        }
    } else {
        warnings.push(
            "sprites_dir not specified; all sprites fall back to built-in hakimi".to_string(),
        );
    }

    if !present_moods.is_empty() && present_moods.len() < ALL_MOODS.len() {
        let missing: Vec<&'static str> = ALL_MOODS
            .iter()
            .filter(|m| !present_moods.contains(m))
            .map(|m| m.as_str())
            .collect();
        warnings.push(format!(
            "missing {} sprite mood(s) (falling back to built-in hakimi): {}",
            missing.len(),
            missing.join(", ")
        ));
    }

    if errors.is_empty() {
        Ok(PackValidationReport {
            manifest,
            warnings,
            custom_sprite_moods: present_moods.len(),
        })
    } else {
        Err(errors)
    }
}

/// Helper used by loader after validation succeeds.
pub(crate) fn read_pack_text_if_present(
    root_canon: &Path,
    rel_raw: &str,
    max_bytes: u64,
) -> Result<Option<String>, String> {
    let rel = validate_relative_subpath(rel_raw)?;
    let Some(path) = resolve_safe_pack_entry(root_canon, &rel)? else {
        return Ok(None);
    };
    read_utf8_file_bounded(&path, max_bytes).map(Some)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    #[test]
    fn read_regular_file_bounded_rejects_fifo_without_blocking() {
        let dir = std::env::temp_dir().join(format!(
            "hakimi-fifo-test-{}-{:08x}",
            std::process::id(),
            fastrand::u32(..)
        ));
        fs::create_dir_all(&dir).unwrap();
        let fifo = dir.join("test.fifo");
        let c_path = CString::new(fifo.as_os_str().as_bytes()).unwrap();
        let rc = unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) };
        assert_eq!(rc, 0, "mkfifo failed: {}", io::Error::last_os_error());

        let res = read_regular_file_bounded(&fifo, 1024);
        let _ = fs::remove_dir_all(&dir);
        assert!(res.is_err(), "expected FIFO read to fail, got {res:?}");
    }
}
