use super::packs_root_dir;
use super::validate::validate_pack_dir;
use flate2::read::DeflateDecoder;
use flate2::Crc;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const MAX_ZIP_FILE_BYTES: u64 = 24 * 1024 * 1024;
const MAX_ZIP_ENTRIES: usize = 128;
const MAX_ZIP_TOTAL_UNCOMPRESSED_BYTES: u64 = 24 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedPack {
    pub id: String,
    pub name: String,
    pub warnings: Vec<String>,
}

struct StagingCleanup(PathBuf);

impl Drop for StagingCleanup {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn read_u16_le(bytes: &[u8], off: usize) -> Result<u16, String> {
    let end = off
        .checked_add(2)
        .ok_or_else(|| "zip header offset overflow".to_string())?;
    let slice = bytes
        .get(off..end)
        .ok_or_else(|| "truncated zip header".to_string())?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], off: usize) -> Result<u32, String> {
    let end = off
        .checked_add(4)
        .ok_or_else(|| "zip header offset overflow".to_string())?;
    let slice = bytes
        .get(off..end)
        .ok_or_else(|| "truncated zip header".to_string())?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn crc32_bytes(data: &[u8]) -> u32 {
    let mut crc = Crc::new();
    crc.update(data);
    crc.sum()
}

fn validate_zip_entry_path(raw: &str) -> Result<PathBuf, String> {
    if raw.is_empty() || raw.contains('\0') {
        return Err("empty or NUL zip entry path".to_string());
    }
    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') {
        return Err(format!("rejected absolute zip entry path: {raw}"));
    }
    let mut out = PathBuf::new();
    for comp in Path::new(&normalized).components() {
        match comp {
            Component::Normal(seg) => {
                if seg.to_string_lossy().contains(':') {
                    return Err(format!("rejected drive-prefixed zip entry path: {raw}"));
                }
                out.push(seg);
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("rejected unsafe zip entry path: {raw}"));
            }
        }
    }
    if out.as_os_str().is_empty() {
        return Err(format!("invalid empty zip entry path: {raw}"));
    }
    Ok(out)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("failed to create {}: {e}", dst.display()))?;
    for entry in fs::read_dir(src).map_err(|e| format!("failed to read {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| format!("failed to read dir entry: {e}"))?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        let meta = fs::symlink_metadata(&src_path)
            .map_err(|e| format!("failed to stat {}: {e}", src_path.display()))?;
        if meta.file_type().is_symlink() {
            return Err("refusing to copy symlink in imported pack".to_string());
        }
        if meta.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else if meta.is_file() {
            fs::copy(&src_path, &dst_path)
                .map_err(|e| format!("failed to copy {}: {e}", src_path.display()))?;
        }
    }
    Ok(())
}

