use crate::core::config::{log_path, pid_path, sock_path};
use crate::core::ipc::IpcRequest;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_IPC_FRAME_BYTES: usize = 64 * 1024;
const MAX_CONCURRENT_IPC_WORKERS: usize = 8;

pub struct PidLock {
    file: File,
}

impl PidLock {
    pub fn acquire() -> Result<Self, String> {
        let path = pid_path();
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&path)
            .map_err(|e| format!("failed to open {}: {e}", path.display()))?;

        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc != 0 {
            return Err("another hakimi-pet instance is already running".to_string());
        }

        file.set_len(0).ok();
        use std::io::Seek;
        let _ = file.rewind();
        let _ = write!(file, "{}", std::process::id());
        let _ = file.sync_all();
        Ok(Self { file })
    }
}

impl Drop for PidLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(sock_path());
        unsafe {
            libc::flock(self.file.as_raw_fd(), libc::LOCK_UN);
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
    let sock = sock_path();
    let _ = fs::remove_file(&sock);

    let listener =
        UnixListener::bind(&sock).map_err(|e| format!("failed to bind {}: {e}", sock.display()))?;
    let _ = fs::set_permissions(&sock, fs::Permissions::from_mode(0o600));

    let on_event = Arc::new(Mutex::new(on_event));
    let active_workers = Arc::new(AtomicUsize::new(0));

    std::thread::Builder::new()
        .name("hakimi-ipc".to_string())
        .spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                };
                let mut ucred: libc::ucred = unsafe { std::mem::zeroed() };
                let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
                let rc = unsafe {
                    libc::getsockopt(
                        stream.as_raw_fd(),
                        libc::SOL_SOCKET,
                        libc::SO_PEERCRED,
                        &mut ucred as *mut libc::ucred as *mut libc::c_void,
                        &mut len,
                    )
                };
                if rc != 0 || ucred.uid != unsafe { libc::geteuid() } {
                    continue;
                }
                if active_workers.load(Ordering::Relaxed) >= MAX_CONCURRENT_IPC_WORKERS {
                    continue;
                }
                active_workers.fetch_add(1, Ordering::Relaxed);
                let workers = Arc::clone(&active_workers);
                let cb = Arc::clone(&on_event);
                let spawned = std::thread::Builder::new()
                    .name("hakimi-ipc-req".to_string())
                    .spawn(move || {
                        struct WorkerGuard(Arc<AtomicUsize>);
                        impl Drop for WorkerGuard {
                            fn drop(&mut self) {
                                self.0.fetch_sub(1, Ordering::Relaxed);
                            }
                        }
                        let _guard = WorkerGuard(workers);

                        let deadline = Instant::now() + Duration::from_millis(600);
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                        let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));

                        let mut buf = [0u8; 8192];
                        let mut total = Vec::new();
                        while let Some(rem) = deadline.checked_duration_since(Instant::now()) {
                            if rem.is_zero() || total.len() >= MAX_IPC_FRAME_BYTES {
                                break;
                            }
                            let _ = stream.set_read_timeout(Some(rem));
                            let want = buf.len().min(MAX_IPC_FRAME_BYTES - total.len());
                            match stream.read(&mut buf[..want]) {
                                Ok(0) => break,
                                Ok(n) => {
                                    total.extend_from_slice(&buf[..n]);
                                    if total.contains(&b'\n') {
                                        break;
                                    }
                                }
                                Err(_) => break,
                            }
                        }
                        let raw = String::from_utf8_lossy(&total);
                        let Ok(req) = IpcRequest::parse_json(&raw) else {
                            return;
                        };

                        if req.expects_reply() {
                            let (reply_tx, reply_rx) = mpsc::channel();
                            if let Ok(f) = cb.lock() {
                                f(IpcEvent::Request {
                                    req,
                                    reply_tx: Some(reply_tx),
                                });
                            }
                            if let Ok(reply) = reply_rx.recv_timeout(Duration::from_millis(800)) {
                                let _ = stream.write_all(reply.as_bytes());
                                let _ = stream.write_all(b"\n");
                            }
                        } else if let Ok(f) = cb.lock() {
                            f(IpcEvent::Request {
                                req,
                                reply_tx: None,
                            });
                        }
                    });
                if spawned.is_err() {
                    active_workers.fetch_sub(1, Ordering::Relaxed);
                }
            }
        })
        .map_err(|e| format!("failed to spawn IPC thread: {e}"))?;

    Ok(())
}

