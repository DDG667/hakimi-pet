use crate::core::config::sock_path;
use crate::core::ipc::IpcRequest;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, ERROR_ALREADY_EXISTS, ERROR_IO_PENDING, ERROR_PIPE_BUSY,
    ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED,
    FILE_GENERIC_READ, FILE_GENERIC_WRITE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, WaitNamedPipeW, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{CreateEventW, CreateMutexW, WaitForSingleObject};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

const CREATE_NO_WINDOW: u32 = 0x08000000;
const IPC_IO_TIMEOUT: Duration = Duration::from_millis(1000);

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub struct SingleInstanceGuard {
    handle: HANDLE,
}

impl SingleInstanceGuard {
    pub fn acquire() -> Result<Self, String> {
        let name = to_wide(r"Local\HakimiPetMutex");
        let handle = unsafe { CreateMutexW(std::ptr::null(), 1, name.as_ptr()) };
        if handle.is_null() {
            return Err("failed to create Windows single-instance mutex".to_string());
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe { CloseHandle(handle) };
            return Err("another hakimi-pet instance is already running".to_string());
        }
        Ok(Self { handle })
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.handle);
        }
    }
}

const MAX_IPC_FRAME_BYTES: usize = 256 * 1024;
const MAX_CONCURRENT_PIPE_WORKERS: usize = 8;

struct SendHandle(HANDLE);
// SAFETY: Win32 pipe HANDLE is exclusively owned and moved to a single worker thread.
unsafe impl Send for SendHandle {}

struct PipeSecurity {
    sd: PSECURITY_DESCRIPTOR,
}

// SAFETY: The Win32 security descriptor allocated by ConvertStringSecurityDescriptorToSecurityDescriptorW
// is immutable after creation and freed once on Drop via LocalFree.
unsafe impl Send for PipeSecurity {}

impl PipeSecurity {
    fn current_user_only() -> Result<Self, String> {
        let sddl = to_wide("D:(A;;GA;;;OW)(A;;GA;;;SY)");
        let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut sd,
                std::ptr::null_mut(),
            )
        };
        if ok != 0 && !sd.is_null() {
            Ok(Self { sd })
        } else {
            let err = unsafe { GetLastError() };
            Err(format!(
                "failed to build IPC pipe security descriptor (error {err})"
            ))
        }
    }

    fn as_attrs(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.sd,
            bInheritHandle: 0,
        }
    }
}

impl Drop for PipeSecurity {
    fn drop(&mut self) {
        if !self.sd.is_null() {
            unsafe {
                LocalFree(self.sd);
            }
        }
    }
}

fn wait_overlapped(handle: HANDLE, ov: &mut OVERLAPPED, deadline: Instant) -> Option<u32> {
    let rem_ms = deadline
        .saturating_duration_since(Instant::now())
        .as_millis()
        .min(u32::MAX as u128) as u32;
    if rem_ms == 0 {
        unsafe {
            CancelIoEx(handle, ov);
        }
        return None;
    }
    let wait = unsafe { WaitForSingleObject(ov.hEvent, rem_ms) };
    if wait != WAIT_OBJECT_0 {
        unsafe {
            CancelIoEx(handle, ov);
            let mut transferred = 0u32;
            let _ = GetOverlappedResult(handle, ov, &mut transferred, 1);
        }
        return None;
    }
    let mut transferred = 0u32;
    let ok = unsafe { GetOverlappedResult(handle, ov, &mut transferred, 0) };
    if ok != 0 {
        Some(transferred)
    } else {
        None
    }
}

