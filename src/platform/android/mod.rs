pub mod bridge;
#[cfg(target_os = "android")]
mod jni_exports;

use crate::core::ipc::IpcRequest;
use std::path::Path;

pub fn is_daemon_running() -> Option<u32> {
    None
}

pub fn autostart_status() -> bool {
    false
}

pub fn autostart_enable() -> Result<(), String> {
    Err("Unsupported on Android: manage autostart via Android app settings".to_string())
}

pub fn autostart_disable() -> Result<(), String> {
    Err("Unsupported on Android: manage autostart via Android app settings".to_string())
}

pub fn start_background() -> Result<u32, String> {
    Err("Unsupported on Android: managed by Android ForegroundService".to_string())
}

pub fn stop_daemon() -> Result<bool, String> {
    Err("Unsupported on Android: managed by Android ForegroundService".to_string())
}

pub fn send_ipc(_req: &IpcRequest) -> Result<Option<String>, String> {
    Err("Unsupported on Android: desktop IPC unavailable".to_string())
}

pub fn run_daemon() -> Result<(), String> {
    Err("Unsupported on Android: drive PetState via Android shell".to_string())
}

pub fn read_clipboard_text() -> Result<String, String> {
    Err("Unsupported on Android: clipboard bridged via host shell".to_string())
}

pub fn write_clipboard_text(_text: &str) -> Result<(), String> {
    Err("Unsupported on Android: clipboard bridged via host shell".to_string())
}

pub fn open_config_file(_path: &Path) -> Result<(), String> {
    Err("Unsupported on Android: open settings via Android app".to_string())
}

pub fn open_url(_url: &str) -> Result<(), String> {
    Err("Unsupported on Android: open URLs via Android Intent".to_string())
}

pub fn pick_zip_file(_title: &str) -> Result<Option<std::path::PathBuf>, String> {
    Err("Unsupported on Android: use SAF OpenDocument".to_string())
}
