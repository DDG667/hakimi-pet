mod import;
mod loader;
mod manifest;
#[cfg(test)]
mod tests;
mod validate;

pub use import::{import_pack_from_zip, import_pack_from_zip_in, ImportedPack};
pub use loader::{load_builtin_pack, load_external_pack_from_dir, ActivePack, PackSpriteSource};
pub use manifest::{
    embedded_default_pngs, parse_persona_sections, LocalizedQuips, PackManifest, PackQuips,
    QuipLine, CURRENT_PACK_SCHEMA_VERSION, DEFAULT_PACK_ID,
};
pub(crate) use validate::decode_external_png;
#[cfg(any(target_os = "android", test))]
pub(crate) use validate::read_regular_file_bounded;
pub use validate::{
    parse_sprite_filename, validate_pack_dir, validate_pack_id, validate_png_file,
    validate_relative_subpath, PackValidationReport, MAX_PACK_PNG_BYTES, MAX_PACK_PNG_DIM,
};

use crate::core::config::config_dir;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackSummary {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub is_builtin: bool,
    pub valid: bool,
    pub error: Option<String>,
    pub warnings: Vec<String>,
    pub path: Option<PathBuf>,
}

static ACTIVE_PACK: OnceLock<RwLock<Arc<ActivePack>>> = OnceLock::new();
static PACK_REVISION: AtomicU64 = AtomicU64::new(1);

fn pack_slot() -> &'static RwLock<Arc<ActivePack>> {
    ACTIVE_PACK.get_or_init(|| RwLock::new(Arc::new(load_builtin_pack())))
}

pub fn packs_root_dir() -> PathBuf {
    config_dir().join("packs")
}

pub fn active_pack() -> Arc<ActivePack> {
    let guard = pack_slot().read().unwrap_or_else(|e| e.into_inner());
    Arc::clone(&guard)
}

pub fn active_pack_id() -> String {
    active_pack().id().to_string()
}

pub fn pack_revision() -> u64 {
    PACK_REVISION.load(Ordering::Acquire)
}

fn builtin_summary() -> PackSummary {
    let builtin = load_builtin_pack();
    PackSummary {
        id: builtin.manifest.id,
        name: builtin.manifest.name,
        version: builtin.manifest.version,
        author: builtin.manifest.author,
        description: builtin.manifest.description,
        is_builtin: true,
        valid: true,
        error: None,
        warnings: Vec::new(),
        path: None,
    }
}

pub fn discover_packs_in(root: &Path) -> Vec<PackSummary> {
    let mut out = vec![builtin_summary()];
    let Ok(entries) = fs::read_dir(root) else {
        return out;
    };
    let mut dirs: Vec<(String, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let name_os = entry.file_name();
        let Some(dir_name) = name_os.to_str() else {
            continue;
        };
        if dir_name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir() || m.file_type().is_symlink()) {
            dirs.push((dir_name.to_string(), path));
        }
    }
    dirs.sort_by(|a, b| a.0.cmp(&b.0));

    for (dir_name, path) in dirs {
        match validate::validate_pack_dir_for_discovery(&path) {
            Ok(report) => {
                if report.manifest.id != dir_name {
                    out.push(PackSummary {
                        id: dir_name.clone(),
                        name: report.manifest.name,
                        version: report.manifest.version,
                        author: report.manifest.author,
                        description: report.manifest.description,
                        is_builtin: false,
                        valid: false,
                        error: Some(format!(
                            "directory name '{dir_name}' does not match pack.toml id '{}'",
                            report.manifest.id
                        )),
                        warnings: report.warnings,
                        path: Some(path),
                    });
                } else {
                    out.push(PackSummary {
                        id: report.manifest.id,
                        name: report.manifest.name,
                        version: report.manifest.version,
                        author: report.manifest.author,
                        description: report.manifest.description,
                        is_builtin: false,
                        valid: true,
                        error: None,
                        warnings: report.warnings,
                        path: Some(path),
                    });
                }
            }
            Err(errs) => {
                out.push(PackSummary {
                    id: dir_name.clone(),
                    name: dir_name,
                    version: String::new(),
                    author: String::new(),
                    description: String::new(),
                    is_builtin: false,
                    valid: false,
                    error: Some(errs.join("; ")),
                    warnings: Vec::new(),
                    path: Some(path),
                });
            }
        }
    }
    out
}

pub fn discover_packs() -> Vec<PackSummary> {
    discover_packs_in(&packs_root_dir())
}

fn swap_active_pack_in(
    slot: &RwLock<Arc<ActivePack>>,
    rev: &AtomicU64,
    new_pack: ActivePack,
) -> Arc<ActivePack> {
    let arc = Arc::new(new_pack);
    {
        let mut guard = slot.write().unwrap_or_else(|e| e.into_inner());
        *guard = Arc::clone(&arc);
    }
    rev.fetch_add(1, Ordering::Release);
    arc
}

/// Validates and loads `id` into a temporary [`ActivePack`] first, then atomically swaps it into
/// `slot` and bumps `rev`. On failure, the previously active pack remains untouched.
pub(crate) fn load_and_activate_pack_in_slot(
    slot: &RwLock<Arc<ActivePack>>,
    rev: &AtomicU64,
    root: &Path,
    id: &str,
) -> Result<(Arc<ActivePack>, Vec<String>), String> {
    if id.trim().is_empty() || id == DEFAULT_PACK_ID {
        let arc = swap_active_pack_in(slot, rev, load_builtin_pack());
        return Ok((arc, Vec::new()));
    }
    validate_pack_id(id)?;
    let dir = root.join(id);
    let (loaded, warnings) = load_external_pack_from_dir(&dir, Some(id))?;
    let arc = swap_active_pack_in(slot, rev, loaded);
    Ok((arc, warnings))
}

/// Validates and loads `id` into a temporary [`ActivePack`] first, then atomically swaps it in.
/// On failure, the previously active pack remains untouched.
pub fn load_and_activate_pack_in(
    root: &Path,
    id: &str,
) -> Result<(Arc<ActivePack>, Vec<String>), String> {
    load_and_activate_pack_in_slot(pack_slot(), &PACK_REVISION, root, id)
}

pub fn load_and_activate_pack(id: &str) -> Result<(Arc<ActivePack>, Vec<String>), String> {
    load_and_activate_pack_in(&packs_root_dir(), id)
}

pub(crate) fn reload_active_pack_in_slot(
    slot: &RwLock<Arc<ActivePack>>,
    rev: &AtomicU64,
    root: &Path,
    configured_id: &str,
) -> (Arc<ActivePack>, Option<String>) {
    match load_and_activate_pack_in_slot(slot, rev, root, configured_id) {
        Ok((arc, _warnings)) => (arc, None),
        Err(err) => {
            let msg = format!(
                "failed to load pack '{configured_id}' ({err}); falling back to '{DEFAULT_PACK_ID}'"
            );
            eprintln!("[hakimi-pet] warning: {msg}");
            let fallback = swap_active_pack_in(slot, rev, load_builtin_pack());
            (fallback, Some(msg))
        }
    }
}

/// Reloads `configured_id`. If an external pack was deleted or fails validation, falls back
/// atomically to the built-in `hakimi` pack and returns the warning message.
pub fn reload_active_pack_in(
    root: &Path,
    configured_id: &str,
) -> (Arc<ActivePack>, Option<String>) {
    reload_active_pack_in_slot(pack_slot(), &PACK_REVISION, root, configured_id)
}

pub fn reload_active_pack(configured_id: &str) -> (Arc<ActivePack>, Option<String>) {
    reload_active_pack_in(&packs_root_dir(), configured_id)
}