pub fn send_ipc(req: &IpcRequest) -> Result<Option<String>, String> {
    let sock = sock_path();
    if !sock.exists() {
        return Err("hakimi-pet is not running".to_string());
    }
    let mut stream = UnixStream::connect(&sock)
        .map_err(|e| format!("failed to connect to {}: {e}", sock.display()))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));

    let json = req.to_json();
    stream
        .write_all(json.as_bytes())
        .map_err(|e| format!("IPC write error: {e}"))?;
    stream
        .write_all(b"\n")
        .map_err(|e| format!("IPC write error: {e}"))?;
    let _ = stream.shutdown(std::net::Shutdown::Write);

    if req.expects_reply() {
        let mut resp = String::new();
        stream
            .take(MAX_IPC_FRAME_BYTES as u64)
            .read_to_string(&mut resp)
            .map_err(|e| format!("IPC read error: {e}"))?;
        Ok(Some(resp.trim().to_string()))
    } else {
        Ok(None)
    }
}

fn is_hakimi_pid(pid: i32) -> bool {
    if pid <= 0 || unsafe { libc::kill(pid, 0) } != 0 {
        return false;
    }
    let Ok(exe) = fs::read_link(format!("/proc/{pid}/exe")) else {
        return false;
    };
    let Some(name) = exe.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if !name.starts_with("hakimi-pet") {
        return false;
    }
    // Verify it is actually the daemon (`run` subcommand), not a short-lived CLI invocation.
    if let Ok(cmdline) = fs::read(format!("/proc/{pid}/cmdline")) {
        return cmdline.split(|&b| b == 0).skip(1).any(|arg| arg == b"run");
    }
    false
}

pub fn is_daemon_running() -> Option<u32> {
    if send_ipc(&IpcRequest::Ping).is_ok() {
        if let Ok(raw) = fs::read_to_string(pid_path()) {
            if let Ok(pid) = raw.trim().parse::<i32>() {
                if is_hakimi_pid(pid) {
                    return Some(pid as u32);
                }
            }
        }
        return Some(0);
    }
    if let Ok(raw) = fs::read_to_string(pid_path()) {
        if let Ok(pid) = raw.trim().parse::<i32>() {
            if is_hakimi_pid(pid) {
                return Some(pid as u32);
            }
        }
    }
    None
}

pub fn start_background() -> Result<u32, String> {
    if let Some(pid) = is_daemon_running() {
        return Ok(pid);
    }

    let exe = std::env::current_exe().map_err(|e| format!("cannot locate current_exe: {e}"))?;
    let log_file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(log_path())
        .map_err(|e| format!("cannot open log file: {e}"))?;
    let log_err = log_file
        .try_clone()
        .map_err(|e| format!("cannot clone log fd: {e}"))?;

    let mut cmd = Command::new(exe);
    cmd.arg("run")
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(log_err));

    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            // Close all inherited file descriptors >= 3 so daemon never leaks parent handles.
            let rc = libc::syscall(libc::SYS_close_range, 3u32, u32::MAX, 0u32);
            if rc != 0 {
                let max_fd = libc::sysconf(libc::_SC_OPEN_MAX);
                let limit = if max_fd > 3 && max_fd <= 65536 {
                    max_fd as libc::c_int
                } else {
                    4096
                };
                for fd in 3..limit {
                    libc::close(fd);
                }
            }
            Ok(())
        });
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to spawn daemon: {e}"))?;

    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("daemon exited early with {status}"));
        }
        if send_ipc(&IpcRequest::Ping).is_ok() {
            return Ok(child.id());
        }
        std::thread::sleep(Duration::from_millis(25));
    }

    Err("timed out waiting for hakimi-pet daemon to become ready".to_string())
}