fn extract_zip_to_dir(archive_bytes: &[u8], out_dir: &Path) -> Result<(), String> {
    if archive_bytes.len() < 22 {
        return Err("zip archive too short".to_string());
    }
    let search_start = archive_bytes.len().saturating_sub(22 + 65_535);
    let eocd_pos = (search_start..=archive_bytes.len() - 22)
        .rev()
        .find(|&i| archive_bytes[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])
        .ok_or_else(|| "zip End-of-Central-Directory record not found".to_string())?;

    let total_entries = read_u16_le(archive_bytes, eocd_pos + 10)? as usize;
    if total_entries > MAX_ZIP_ENTRIES {
        return Err(format!("zip has too many entries (max {MAX_ZIP_ENTRIES})"));
    }
    let cd_size = read_u32_le(archive_bytes, eocd_pos + 12)? as usize;
    let cd_offset = read_u32_le(archive_bytes, eocd_pos + 16)? as usize;
    let cd_end = cd_offset
        .checked_add(cd_size)
        .ok_or_else(|| "invalid zip central directory bounds".to_string())?;
    if cd_end > eocd_pos {
        return Err("invalid zip central directory bounds".to_string());
    }

    let mut pos = cd_offset;
    let mut actual_total_uncompressed: u64 = 0;

    for _ in 0..total_entries {
        let name_start = pos
            .checked_add(46)
            .ok_or_else(|| "zip central directory offset overflow".to_string())?;
        if name_start > archive_bytes.len()
            || archive_bytes[pos..pos + 4] != [0x50, 0x4b, 0x01, 0x02]
        {
            return Err("invalid zip central directory header".to_string());
        }
        let version_made_by = read_u16_le(archive_bytes, pos + 4)?;
        let method = read_u16_le(archive_bytes, pos + 10)?;
        let expected_crc = read_u32_le(archive_bytes, pos + 16)?;
        let comp_size = read_u32_le(archive_bytes, pos + 20)? as usize;
        let _uncomp_size = read_u32_le(archive_bytes, pos + 24)? as u64;
        let name_len = read_u16_le(archive_bytes, pos + 28)? as usize;
        let extra_len = read_u16_le(archive_bytes, pos + 30)? as usize;
        let comment_len = read_u16_le(archive_bytes, pos + 32)? as usize;
        let ext_attr = read_u32_le(archive_bytes, pos + 38)?;
        let local_off = read_u32_le(archive_bytes, pos + 42)? as usize;

        let name_end = name_start
            .checked_add(name_len)
            .ok_or_else(|| "zip central directory offset overflow".to_string())?;
        let next_pos = name_end
            .checked_add(extra_len)
            .and_then(|v| v.checked_add(comment_len))
            .ok_or_else(|| "zip central directory offset overflow".to_string())?;
        if next_pos > cd_end {
            return Err("truncated zip central directory entry".to_string());
        }
        let raw_name = std::str::from_utf8(&archive_bytes[name_start..name_end])
            .map_err(|_| "non-UTF8 zip entry filename".to_string())?;
        pos = next_pos;

        // Reject Unix symlinks (creator OS == 3 and mode S_IFLNK 0o120000).
        let creator_os = (version_made_by >> 8) as u8;
        let unix_mode = (ext_attr >> 16) as u16;
        if creator_os == 3 && (unix_mode & 0o170000) == 0o120000 {
            return Err("zip archive contains disallowed symlink entry".to_string());
        }

        if raw_name.ends_with('/') {
            let trimmed = raw_name.trim_end_matches('/');
            if !trimmed.is_empty() {
                let rel = validate_zip_entry_path(trimmed)?;
                fs::create_dir_all(out_dir.join(rel))
                    .map_err(|e| format!("failed to create dir in staging: {e}"))?;
            }
            continue;
        }

        let rel = validate_zip_entry_path(raw_name)?;

        let lfh_end = local_off
            .checked_add(30)
            .ok_or_else(|| "zip local header offset overflow".to_string())?;
        if lfh_end > archive_bytes.len()
            || archive_bytes[local_off..local_off + 4] != [0x50, 0x4b, 0x03, 0x04]
        {
            return Err("invalid zip local file header".to_string());
        }
        let l_name_len = read_u16_le(archive_bytes, local_off + 26)? as usize;
        let l_extra_len = read_u16_le(archive_bytes, local_off + 28)? as usize;
        let data_start = lfh_end
            .checked_add(l_name_len)
            .and_then(|v| v.checked_add(l_extra_len))
            .ok_or_else(|| "zip local header offset overflow".to_string())?;
        let data_end = data_start
            .checked_add(comp_size)
            .ok_or_else(|| "zip entry size overflow".to_string())?;
        if data_end > archive_bytes.len() {
            return Err("truncated zip entry data".to_string());
        }
        let comp_data = &archive_bytes[data_start..data_end];
        let remaining_budget =
            MAX_ZIP_TOTAL_UNCOMPRESSED_BYTES.saturating_sub(actual_total_uncompressed);
        let payload = match method {
            0 => {
                if comp_data.len() as u64 > remaining_budget {
                    return Err("zip exceeds 24 MiB extracted limit".to_string());
                }
                comp_data.to_vec()
            }
            8 => {
                let mut dec = DeflateDecoder::new(comp_data).take(remaining_budget + 1);
                let mut out = Vec::new();
                dec.read_to_end(&mut out)
                    .map_err(|e| format!("failed to deflate zip entry '{raw_name}': {e}"))?;
                if out.len() as u64 > remaining_budget {
                    return Err("zip exceeds 24 MiB extracted limit".to_string());
                }
                out
            }
            other => return Err(format!("unsupported zip compression method: {other}")),
        };

        actual_total_uncompressed = actual_total_uncompressed
            .checked_add(payload.len() as u64)
            .ok_or_else(|| "zip uncompressed size overflow".to_string())?;
        if actual_total_uncompressed > MAX_ZIP_TOTAL_UNCOMPRESSED_BYTES {
            return Err("zip exceeds 24 MiB extracted limit".to_string());
        }

        if crc32_bytes(&payload) != expected_crc {
            return Err(format!("zip CRC-32 mismatch for '{raw_name}'"));
        }

        let target = out_dir.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create parent dir {}: {e}", parent.display()))?;
        }
        fs::write(&target, &payload)
            .map_err(|e| format!("failed to write {}: {e}", target.display()))?;
    }

    Ok(())
}

