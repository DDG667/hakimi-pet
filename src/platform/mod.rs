#[cfg(target_os = "android")]
pub mod android;
#[cfg(all(test, not(target_os = "android")))]
#[path = "android/bridge.rs"]
mod android_bridge_tests;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "windows")]
pub mod windows;

use crate::core::ipc::IpcRequest;
pub use crate::core::status::{HwStatus, TrackInfo};

#[cfg(target_os = "android")]
pub use android::*;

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

pub fn is_autostart_enabled() -> bool {
    autostart_status()
}

pub fn set_autostart_enabled(enabled: bool) -> Result<(), String> {
    if enabled {
        autostart_enable()
    } else {
        autostart_disable()
    }
}

pub fn send_ipc_or_ignore(req: &IpcRequest) -> Result<Option<String>, String> {
    send_ipc(req)
}

#[cfg(target_os = "linux")]
fn wait_child_with_timeout(
    child: &mut std::process::Child,
    timeout: std::time::Duration,
) -> Option<std::process::ExitStatus> {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[cfg(target_os = "linux")]
pub fn read_clipboard_text() -> Result<String, String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let on_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let candidates: &[(&str, &[&str])] = if on_wayland {
        &[
            ("wl-paste", &["--no-newline", "--type", "text"]),
            ("wl-paste", &["--no-newline"]),
            ("xclip", &["-o", "-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--output"]),
        ]
    } else {
        &[
            ("xclip", &["-o", "-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--output"]),
        ]
    };
    let mut wl_paste_present = false;
    for (bin, args) in candidates {
        if on_wayland && wl_paste_present && *bin != "wl-paste" {
            break;
        }
        let mut child = match Command::new(bin)
            .args(*args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(_) => continue,
        };
        if *bin == "wl-paste" {
            wl_paste_present = true;
        }
        let stdout_handle = child.stdout.take().map(|mut stdout| {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = stdout.by_ref().take(256 * 1024).read_to_end(&mut buf);
                buf
            })
        });
        let status = wait_child_with_timeout(&mut child, std::time::Duration::from_millis(1500));
        let buf = stdout_handle
            .and_then(|h| h.join().ok())
            .unwrap_or_default();
        if status.is_some_and(|s| s.success()) {
            let text = String::from_utf8_lossy(&buf).trim().to_string();
            if !text.is_empty() {
                return Ok(text);
            }
        }
    }
    Err("clipboard empty or wl-paste/xclip unavailable".to_string())
}

#[cfg(target_os = "windows")]
fn open_clipboard_with_retry(owner: windows_sys::Win32::Foundation::HWND) -> Result<(), String> {
    use windows_sys::Win32::System::DataExchange::OpenClipboard;
    for _ in 0..5 {
        if unsafe { OpenClipboard(owner) } != 0 {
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

    open_clipboard_with_retry(std::ptr::null_mut())?;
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
    let on_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let candidates: &[(&str, &[&str])] = if on_wayland {
        &[
            ("wl-copy", &[]),
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
        ]
    } else {
        &[
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
        ]
    };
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
        if wait_child_with_timeout(&mut child, std::time::Duration::from_millis(1500))
            .is_some_and(|s| s.success())
        {
            return Ok(());
        }
    }
    Err("wl-copy/xclip unavailable".to_string())
}

#[cfg(target_os = "windows")]
pub fn write_clipboard_text_with_hwnd(
    owner: windows_sys::Win32::Foundation::HWND,
    text: &str,
) -> Result<(), String> {
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
    };
    const CF_UNICODETEXT: u32 = 13;

    if owner.is_null() {
        return Err("missing clipboard owner window".to_string());
    }
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = wide.len() * std::mem::size_of::<u16>();

    open_clipboard_with_retry(owner)?;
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

#[cfg(target_os = "windows")]
#[allow(dead_code)]
pub fn write_clipboard_text(text: &str) -> Result<(), String> {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, HWND_MESSAGE,
    };
    let class: Vec<u16> = "STATIC".encode_utf16().chain(std::iter::once(0)).collect();
    let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
    let tmp_hwnd = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        )
    };
    if tmp_hwnd.is_null() {
        return Err("failed to create message window for clipboard".to_string());
    }
    let res = write_clipboard_text_with_hwnd(tmp_hwnd, text);
    unsafe {
        DestroyWindow(tmp_hwnd);
    }
    res
}

#[cfg(target_os = "linux")]
pub fn open_config_file(path: &std::path::Path) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let mut child = Command::new("xdg-open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("xdg-open failed: {e}"))?;
    let _ = std::thread::Builder::new()
        .name("hakimi-reap".to_string())
        .spawn(move || {
            let _ = child.wait();
        });
    Ok(())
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
    let mut child = Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("xdg-open failed: {e}"))?;
    let _ = std::thread::Builder::new()
        .name("hakimi-reap".to_string())
        .spawn(move || {
            let _ = child.wait();
        });
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn open_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("refused to open non-http(s) URL".to_string());
    }
    shell_execute_open(url)
}

#[cfg(target_os = "linux")]
pub fn pick_zip_file(title: &str) -> Result<Option<std::path::PathBuf>, String> {
    use std::process::{Command, Stdio};
    let candidates: &[(&str, Vec<String>)] = &[
        (
            "zenity",
            vec![
                "--file-selection".to_string(),
                format!("--title={title}"),
                "--file-filter=Character Pack (*.zip) | *.zip".to_string(),
            ],
        ),
        (
            "kdialog",
            vec![
                "--getopenfilename".to_string(),
                ".".to_string(),
                "*.zip | Character Pack".to_string(),
                "--title".to_string(),
                title.to_string(),
            ],
        ),
        (
            "yad",
            vec![
                "--file".to_string(),
                format!("--title={title}"),
                "--file-filter=*.zip".to_string(),
            ],
        ),
    ];
    for (bin, args) in candidates {
        match Command::new(bin)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
        {
            Ok(output) => {
                if output.status.success() {
                    let chosen = String::from_utf8_lossy(&output.stdout).trim().to_string();
                    if chosen.is_empty() {
                        return Ok(None);
                    }
                    return Ok(Some(std::path::PathBuf::from(chosen)));
                }
                return Ok(None);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("{bin} failed: {e}")),
        }
    }
    Err(
        "no file picker found (install zenity/kdialog/yad, or use CLI: hakimi-pet pack import <zip>)"
            .to_string(),
    )
}

#[cfg(target_os = "windows")]
pub fn pick_zip_file(title: &str) -> Result<Option<std::path::PathBuf>, String> {
    use std::process::{Command, Stdio};
    let safe_title = title.replace('\'', "''");
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; \
         $d = New-Object System.Windows.Forms.OpenFileDialog; \
         $d.Title = '{safe_title}'; \
         $d.Filter = 'Character Pack (*.zip)|*.zip|All files (*.*)|*.*'; \
         if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ [Console]::Out.Write($d.FileName) }}"
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("failed to launch file picker: {e}"))?;
    if !output.status.success() {
        return Ok(None);
    }
    let chosen = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if chosen.is_empty() {
        Ok(None)
    } else {
        Ok(Some(std::path::PathBuf::from(chosen)))
    }
}
