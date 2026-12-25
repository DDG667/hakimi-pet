use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const STREAM_COPY_BUF_BYTES: usize = 64 * 1024;

/// Holds an exclusive cross-process lock file for the duration of an update.
pub struct UpdateLockGuard {
    _file: File,
}

pub(crate) fn validate_update_exe_path(path: &Path) -> Result<(), String> {
    let text = path.to_string_lossy();
    if text.ends_with(" (deleted)") {
        return Err(format!(
            "current executable path is already deleted ({text}); please restart or reinstall hakimi-pet manually"
        ));
    }
    Ok(())
}

/// Captures and validates the current executable path before any in-place replacement.
pub fn resolve_current_exe_for_update() -> Result<PathBuf, String> {
    let raw =
        std::env::current_exe().map_err(|e| format!("cannot locate current executable: {e}"))?;
    validate_update_exe_path(&raw)?;
    let canon =
        fs::canonicalize(&raw).map_err(|e| format!("cannot locate current executable: {e}"))?;
    validate_update_exe_path(&canon)?;
    Ok(canon)
}

pub(crate) fn acquire_update_lock_at(lock_path: &Path) -> Result<UpdateLockGuard, String> {
    if let Some(dir) = lock_path.parent() {
        fs::create_dir_all(dir)
            .map_err(|e| format!("failed to create update lock dir {}: {e}", dir.display()))?;
    }

    #[cfg(unix)]
    let file = {
        use std::os::fd::AsRawFd;
        use std::os::unix::fs::OpenOptionsExt;
        match fs::symlink_metadata(lock_path) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(format!(
                    "refusing to follow symlink update lock {}",
                    lock_path.display()
                ));
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(format!(
                    "failed to stat update lock {}: {e}",
                    lock_path.display()
                ));
            }
        }
        let f = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(lock_path)
            .map_err(|e| format!("failed to open update lock {}: {e}", lock_path.display()))?;
        let rc = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc != 0 {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::WouldBlock {
                return Err(
                    "another update process is already running (另一个更新进程正在运行)"
                        .to_string(),
                );
            }
            return Err(format!(
                "failed to lock update file {}: {err}",
                lock_path.display()
            ));
        }
        f
    };

    #[cfg(target_os = "windows")]
    let file = {
        use std::os::windows::fs::OpenOptionsExt;
        match OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(lock_path)
        {
            Ok(f) => f,
            Err(e)
                if e.raw_os_error() == Some(32) || e.kind() == io::ErrorKind::PermissionDenied =>
            {
                return Err(
                    "another update process is already running (另一个更新进程正在运行)"
                        .to_string(),
                );
            }
            Err(e) => {
                return Err(format!(
                    "failed to open update lock {}: {e}",
                    lock_path.display()
                ));
            }
        }
    };

    #[cfg(not(any(unix, target_os = "windows")))]
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)
        .map_err(|e| format!("failed to open update lock {}: {e}", lock_path.display()))?;

    Ok(UpdateLockGuard { _file: file })
}

/// Acquires a non-blocking exclusive cross-process lock for self-updates.
pub fn acquire_update_lock() -> Result<UpdateLockGuard, String> {
    let lock_path = crate::core::config::config_dir().join("update.lock");
    acquire_update_lock_at(&lock_path)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplaceMode {
    Immediate,
    #[cfg(target_os = "windows")]
    DeferredHelperExit,
}

/// Best-effort cleanup of stale `.old` / temp helper binaries left by a previous update.
pub fn cleanup_stale_update_artifacts() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else {
        return;
    };
    let old_path = exe.with_extension(if cfg!(target_os = "windows") {
        "exe.old"
    } else {
        "old"
    });
    let _ = fs::remove_file(old_path);
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if (s.starts_with(".hakimi-update-") && s.ends_with(".tmp"))
                || (s.starts_with("hakimi-pet-updater-") && s.ends_with(".exe"))
            {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// Pre-flight check before downloading: verifies the install directory is writable.
pub fn check_install_dir_writable(target_exe: &Path) -> Result<(), String> {
    let dir = target_exe.parent().ok_or_else(|| {
        format!(
            "cannot determine install directory for {}",
            target_exe.display()
        )
    })?;
    let probe = dir.join(format!(
        ".hakimi-update-probe-{}-{:08x}.tmp",
        std::process::id(),
        fastrand::u32(..)
    ));
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let f = opts.open(&probe).map_err(|e| {
        format!(
            "install directory {} is not writable ({e}); update via package manager or manually",
            dir.display()
        )
    })?;
    drop(f);
    let _ = fs::remove_file(&probe);
    Ok(())
}

pub fn create_private_staging_dir(prefix: &str) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!(
        "{prefix}-{}-{:08x}",
        std::process::id(),
        fastrand::u32(..)
    ));
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&dir)
            .map_err(|e| format!("failed to create staging dir {}: {e}", dir.display()))?;
        if let Err(e) = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)) {
            let _ = fs::remove_dir_all(&dir);
            return Err(format!("failed to secure staging dir: {e}"));
        }
    }
    #[cfg(not(unix))]
    fs::create_dir(&dir)
        .map_err(|e| format!("failed to create staging dir {}: {e}", dir.display()))?;
    Ok(dir)
}

