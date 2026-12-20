use crate::core::config::sock_path;
use crate::core::ipc::IpcRequest;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::mpsc;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, ERROR_PIPE_CONNECTED, HANDLE,
    INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_GENERIC_READ, FILE_GENERIC_WRITE, OPEN_EXISTING,
    PIPE_ACCESS_DUPLEX,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::CreateMutexW;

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
    std::thread::Builder::new()
        .name("hakimi-win-ipc".to_string())
        .spawn(move || loop {
            let pipe = unsafe {
                CreateNamedPipeW(
                    pipe_name.as_ptr(),
                    PIPE_ACCESS_DUPLEX,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                    8,
                    16384,
                    16384,
                    0,
                    std::ptr::null(),
                )
            };
            if pipe == INVALID_HANDLE_VALUE {
                std::thread::sleep(std::time::Duration::from_millis(200));
                continue;
            }
            let connected = unsafe { ConnectNamedPipe(pipe, std::ptr::null_mut()) } != 0
                || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
            if connected {
                let mut buf = [0u8; 16384];
                let mut read_bytes: u32 = 0;
                let ok = unsafe {
                    ReadFile(
                        pipe,
                        buf.as_mut_ptr(),
                        buf.len() as u32,
                        &mut read_bytes,
                        std::ptr::null_mut(),
                    )
                };
                if ok != 0 && read_bytes > 0 {
                    let raw = String::from_utf8_lossy(&buf[..read_bytes as usize]);
                    if let Ok(req) = IpcRequest::parse_json(&raw) {
                        if req.expects_reply() {
                            let (tx, rx) = mpsc::channel();
                            on_event(IpcEvent::Request {
                                req,
                                reply_tx: Some(tx),
                            });
                            if let Ok(reply) =
                                rx.recv_timeout(std::time::Duration::from_millis(800))
                            {
                                let mut written: u32 = 0;
                                unsafe {
                                    WriteFile(
                                        pipe,
                                        reply.as_ptr(),
                                        reply.len() as u32,
                                        &mut written,
                                        std::ptr::null_mut(),
                                    );
                                }
                            }
                        } else {
                            on_event(IpcEvent::Request {
                                req,
                                reply_tx: None,
                            });
                        }
                    }
                }
                unsafe {
                    DisconnectNamedPipe(pipe);
                }
            }
            unsafe {
                CloseHandle(pipe);
            }
        })
        .map_err(|e| format!("failed to spawn pipe server: {e}"))?;

    Ok(())
}

pub fn send_ipc(req: &IpcRequest) -> Result<Option<String>, String> {
    let pipe_name = to_wide(&sock_path().to_string_lossy());
    let handle = unsafe {
        CreateFileW(
            pipe_name.as_ptr(),
            FILE_GENERIC_READ | FILE_GENERIC_WRITE,
            0,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err("hakimi-pet is not running".to_string());
    }

    let json = format!("{}\n", req.to_json());
    let mut written: u32 = 0;
    let ok = unsafe {
        WriteFile(
            handle,
            json.as_ptr(),
            json.len() as u32,
            &mut written,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        unsafe { CloseHandle(handle) };
        return Err("IPC write failed".to_string());
    }

    let reply = if req.expects_reply() {
        let mut buf = [0u8; 16384];
        let mut read_bytes: u32 = 0;
        let r_ok = unsafe {
            ReadFile(
                handle,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut read_bytes,
                std::ptr::null_mut(),
            )
        };
        if r_ok != 0 {
            Some(
                String::from_utf8_lossy(&buf[..read_bytes as usize])
                    .trim()
                    .to_string(),
            )
        } else {
            None
        }
    } else {
        None
    };

    unsafe { CloseHandle(handle) };
    Ok(reply)
}

pub fn is_daemon_running() -> Option<u32> {
    if send_ipc(&IpcRequest::Ping).is_ok() {
        Some(0)
    } else {
        None
    }
}

pub fn start_background() -> Result<u32, String> {
    if let Some(pid) = is_daemon_running() {
        return Ok(pid);
    }
    let exe = std::env::current_exe().map_err(|e| format!("cannot locate current_exe: {e}"))?;
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x00000008;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let child = std::process::Command::new(exe)
        .arg("run")
        .creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("failed to spawn Windows daemon: {e}"))?;

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while std::time::Instant::now() < deadline {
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
    Ok(true)
}

pub fn autostart_enable() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("cannot locate current_exe: {e}"))?;
    let val = format!("\"{}\" run", exe.display());
    let status = std::process::Command::new("reg")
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
        .status()
        .map_err(|e| format!("failed to run reg.exe: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("reg add failed".to_string())
    }
}

pub fn autostart_disable() -> Result<(), String> {
    let _ = std::process::Command::new("reg")
        .args([
            "delete",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "HakimiPet",
            "/f",
        ])
        .status();
    Ok(())
}

pub fn autostart_status() -> bool {
    std::process::Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "HakimiPet",
        ])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}
