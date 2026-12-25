use flate2::read::{DeflateDecoder, GzDecoder};
use flate2::Crc;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

pub const MAX_EXTRACTED_BINARY_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TAR_DECOMPRESSED_BYTES: u64 = 96 * 1024 * 1024;

/// Strictly validates an archive entry path to prevent Zip Slip / Tar path traversal.
pub fn validate_archive_entry_path(raw: &str) -> Result<PathBuf, String> {
    if raw.is_empty() {
        return Err("archive entry has empty path".to_string());
    }
    if raw.contains('\0') || raw.chars().any(|c| c.is_control()) {
        return Err(format!(
            "archive entry path contains control chars: {raw:?}"
        ));
    }
    if raw.contains('\\') || raw.starts_with('/') {
        return Err(format!("unsafe archive entry path: {raw:?}"));
    }
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(format!("drive-prefixed archive entry path: {raw:?}"));
    }
    let p = Path::new(raw);
    if p.is_absolute() {
        return Err(format!("absolute archive entry path: {raw:?}"));
    }
    let mut clean = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::CurDir => {}
            Component::Normal(seg) => clean.push(seg),
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("path traversal in archive entry: {raw:?}"));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(format!("empty normalized archive entry path: {raw:?}"));
    }
    Ok(clean)
}

fn parse_tar_octal(field: &[u8]) -> Result<u64, String> {
    let trimmed = field
        .iter()
        .copied()
        .take_while(|&b| b != 0)
        .collect::<Vec<_>>();
    let s = std::str::from_utf8(&trimmed)
        .map_err(|_| "invalid non-UTF8 tar numeric field".to_string())?
        .trim();
    if s.is_empty() {
        return Ok(0);
    }
    u64::from_str_radix(s, 8).map_err(|_| format!("invalid tar octal field: {s:?}"))
}

fn parse_tar_cstr(field: &[u8]) -> Result<String, String> {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    std::str::from_utf8(&field[..end])
        .map(str::to_string)
        .map_err(|_| "invalid non-UTF8 tar header string".to_string())
}

fn parse_pax_path(data: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(data).ok()?;
    for line in text.lines() {
        if let Some((_, kv)) = line.split_once(' ') {
            if let Some(path) = kv.strip_prefix("path=") {
                return Some(path.to_string());
            }
        }
    }
    None
}

pub(crate) fn tar_padded_size(size_u64: u64) -> Result<usize, String> {
    let size =
        usize::try_from(size_u64).map_err(|_| "tar archive entry size overflow".to_string())?;
    size.checked_add(511)
        .map(|n| n & !511)
        .ok_or_else(|| "tar archive entry size overflow".to_string())
}

fn write_staged_binary(out_path: &Path, data: &[u8]) -> Result<(), String> {
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o755).custom_flags(libc::O_NOFOLLOW);
    }
    let mut f = opts
        .open(out_path)
        .map_err(|e| format!("failed to create {}: {e}", out_path.display()))?;
    f.write_all(data).and_then(|()| f.sync_all()).map_err(|e| {
        let _ = fs::remove_file(out_path);
        format!("failed to write {}: {e}", out_path.display())
    })
}

