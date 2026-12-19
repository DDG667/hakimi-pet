#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "windows")]
pub mod windows;

use crate::core::ipc::IpcRequest;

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

#[cfg(target_os = "linux")]
pub use linux::{
    ipc::{
        autostart_disable, autostart_enable, autostart_status, is_daemon_running, send_ipc,
        start_background, stop_daemon,
    },
    wayland::run_daemon,
};

#[cfg(target_os = "windows")]
pub use windows::{
    ipc::{
        autostart_disable, autostart_enable, autostart_status, is_daemon_running, send_ipc,
        start_background, stop_daemon,
    },
    window::run_daemon,
};

pub fn send_ipc_or_ignore(req: &IpcRequest) -> Result<Option<String>, String> {
    send_ipc(req)
}