fn write_all_pipe_timeout(handle: HANDLE, mut bytes: &[u8], deadline: Instant) -> bool {
    let ev = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
    if ev.is_null() {
        return false;
    }
    let mut ok_all = true;
    while !bytes.is_empty() {
        let chunk = bytes.len().min(u32::MAX as usize) as u32;
        let mut written: u32 = 0;
        let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
        ov.hEvent = ev;
        let started =
            unsafe { WriteFile(handle, bytes.as_ptr(), chunk, &mut written, &mut ov) } != 0;
        let done = if started {
            if written > 0 {
                Some(written)
            } else {
                wait_overlapped(handle, &mut ov, deadline)
            }
        } else if unsafe { GetLastError() } == ERROR_IO_PENDING {
            wait_overlapped(handle, &mut ov, deadline)
        } else {
            None
        };
        let Some(n) = done.filter(|&n| n > 0) else {
            ok_all = false;
            break;
        };
        bytes = &bytes[(n as usize).min(bytes.len())..];
    }
    unsafe { CloseHandle(ev) };
    ok_all
}

fn read_pipe_frame_timeout(handle: HANDLE, stop_at_newline: bool, deadline: Instant) -> Vec<u8> {
    let ev = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
    if ev.is_null() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut chunk = [0u8; 8192];
    while out.len() < MAX_IPC_FRAME_BYTES {
        let want = chunk.len().min(MAX_IPC_FRAME_BYTES - out.len()) as u32;
        let mut read_bytes: u32 = 0;
        let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
        ov.hEvent = ev;
        let started =
            unsafe { ReadFile(handle, chunk.as_mut_ptr(), want, &mut read_bytes, &mut ov) } != 0;
        let done = if started {
            if read_bytes > 0 {
                Some(read_bytes)
            } else {
                None
            }
        } else if unsafe { GetLastError() } == ERROR_IO_PENDING {
            wait_overlapped(handle, &mut ov, deadline)
        } else {
            None
        };
        let Some(n) = done.filter(|&n| n > 0) else {
            break;
        };
        let slice = &chunk[..n as usize];
        if stop_at_newline {
            if let Some(pos) = slice.iter().position(|&b| b == b'\n') {
                out.extend_from_slice(&slice[..pos]);
                break;
            }
        }
        out.extend_from_slice(slice);
    }
    unsafe { CloseHandle(ev) };
    out
}

pub enum IpcEvent {
    Request {
        req: IpcRequest,
        reply_tx: Option<mpsc::Sender<String>>,
    },
}