pub fn stop_daemon() -> Result<bool, String> {
    let Some(pid) = is_daemon_running() else {
        let _ = fs::remove_file(pid_path());
        let _ = fs::remove_file(sock_path());
        return Ok(false);
    };

    let _ = send_ipc(&IpcRequest::Quit);
    let deadline = Instant::now() + Duration::from_millis(800);
    while Instant::now() < deadline {
        if is_daemon_running().is_none() {
            let _ = fs::remove_file(pid_path());
            let _ = fs::remove_file(sock_path());
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(25));
    }

    if pid > 0 && is_hakimi_pid(pid as i32) {
        unsafe {
            libc::kill(pid as i32, libc::SIGTERM);
        }
        let term_deadline = Instant::now() + Duration::from_millis(1500);
        while Instant::now() < term_deadline {
            if unsafe { libc::kill(pid as i32, 0) } != 0 {
                let _ = fs::remove_file(pid_path());
                let _ = fs::remove_file(sock_path());
                return Ok(true);
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        return Err(format!(
            "hakimi-pet daemon (PID {pid}) did not exit after SIGTERM"
        ));
    }
    let _ = fs::remove_file(pid_path());
    let _ = fs::remove_file(sock_path());
    Ok(true)
}

fn xdg_config_home() -> std::path::PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return std::path::PathBuf::from(xdg);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    std::path::PathBuf::from(home).join(".config")
}

fn desktop_autostart_path(xdg_cfg: &std::path::Path) -> std::path::PathBuf {
    xdg_cfg.join("autostart").join("hakimi-pet.desktop")
}

fn systemd_service_path_in(xdg_cfg: &std::path::Path) -> std::path::PathBuf {
    xdg_cfg
        .join("systemd")
        .join("user")
        .join("hakimi-pet.service")
}

pub(crate) fn escape_desktop_exec_arg(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 2);
    out.push('"');
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '`' => out.push_str("\\`"),
            '$' => out.push_str("\\$"),
            '%' => out.push_str("%%"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

pub(crate) fn format_desktop_entry(exe_path: &std::path::Path) -> String {
    let escaped = escape_desktop_exec_arg(&exe_path.to_string_lossy());
    format!(
        "[Desktop Entry]\n\
Type=Application\n\
Name=Hakimi Pet\n\
Comment=Lightweight cross-platform desktop pet\n\
Exec={escaped} run\n\
Terminal=false\n\
X-GNOME-Autostart-enabled=true\n"
    )
}

pub(crate) fn parse_desktop_entry_enabled(content: &str) -> bool {
    let mut in_section = false;
    let mut is_app = false;
    let mut has_exec = false;
    let mut hidden = false;
    let mut gnome_enabled = true;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_section = line == "[Desktop Entry]";
            continue;
        }
        if !in_section {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "Type" => is_app = val == "Application",
            "Exec" => has_exec = !val.is_empty(),
            "Hidden" => hidden = val.eq_ignore_ascii_case("true"),
            "X-GNOME-Autostart-enabled" => gnome_enabled = !val.eq_ignore_ascii_case("false"),
            _ => {}
        }
    }
    is_app && has_exec && !hidden && gnome_enabled
}

fn resolve_autostart_exe() -> Result<std::path::PathBuf, String> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let local_bin = std::path::PathBuf::from(&home).join(".local/bin/hakimi-pet");
    let raw = if local_bin.exists() {
        local_bin
    } else {
        std::env::current_exe().map_err(|e| format!("cannot locate current_exe: {e}"))?
    };
    Ok(fs::canonicalize(&raw).unwrap_or(raw))
}

fn cleanup_legacy_systemd_unit(xdg_cfg: &std::path::Path) -> Result<(), String> {
    let service_path = systemd_service_path_in(xdg_cfg);
    if !service_path.exists() {
        return Ok(());
    }
    // Never pass --now here: disabling autostart must not kill the active daemon.
    if let Ok(out) = Command::new("systemctl")
        .args(["--user", "disable", "hakimi-pet.service"])
        .output()
    {
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            if !err.is_empty() {
                eprintln!("[hakimi-pet] warning: systemctl disable returned error: {err}");
            }
        }
    }
    if let Err(e) = fs::remove_file(&service_path) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(format!("failed to remove {}: {e}", service_path.display()));
        }
    }
    let _ = Command::new("systemctl")
        .args(["--user", "daemon-reload"])
        .output();
    Ok(())
}