/// Extract `target_bin_name` from a `.tar.gz` archive into `out_dir`.
/// Validates every entry path and rejects symlinks/hardlinks/traversal.
pub fn extract_binary_from_tar_gz(
    archive_bytes: &[u8],
    target_bin_name: &str,
    out_dir: &Path,
) -> Result<PathBuf, String> {
    fs::create_dir_all(out_dir)
        .map_err(|e| format!("failed to create staging dir {}: {e}", out_dir.display()))?;
    let mut gz = GzDecoder::new(archive_bytes).take(MAX_TAR_DECOMPRESSED_BYTES + 1);
    let mut tar_data = Vec::new();
    gz.read_to_end(&mut tar_data)
        .map_err(|e| format!("failed to decompress tar.gz archive: {e}"))?;
    if tar_data.len() as u64 > MAX_TAR_DECOMPRESSED_BYTES {
        return Err("decompressed tar archive exceeded 96 MiB limit".to_string());
    }

    let mut pos = 0usize;
    let mut long_name: Option<String> = None;
    let mut pax_path: Option<String> = None;
    let mut extracted_path: Option<PathBuf> = None;

    while pos + 512 <= tar_data.len() {
        let header = &tar_data[pos..pos + 512];
        pos += 512;
        if header.iter().all(|&b| b == 0) {
            break;
        }
        let typeflag = header[156];
        let size_u64 = parse_tar_octal(&header[124..136])?;
        let size =
            usize::try_from(size_u64).map_err(|_| "tar archive entry size overflow".to_string())?;
        let padded = tar_padded_size(size_u64)?;
        if pos
            .checked_add(padded)
            .is_none_or(|end| end > tar_data.len())
        {
            return Err("truncated tar archive entry".to_string());
        }
        let content = &tar_data[pos..pos + size];
        pos += padded;

        match typeflag {
            b'L' => {
                // GNU LongLink name
                long_name = Some(parse_tar_cstr(content)?);
                continue;
            }
            b'x' => {
                // POSIX PAX extended header
                if let Some(p) = parse_pax_path(content) {
                    pax_path = Some(p);
                }
                continue;
            }
            b'g' => continue, // Global PAX header
            b'2' | b'1' => {
                return Err("archive contains disallowed symlink or hardlink entry".to_string());
            }
            _ => {}
        }

        let raw_name = if let Some(p) = pax_path.take() {
            let _ = long_name.take();
            p
        } else if let Some(l) = long_name.take() {
            l
        } else {
            let name = parse_tar_cstr(&header[0..100])?;
            let prefix = parse_tar_cstr(&header[345..500])?;
            if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            }
        };

        if typeflag == b'5' || raw_name.ends_with('/') {
            let trimmed = raw_name.trim_end_matches('/');
            if !trimmed.is_empty() {
                let _ = validate_archive_entry_path(trimmed)?;
            }
            continue;
        }

        let clean = validate_archive_entry_path(&raw_name)?;
        if typeflag != b'0' && typeflag != 0 {
            continue;
        }
        if clean.file_name().and_then(|n| n.to_str()) == Some(target_bin_name) {
            if size == 0 {
                return Err(format!("extracted binary {target_bin_name} is empty"));
            }
            if size as u64 > MAX_EXTRACTED_BINARY_BYTES {
                return Err(format!(
                    "extracted binary {target_bin_name} exceeded 64 MiB limit"
                ));
            }
            if extracted_path.is_some() {
                return Err(format!(
                    "archive contains duplicate {target_bin_name} entries"
                ));
            }
            let out_path = out_dir.join(target_bin_name);
            write_staged_binary(&out_path, content)?;
            extracted_path = Some(out_path);
        }
    }

    extracted_path.ok_or_else(|| format!("binary {target_bin_name} not found in tar.gz archive"))
}

