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

#[cfg(target_os = "linux")]
pub fn read_clipboard_text() -> Result<String, String> {
    use std::process::{Command, Stdio};
    let candidates: &[(&str, &[&str])] = &[
        ("wl-paste", &["--no-newline", "--type", "text"]),
        ("wl-paste", &["--no-newline"]),
        ("xclip", &["-o", "-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--output"]),
    ];
    for (bin, args) in candidates {
        let Ok(out) = Command::new(bin)
            .args(*args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        else {
            continue;
        };
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !text.is_empty() {
                return Ok(text);
            }
        }
    }
    Err("clipboard empty or wl-paste/xclip unavailable".to_string())
}

#[cfg(target_os = "windows")]
fn open_clipboard_with_retry() -> Result<(), String> {
    use windows_sys::Win32::System::DataExchange::OpenClipboard;
    for _ in 0..5 {
        if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    Err("clipboard unavailable".to_string())
}

#[cfg(target_os = "windows")]
pub fn read_clipboard_text() -> Result<String, String> {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData};
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    const CF_UNICODETEXT: u32 = 13;
    const MAX_UTF16_UNITS: usize = 1_048_576;

    open_clipboard_with_retry()?;
    let result = unsafe {
        let handle = GetClipboardData(CF_UNICODETEXT);
        if handle.is_null() {
            Err("clipboard empty".to_string())
        } else {
            let max_units = (GlobalSize(handle) / std::mem::size_of::<u16>()).min(MAX_UTF16_UNITS);
            let ptr = GlobalLock(handle) as *const u16;
            if ptr.is_null() || max_units == 0 {
                if !ptr.is_null() {
                    GlobalUnlock(handle);
                }
                Err("clipboard lock failed".to_string())
            } else {
                let mut len = 0usize;
                while len < max_units && *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let text = String::from_utf16_lossy(slice).trim().to_string();
                GlobalUnlock(handle);
                if text.is_empty() {
                    Err("clipboard empty".to_string())
                } else {
                    Ok(text)
                }
            }
        }
    };
    unsafe {
        CloseClipboard();
    }
    result
}

#[cfg(target_os = "linux")]
pub fn write_clipboard_text(text: &str) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let candidates: &[(&str, &[&str])] = &[
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--input"]),
    ];
    for (bin, args) in candidates {
        let Ok(mut child) = Command::new(bin)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            continue;
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        if let Ok(status) = child.wait() {
            if status.success() {
                return Ok(());
            }
        }
    }
    Err("wl-copy/xclip unavailable".to_string())
}

#[cfg(target_os = "windows")]
pub fn write_clipboard_text(text: &str) -> Result<(), String> {
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
    };
    const CF_UNICODETEXT: u32 = 13;

    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = wide.len() * std::mem::size_of::<u16>();

    open_clipboard_with_retry()?;
    let result = unsafe {
        if EmptyClipboard() == 0 {
            Err("clipboard clear failed".to_string())
        } else {
            let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len);
            if hmem.is_null() {
                Err("clipboard alloc failed".to_string())
            } else {
                let dst = GlobalLock(hmem) as *mut u16;
                if dst.is_null() {
                    GlobalFree(hmem);
                    Err("clipboard lock failed".to_string())
                } else {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
                    GlobalUnlock(hmem);
                    if SetClipboardData(CF_UNICODETEXT, hmem).is_null() {
                        GlobalFree(hmem);
                        Err("clipboard write failed".to_string())
                    } else {
                        Ok(())
                    }
                }
            }
        }
    };
    unsafe {
        CloseClipboard();
    }
    result
}

#[cfg(target_os = "linux")]
pub fn open_config_file(path: &std::path::Path) -> Result<(), String> {
    use std::process::{Command, Stdio};
    Command::new("xdg-open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("xdg-open failed: {e}"))
}

#[cfg(target_os = "windows")]
fn shell_execute_open(target: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let mut verb: Vec<u16> = "open".encode_utf16().collect();
    verb.push(0);
    let mut file: Vec<u16> = target.encode_utf16().collect();
    file.push(0);

    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if res <= 32 {
        Err(format!("ShellExecuteW failed with code {res}"))
    } else {
        Ok(())
    }
}

#[cfg(target_os = "windows")]
pub fn open_config_file(path: &std::path::Path) -> Result<(), String> {
    shell_execute_open(&path.to_string_lossy())
}

#[cfg(target_os = "linux")]
pub fn open_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("refused to open non-http(s) URL".to_string());
    }
    use std::process::{Command, Stdio};
    Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("xdg-open failed: {e}"))
}

#[cfg(target_os = "windows")]
pub fn open_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("refused to open non-http(s) URL".to_string());
    }
    shell_execute_open(url)
}