pub fn import_pack_from_zip_in(zip_path: &Path, packs_root: &Path) -> Result<ImportedPack, String> {
    let meta = fs::symlink_metadata(zip_path)
        .map_err(|e| format!("failed to access {}: {e}", zip_path.display()))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err("selected path must be a regular .zip file".to_string());
    }
    if meta.len() > MAX_ZIP_FILE_BYTES {
        return Err("zip file exceeds 24 MiB limit".to_string());
    }

    let archive_bytes =
        fs::read(zip_path).map_err(|e| format!("failed to read {}: {e}", zip_path.display()))?;

    fs::create_dir_all(packs_root)
        .map_err(|e| format!("failed to create packs dir {}: {e}", packs_root.display()))?;

    let staging = packs_root.join(format!(
        ".import-{}-{:08x}",
        std::process::id(),
        fastrand::u32(..)
    ));
    fs::create_dir_all(&staging)
        .map_err(|e| format!("failed to create staging dir {}: {e}", staging.display()))?;
    let _cleanup = StagingCleanup(staging.clone());

    extract_zip_to_dir(&archive_bytes, &staging)?;

    // Support either pack.toml at archive root or inside a single top-level folder.
    let pack_root = if staging.join("pack.toml").is_file() {
        staging.clone()
    } else {
        let mut subdirs = Vec::new();
        for entry in fs::read_dir(&staging).map_err(|e| format!("failed to read staging: {e}"))? {
            let entry = entry.map_err(|e| format!("failed to read staging entry: {e}"))?;
            let path = entry.path();
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n == "__MACOSX" || n.starts_with('.'))
            {
                continue;
            }
            if fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()) {
                subdirs.push(path);
            }
        }
        if subdirs.len() == 1 && subdirs[0].join("pack.toml").is_file() {
            subdirs.remove(0)
        } else {
            return Err("pack.toml not found in zip archive".to_string());
        }
    };

    let report = validate_pack_dir(&pack_root).map_err(|errs| errs.join("; "))?;
    let dest = packs_root.join(&report.manifest.id);

    // Swap atomically into place, backing up any existing pack with the same id.
    let backup = if dest.exists() {
        let b = packs_root.join(format!(
            ".backup-{}-{:08x}",
            report.manifest.id,
            fastrand::u32(..)
        ));
        fs::rename(&dest, &b).map_err(|e| format!("failed to replace existing pack: {e}"))?;
        Some(b)
    } else {
        None
    };

    let move_res = if fs::rename(&pack_root, &dest).is_ok() {
        Ok(())
    } else {
        copy_dir_recursive(&pack_root, &dest)
    };

    match move_res {
        Ok(()) => {
            if let Some(b) = backup {
                let _ = fs::remove_dir_all(b);
            }
            Ok(ImportedPack {
                id: report.manifest.id,
                name: report.manifest.name,
                warnings: report.warnings,
            })
        }
        Err(err) => {
            let _ = fs::remove_dir_all(&dest);
            if let Some(b) = backup {
                let _ = fs::rename(&b, &dest);
            }
            Err(err)
        }
    }
}

pub fn import_pack_from_zip(zip_path: &Path) -> Result<ImportedPack, String> {
    import_pack_from_zip_in(zip_path, &packs_root_dir())
}