fn read_u16_le(data: &[u8], off: usize) -> Result<u16, String> {
    let slice = data
        .get(off..off + 2)
        .ok_or_else(|| "truncated zip field".to_string())?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(data: &[u8], off: usize) -> Result<u32, String> {
    let slice = data
        .get(off..off + 4)
        .ok_or_else(|| "truncated zip field".to_string())?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn crc32_bytes(data: &[u8]) -> u32 {
    let mut crc = Crc::new();
    crc.update(data);
    crc.sum()
}

/// Extract `target_bin_name` from a `.zip` archive into `out_dir`.
/// Parses EOCD + Central Directory, validates EVERY entry path, rejects symlinks,
/// supports Stored (0) and Deflate (8), and verifies CRC-32.
pub fn extract_binary_from_zip(
    archive_bytes: &[u8],
    target_bin_name: &str,
    out_dir: &Path,
) -> Result<PathBuf, String> {
    fs::create_dir_all(out_dir)
        .map_err(|e| format!("failed to create staging dir {}: {e}", out_dir.display()))?;
    if archive_bytes.len() < 22 {
        return Err("zip archive too short".to_string());
    }
    let search_start = archive_bytes.len().saturating_sub(22 + 65_535);
    let eocd_pos = (search_start..=archive_bytes.len() - 22)
        .rev()
        .find(|&i| archive_bytes[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])
        .ok_or_else(|| "zip End-of-Central-Directory record not found".to_string())?;

    let total_entries = read_u16_le(archive_bytes, eocd_pos + 10)? as usize;
    let cd_size = read_u32_le(archive_bytes, eocd_pos + 12)? as usize;
    let cd_offset = read_u32_le(archive_bytes, eocd_pos + 16)? as usize;
    if cd_offset
        .checked_add(cd_size)
        .is_none_or(|end| end > eocd_pos)
    {
        return Err("invalid zip central directory bounds".to_string());
    }

    let mut pos = cd_offset;
    let mut extracted_path: Option<PathBuf> = None;
    for _ in 0..total_entries {
        if pos + 46 > archive_bytes.len() || archive_bytes[pos..pos + 4] != [0x50, 0x4b, 0x01, 0x02]
        {
            return Err("invalid zip central directory header".to_string());
        }
        let version_made_by = read_u16_le(archive_bytes, pos + 4)?;
        let method = read_u16_le(archive_bytes, pos + 10)?;
        let expected_crc = read_u32_le(archive_bytes, pos + 16)?;
        let comp_size = read_u32_le(archive_bytes, pos + 20)? as usize;
        let uncomp_size = read_u32_le(archive_bytes, pos + 24)? as u64;
        let name_len = read_u16_le(archive_bytes, pos + 28)? as usize;
        let extra_len = read_u16_le(archive_bytes, pos + 30)? as usize;
        let comment_len = read_u16_le(archive_bytes, pos + 32)? as usize;
        let ext_attr = read_u32_le(archive_bytes, pos + 38)?;
        let local_off = read_u32_le(archive_bytes, pos + 42)? as usize;

        let name_start = pos + 46;
        let name_end = name_start + name_len;
        let next_pos = name_end + extra_len + comment_len;
        if next_pos > cd_offset + cd_size {
            return Err("truncated zip central directory entry".to_string());
        }
        let raw_name = std::str::from_utf8(&archive_bytes[name_start..name_end])
            .map_err(|_| "non-UTF8 zip entry filename".to_string())?;
        pos = next_pos;

        // Reject Unix symlinks (creator OS == 3 and mode S_IFLNK 0o120000)
        let creator_os = (version_made_by >> 8) as u8;
        let unix_mode = (ext_attr >> 16) as u16;
        if creator_os == 3 && (unix_mode & 0o170000) == 0o120000 {
            return Err("zip archive contains disallowed symlink entry".to_string());
        }

        if raw_name.ends_with('/') {
            let trimmed = raw_name.trim_end_matches('/');
            if !trimmed.is_empty() {
                let _ = validate_archive_entry_path(trimmed)?;
            }
            continue;
        }
        let clean = validate_archive_entry_path(raw_name)?;
        if clean.file_name().and_then(|n| n.to_str()) != Some(target_bin_name) {
            continue;
        }
        if uncomp_size == 0 {
            return Err(format!("extracted binary {target_bin_name} is empty"));
        }
        if uncomp_size > MAX_EXTRACTED_BINARY_BYTES {
            return Err(format!(
                "extracted binary {target_bin_name} exceeded 64 MiB limit"
            ));
        }
        if extracted_path.is_some() {
            return Err(format!(
                "zip archive contains duplicate {target_bin_name} entries"
            ));
        }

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
        let payload = match method {
            0 => {
                if comp_data.len() as u64 > MAX_EXTRACTED_BINARY_BYTES {
                    return Err("zip stored entry exceeded 64 MiB limit".to_string());
                }
                comp_data.to_vec()
            }
            8 => {
                let mut dec = DeflateDecoder::new(comp_data).take(MAX_EXTRACTED_BINARY_BYTES + 1);
                let mut out = Vec::new();
                dec.read_to_end(&mut out)
                    .map_err(|e| format!("failed to deflate zip entry: {e}"))?;
                if out.len() as u64 > MAX_EXTRACTED_BINARY_BYTES {
                    return Err("zip deflated entry exceeded 64 MiB limit".to_string());
                }
                out
            }
            other => return Err(format!("unsupported zip compression method: {other}")),
        };
        if payload.len() as u64 != uncomp_size {
            return Err("zip entry uncompressed size mismatch".to_string());
        }
        if crc32_bytes(&payload) != expected_crc {
            return Err("zip entry CRC-32 mismatch".to_string());
        }
        let out_path = out_dir.join(target_bin_name);
        write_staged_binary(&out_path, &payload)?;
        extracted_path = Some(out_path);
    }

    extracted_path.ok_or_else(|| format!("binary {target_bin_name} not found in zip archive"))
}
