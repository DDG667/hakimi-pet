use crate::core::config::{load_config, save_config};
use crate::core::ipc::IpcRequest;
use crate::core::packs::{
    active_pack_id, discover_packs, import_pack_from_zip, load_and_activate_pack, packs_root_dir,
    reload_active_pack, validate_pack_dir,
};
use crate::platform;
use serde_json::json;
use std::path::Path;
use std::process::ExitCode;

pub(crate) fn cmd_pack_list(json_output: bool) -> ExitCode {
    let cfg = load_config();
    let (active, warn) = reload_active_pack(&cfg.active_pack);
    if let Some(w) = warn {
        eprintln!("warning: {w}");
    }
    let active_id = active.id();
    let packs = discover_packs();
    if json_output {
        let items: Vec<_> = packs
            .iter()
            .map(|p| {
                json!({
                    "id": p.id,
                    "name": p.name,
                    "version": p.version,
                    "author": p.author,
                    "description": p.description,
                    "builtin": p.is_builtin,
                    "active": p.id == active_id,
                    "valid": p.valid,
                    "error": p.error,
                    "warnings": p.warnings,
                    "path": p.path.as_ref().map(|path| path.display().to_string()),
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "packs_dir": packs_root_dir().display().to_string(),
                "active": active_id,
                "packs": items,
            }))
            .unwrap_or_else(|_| "{}".to_string())
        );
        return ExitCode::SUCCESS;
    }

    println!("Packs directory: {}", packs_root_dir().display());
    for p in &packs {
        let marker = if p.id == active_id { "*" } else { " " };
        let origin = if p.is_builtin { "builtin" } else { "external" };
        let status = if p.valid { "ok" } else { "INVALID" };
        let ver = if p.version.is_empty() {
            "-".to_string()
        } else {
            p.version.clone()
        };
        println!(
            "{marker} {} ({}) [{origin}, v{ver}, {status}]",
            p.id, p.name
        );
        if let Some(err) = p.error.as_deref() {
            println!("    error: {err}");
        }
        for w in &p.warnings {
            println!("    warn:  {w}");
        }
    }
    ExitCode::SUCCESS
}

pub(crate) fn cmd_pack_use(id: &str) -> ExitCode {
    let target = id.trim();
    match load_and_activate_pack(target) {
        Ok((active, warnings)) => {
            for w in warnings {
                eprintln!("warning: {w}");
            }
            let mut cfg = load_config();
            cfg.active_pack = active.id().to_string();
            if let Err(e) = save_config(&cfg) {
                eprintln!("failed to save config.toml: {e}");
                return ExitCode::FAILURE;
            }
            if platform::is_daemon_running().is_some() {
                if let Err(e) = platform::send_ipc(&IpcRequest::ReloadConfig) {
                    eprintln!(
                        "warning: saved active_pack='{}' ({}), but live reload IPC failed: {e}",
                        active.id(),
                        active_pack_id()
                    );
                }
            }
            println!(
                "Active pack switched to '{}' ({})",
                active.id(),
                active.name()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("failed to activate pack '{target}': {e}");
            ExitCode::FAILURE
        }
    }
}

pub(crate) fn cmd_pack_validate(path: &Path) -> ExitCode {
    match validate_pack_dir(path) {
        Ok(report) => {
            println!(
                "VALID: '{}' ({}) v{} [schema v{}, {} custom sprite mood(s)]",
                report.manifest.id,
                report.manifest.name,
                if report.manifest.version.is_empty() {
                    "-"
                } else {
                    report.manifest.version.as_str()
                },
                report.manifest.schema_version,
                report.custom_sprite_moods
            );
            for w in &report.warnings {
                println!("  warning: {w}");
            }
            ExitCode::SUCCESS
        }
        Err(errs) => {
            eprintln!("INVALID: {}", path.display());
            for err in &errs {
                eprintln!("  error: {err}");
            }
            ExitCode::FAILURE
        }
    }
}

pub(crate) fn cmd_pack_import(zip_path: &Path) -> ExitCode {
    match import_pack_from_zip(zip_path) {
        Ok(imported) => {
            for w in &imported.warnings {
                eprintln!("warning: {w}");
            }
            match load_and_activate_pack(&imported.id) {
                Ok((active, _)) => {
                    let mut cfg = load_config();
                    cfg.active_pack = active.id().to_string();
                    if let Err(e) = save_config(&cfg) {
                        eprintln!("failed to save config.toml: {e}");
                        return ExitCode::FAILURE;
                    }
                    if platform::is_daemon_running().is_some() {
                        if let Err(e) = platform::send_ipc(&IpcRequest::ReloadConfig) {
                            eprintln!(
                                "warning: imported '{}' ({}), but live reload IPC failed: {e}",
                                active.id(),
                                active_pack_id()
                            );
                        }
                    }
                    println!(
                        "Imported and activated pack '{}' ({})",
                        active.id(),
                        active.name()
                    );
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("imported '{}' but failed to activate: {e}", imported.id);
                    ExitCode::FAILURE
                }
            }
        }
        Err(e) => {
            eprintln!("failed to import pack zip: {e}");
            ExitCode::FAILURE
        }
    }
}