fn copy_to_same_dir_temp(target_exe: &Path, staged_bin: &Path) -> Result<PathBuf, String> {
    let dir = target_exe
        .parent()
        .ok_or_else(|| format!("no parent dir for {}", target_exe.display()))?;
    let tmp = dir.join(format!(
        ".hakimi-update-{}-{:08x}.tmp",
        std::process::id(),
        fastrand::u32(..)
    ));
    let src_file = File::open(staged_bin)
        .map_err(|e| format!("failed to open {}: {e}", staged_bin.display()))?;
    let mut reader = BufReader::with_capacity(STREAM_COPY_BUF_BYTES, src_file);
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o755).custom_flags(libc::O_NOFOLLOW);
    }
    let mut f = opts
        .open(&tmp)
        .map_err(|e| format!("failed to create {}: {e}", tmp.display()))?;
    let copy_res = {
        let mut writer = BufWriter::with_capacity(STREAM_COPY_BUF_BYTES, &mut f);
        io::copy(&mut reader, &mut writer).and_then(|_| writer.flush())
    };
    if let Err(e) = copy_res.and_then(|()| f.sync_all()) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("failed to write {}: {e}", tmp.display()));
    }
    Ok(tmp)
}

/// Safely replace `target_exe` with `staged_bin`.
/// On failure, `target_exe` remains intact and any temp file is removed.
pub fn replace_binary_at(
    target_exe: &Path,
    staged_bin: &Path,
    #[cfg_attr(not(target_os = "windows"), allow(unused_variables))] relaunch_after_helper: bool,
) -> Result<ReplaceMode, String> {
    #[cfg(not(target_os = "windows"))]
    {
        let tmp = copy_to_same_dir_temp(target_exe, staged_bin)?;
        if let Err(e) = fs::rename(&tmp, target_exe) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("failed to replace {}: {e}", target_exe.display()));
        }
        Ok(ReplaceMode::Immediate)
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let dir = target_exe
            .parent()
            .ok_or_else(|| format!("no parent dir for {}", target_exe.display()))?;
        let tmp = copy_to_same_dir_temp(target_exe, staged_bin)?;
        let old_exe = target_exe.with_extension("exe.old");
        let _ = fs::remove_file(&old_exe);

        // Plan A: rename running exe -> .old, rename new -> exe (rollback on failure)
        if fs::rename(target_exe, &old_exe).is_ok() {
            if let Err(e) = fs::rename(&tmp, target_exe) {
                let _ = fs::rename(&old_exe, target_exe);
                let _ = fs::remove_file(&tmp);
                return Err(format!(
                    "failed to move new exe into place (rolled back): {e}"
                ));
            }
            return Ok(ReplaceMode::Immediate);
        }

        // Plan B: spawn detached temp helper that waits for our PID to exit, swaps, and relaunches
        let helper = dir.join(format!("hakimi-pet-updater-{}.exe", std::process::id()));
        if let Err(e) = fs::copy(&tmp, &helper) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("failed to prepare Windows updater helper: {e}"));
        }
        let mut cmd = Command::new(&helper);
        cmd.args(["apply-update-helper", "--wait-pid"])
            .arg(std::process::id().to_string())
            .arg("--src")
            .arg(&tmp)
            .arg("--dst")
            .arg(target_exe);
        if relaunch_after_helper {
            cmd.arg("--relaunch");
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW);
        match cmd.spawn() {
            Ok(_) => Ok(ReplaceMode::DeferredHelperExit),
            Err(e) => {
                let _ = fs::remove_file(&helper);
                let _ = fs::remove_file(&tmp);
                Err(format!("failed to spawn Windows updater helper: {e}"))
            }
        }
    }
}

/// Spawn detached `<target_exe> restart` (used by daemon UI after immediate replace).
pub fn spawn_detached_restart(target_exe: &Path) -> Result<(), String> {
    let mut cmd = Command::new(target_exe);
    cmd.arg("restart")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW);
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("failed to launch restarted binary: {e}"))
}

#[cfg(target_os = "windows")]
pub fn run_windows_update_helper(
    wait_pid: u32,
    src: &Path,
    dst: &Path,
    relaunch: bool,
) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
    };
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    if wait_pid > 0 {
        let h = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, wait_pid) };
        if !h.is_null() {
            unsafe {
                WaitForSingleObject(h, 15_000);
                CloseHandle(h);
            }
        }
    }
    let old_exe = dst.with_extension("exe.old");
    let _ = fs::remove_file(&old_exe);
    let mut moved_old = false;
    for _ in 0..20 {
        if fs::rename(dst, &old_exe).is_ok() {
            moved_old = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    if !moved_old {
        let _ = fs::remove_file(src);
        return Err(format!("could not move old exe {} aside", dst.display()));
    }
    if let Err(e) = fs::rename(src, dst) {
        let _ = fs::rename(&old_exe, dst);
        let _ = fs::remove_file(src);
        return Err(format!("failed to replace exe (rolled back): {e}"));
    }
    if relaunch {
        let _ = Command::new(dst)
            .arg("start")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
            .spawn();
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn run_windows_update_helper(
    _wait_pid: u32,
    _src: &Path,
    _dst: &Path,
    _relaunch: bool,
) -> Result<(), String> {
    Err("apply-update-helper is only supported on Windows".to_string())
}