pub(crate) fn autostart_enable_in(
    xdg_cfg: &std::path::Path,
    exe_path: &std::path::Path,
) -> Result<(), String> {
    let desktop_path = desktop_autostart_path(xdg_cfg);
    let dir = desktop_path
        .parent()
        .ok_or_else(|| "invalid autostart directory".to_string())?;
    fs::create_dir_all(dir).map_err(|e| format!("failed to create {}: {e}", dir.display()))?;
    let content = format_desktop_entry(exe_path);
    let tmp_path = dir.join(format!(
        ".hakimi-pet.desktop.{}.{:08x}.tmp",
        std::process::id(),
        fastrand::u32(..)
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o644)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&tmp_path)
        .map_err(|e| format!("failed to create {}: {e}", tmp_path.display()))?;
    if let Err(e) = file
        .write_all(content.as_bytes())
        .and_then(|()| file.sync_all())
    {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("failed to write {}: {e}", tmp_path.display()));
    }
    if let Err(e) = fs::rename(&tmp_path, &desktop_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("failed to install {}: {e}", desktop_path.display()));
    }
    // Unify with any legacy systemd user unit so disabling later won't leave two sources.
    if let Err(e) = cleanup_legacy_systemd_unit(xdg_cfg) {
        eprintln!(
            "[hakimi-pet] warning: failed to clean up legacy systemd unit while enabling XDG autostart: {e}"
        );
    }
    Ok(())
}

pub(crate) fn autostart_disable_in(xdg_cfg: &std::path::Path) -> Result<(), String> {
    let desktop_path = desktop_autostart_path(xdg_cfg);
    match fs::remove_file(&desktop_path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            return Err(format!("failed to remove {}: {e}", desktop_path.display()));
        }
    }
    cleanup_legacy_systemd_unit(xdg_cfg)?;
    Ok(())
}

pub(crate) fn autostart_status_in(xdg_cfg: &std::path::Path) -> bool {
    let desktop_path = desktop_autostart_path(xdg_cfg);
    if let Ok(content) = fs::read_to_string(&desktop_path) {
        return parse_desktop_entry_enabled(&content);
    }
    let service_path = systemd_service_path_in(xdg_cfg);
    if service_path.exists() {
        return Command::new("systemctl")
            .args(["--user", "is-enabled", "hakimi-pet.service"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
    }
    false
}

pub fn autostart_enable() -> Result<(), String> {
    let exe = resolve_autostart_exe()?;
    autostart_enable_in(&xdg_config_home(), &exe)
}

pub fn autostart_disable() -> Result<(), String> {
    autostart_disable_in(&xdg_config_home())
}

pub fn autostart_status() -> bool {
    autostart_status_in(&xdg_config_home())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_autostart_escaping_lifecycle_and_errors() {
        let exe = std::path::Path::new("/home/user/100% pet/\"hakimi\" $pet");
        let entry = format_desktop_entry(exe);
        assert!(entry.contains("Exec=\"/home/user/100%% pet/\\\"hakimi\\\" \\$pet\" run"));
        assert!(parse_desktop_entry_enabled(&entry));
        assert!(!parse_desktop_entry_enabled(&format!(
            "{entry}Hidden=true\n"
        )));
        assert!(!parse_desktop_entry_enabled(&format!(
            "{entry}X-GNOME-Autostart-enabled=false\n"
        )));
        assert!(!parse_desktop_entry_enabled(
            "[Desktop Entry]\nType=Link\nExec=x\n"
        ));

        let tmp_root = std::env::temp_dir().join(format!(
            "hakimi_autostart_test_{}_{:08x}",
            std::process::id(),
            fastrand::u32(..)
        ));
        let _ = fs::remove_dir_all(&tmp_root);
        fs::create_dir_all(&tmp_root).unwrap();

        let test_exe = std::path::Path::new("/usr/local/bin/hakimi pet");
        assert!(!autostart_status_in(&tmp_root));
        autostart_enable_in(&tmp_root, test_exe).unwrap();
        assert!(autostart_status_in(&tmp_root));
        // Idempotent repeat enable
        autostart_enable_in(&tmp_root, test_exe).unwrap();
        assert!(autostart_status_in(&tmp_root));
        // Disable & idempotent repeat disable
        autostart_disable_in(&tmp_root).unwrap();
        assert!(!autostart_status_in(&tmp_root));
        autostart_disable_in(&tmp_root).unwrap();
        assert!(!autostart_status_in(&tmp_root));

        // Read-only dir returns Err
        let ro_cfg = tmp_root.join("ro");
        let ro_auto = ro_cfg.join("autostart");
        fs::create_dir_all(&ro_auto).unwrap();
        fs::set_permissions(&ro_auto, fs::Permissions::from_mode(0o500)).unwrap();
        let ro_res = autostart_enable_in(&ro_cfg, test_exe);
        let _ = fs::set_permissions(&ro_auto, fs::Permissions::from_mode(0o700));
        if unsafe { libc::geteuid() } != 0 {
            assert!(ro_res.is_err());
        }

        let _ = fs::remove_dir_all(&tmp_root);
    }
}