pub fn spawn_ipc_server<F>(on_event: F) -> Result<(), String>
where
    F: Fn(IpcEvent) + Send + 'static,
{
    let pipe_name = to_wide(&sock_path().to_string_lossy());
    let on_event = Arc::new(Mutex::new(on_event));
    let active_workers = Arc::new(AtomicUsize::new(0));
    let sec = PipeSecurity::current_user_only()?;
    let attrs = sec.as_attrs();
    let first_pipe = unsafe {
        CreateNamedPipeW(
            pipe_name.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            MAX_CONCURRENT_PIPE_WORKERS as u32,
            65536,
            65536,
            0,
            &attrs,
        )
    };
    if first_pipe == INVALID_HANDLE_VALUE {
        return Err("failed to create exclusive IPC named pipe".to_string());
    }
    let mut pending_pipe = Some(SendHandle(first_pipe));

    std::thread::Builder::new()
        .name("hakimi-win-ipc".to_string())
        .spawn(move || {
            let sec = sec;
            let attrs = sec.as_attrs();
            loop {
                let pipe = if let Some(first) = pending_pipe.take() {
                    first.0
                } else {
                    unsafe {
                        CreateNamedPipeW(
                            pipe_name.as_ptr(),
                            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED,
                            PIPE_TYPE_BYTE
                                | PIPE_READMODE_BYTE
                                | PIPE_WAIT
                                | PIPE_REJECT_REMOTE_CLIENTS,
                            MAX_CONCURRENT_PIPE_WORKERS as u32,
                            65536,
                            65536,
                            0,
                            &attrs,
                        )
                    }
                };
                if pipe == INVALID_HANDLE_VALUE {
                    std::thread::sleep(Duration::from_millis(200));
                    continue;
                }
                let ev = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
                let connected = if !ev.is_null() {
                    let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
                    ov.hEvent = ev;
                    let ok = unsafe { ConnectNamedPipe(pipe, &mut ov) } != 0;
                    let err = if ok { 0 } else { unsafe { GetLastError() } };
                    let conn = if ok || err == ERROR_PIPE_CONNECTED {
                        true
                    } else if err == ERROR_IO_PENDING {
                        let wait = unsafe { WaitForSingleObject(ev, 0xFFFF_FFFF) };
                        if wait == WAIT_OBJECT_0 {
                            let mut transferred = 0u32;
                            unsafe { GetOverlappedResult(pipe, &ov, &mut transferred, 0) != 0 }
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    unsafe { CloseHandle(ev) };
                    conn
                } else {
                    false
                };
                if !connected {
                    unsafe {
                        CloseHandle(pipe);
                    }
                    continue;
                }

                if active_workers.load(Ordering::Relaxed) >= MAX_CONCURRENT_PIPE_WORKERS {
                    unsafe {
                        DisconnectNamedPipe(pipe);
                        CloseHandle(pipe);
                    }
                    continue;
                }
                active_workers.fetch_add(1, Ordering::Relaxed);
                let cb = Arc::clone(&on_event);
                let workers = Arc::clone(&active_workers);
                let handle = SendHandle(pipe);
                let spawned = std::thread::Builder::new()
                    .name("hakimi-win-ipc-req".to_string())
                    .spawn(move || {
                        let handle = handle;
                        let pipe = handle.0;
                        let deadline = Instant::now() + IPC_IO_TIMEOUT;
                        let raw_bytes = read_pipe_frame_timeout(pipe, true, deadline);
                        if !raw_bytes.is_empty() {
                            let raw = String::from_utf8_lossy(&raw_bytes);
                            if let Ok(req) = IpcRequest::parse_json(&raw) {
                                if req.expects_reply() {
                                    let (tx, rx) = mpsc::channel();
                                    if let Ok(f) = cb.lock() {
                                        f(IpcEvent::Request {
                                            req,
                                            reply_tx: Some(tx),
                                        });
                                    }
                                    if let Ok(reply) = rx.recv_timeout(Duration::from_millis(800)) {
                                        let _ = write_all_pipe_timeout(
                                            pipe,
                                            reply.as_bytes(),
                                            Instant::now() + IPC_IO_TIMEOUT,
                                        );
                                    }
                                } else if let Ok(f) = cb.lock() {
                                    f(IpcEvent::Request {
                                        req,
                                        reply_tx: None,
                                    });
                                }
                            }
                        }
                        unsafe {
                            DisconnectNamedPipe(pipe);
                            CloseHandle(pipe);
                        }
                        workers.fetch_sub(1, Ordering::Relaxed);
                    });
                if spawned.is_err() {
                    active_workers.fetch_sub(1, Ordering::Relaxed);
                    unsafe {
                        DisconnectNamedPipe(pipe);
                        CloseHandle(pipe);
                    }
                }
            }
        })
        .map_err(|e| format!("failed to spawn pipe server: {e}"))?;

    Ok(())
}

pub fn send_ipc(req: &IpcRequest) -> Result<Option<String>, String> {
    let pipe_name = to_wide(&sock_path().to_string_lossy());
    let connect_deadline = Instant::now() + Duration::from_millis(1500);
    let mut handle = INVALID_HANDLE_VALUE;
    for _ in 0..6 {
        handle = unsafe {
            CreateFileW(
                pipe_name.as_ptr(),
                FILE_GENERIC_READ | FILE_GENERIC_WRITE,
                0,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                std::ptr::null_mut(),
            )
        };
        if handle != INVALID_HANDLE_VALUE {
            break;
        }
        let err = unsafe { GetLastError() };
        if err == ERROR_PIPE_BUSY && Instant::now() < connect_deadline {
            unsafe {
                WaitNamedPipeW(pipe_name.as_ptr(), 350);
            }
            std::thread::sleep(Duration::from_millis(25));
            continue;
        }
        break;
    }
    if handle == INVALID_HANDLE_VALUE {
        return Err("hakimi-pet is not running".to_string());
    }

    let deadline = Instant::now() + IPC_IO_TIMEOUT;
    let json = format!("{}\n", req.to_json());
    if !write_all_pipe_timeout(handle, json.as_bytes(), deadline) {
        unsafe { CloseHandle(handle) };
        return Err("IPC write failed".to_string());
    }

    let reply = if req.expects_reply() {
        let bytes = read_pipe_frame_timeout(handle, false, Instant::now() + IPC_IO_TIMEOUT);
        if !bytes.is_empty() {
            Some(String::from_utf8_lossy(&bytes).trim().to_string())
        } else {
            unsafe { CloseHandle(handle) };
            return Err("empty IPC reply".to_string());
        }
    } else {
        None
    };

    unsafe { CloseHandle(handle) };
    Ok(reply)
}

pub fn is_daemon_running() -> Option<u32> {
    let reply = send_ipc(&IpcRequest::Ping).ok()?;
    let pid = reply
        .as_deref()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
        .and_then(|v| v.get("pid").and_then(|p| p.as_u64()))
        .map(|p| p as u32)
        .unwrap_or(0);
    Some(pid)
}

pub fn start_background() -> Result<u32, String> {
    if let Some(pid) = is_daemon_running() {
        return Ok(pid);
    }
    let exe = std::env::current_exe().map_err(|e| format!("cannot locate current_exe: {e}"))?;
    const DETACHED_PROCESS: u32 = 0x00000008;
    let mut child = std::process::Command::new(exe)
        .arg("run")
        .creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("failed to spawn Windows daemon: {e}"))?;

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while std::time::Instant::now() < deadline {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("Windows daemon exited early with {status}"));
        }
        if send_ipc(&IpcRequest::Ping).is_ok() {
            return Ok(child.id());
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    Err("timed out waiting for hakimi-pet".to_string())
}

pub fn stop_daemon() -> Result<bool, String> {
    if is_daemon_running().is_none() {
        return Ok(false);
    }
    let _ = send_ipc(&IpcRequest::Quit);
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1500);
    while std::time::Instant::now() < deadline {
        if is_daemon_running().is_none() {
            return Ok(true);
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    Err("timed out waiting for hakimi-pet to stop".to_string())
}

fn canonical_win_exe_string() -> Result<String, String> {
    let raw = std::env::current_exe().map_err(|e| format!("cannot locate current_exe: {e}"))?;
    let canon = std::fs::canonicalize(&raw).unwrap_or(raw);
    let s = canon.to_string_lossy().to_string();
    Ok(s.strip_prefix(r"\\?\").unwrap_or(&s).to_string())
}

pub fn autostart_enable() -> Result<(), String> {
    let exe = canonical_win_exe_string()?;
    let val = format!("\"{exe}\" start");
    let out = std::process::Command::new("reg")
        .args([
            "add",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "HakimiPet",
            "/t",
            "REG_SZ",
            "/d",
            &val,
            "/f",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("failed to run reg.exe: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if stderr.is_empty() {
            Err(format!("reg add failed ({})", out.status))
        } else {
            Err(format!("reg add failed: {stderr}"))
        }
    }
}

pub fn autostart_disable() -> Result<(), String> {
    if !autostart_status() {
        return Ok(());
    }
    let out = std::process::Command::new("reg")
        .args([
            "delete",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "HakimiPet",
            "/f",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("failed to run reg.exe: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let lower = stderr.to_ascii_lowercase();
    if lower.contains("unable to find") || !autostart_status() {
        Ok(())
    } else if stderr.is_empty() {
        Err(format!("reg delete failed ({})", out.status))
    } else {
        Err(format!("reg delete failed: {stderr}"))
    }
}

pub fn autostart_status() -> bool {
    let Ok(out) = std::process::Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "HakimiPet",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    stdout.lines().any(|line| {
        let t = line.trim();
        t.starts_with("HakimiPet") && (t.contains("REG_SZ") || t.contains("REG_EXPAND_SZ"))
    })
}
