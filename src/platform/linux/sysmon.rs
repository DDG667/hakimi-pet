use crate::platform::HwStatus;
use libloading::Library;
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};

const NVML_TEMPERATURE_GPU: u32 = 0;

struct NvmlApi {
    _lib: Library,
    init: unsafe extern "C" fn() -> i32,
    shutdown: unsafe extern "C" fn() -> i32,
    get_handle: unsafe extern "C" fn(u32, *mut *mut c_void) -> i32,
    get_temp: unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32,
    initialized: bool,
}

impl NvmlApi {
    fn load() -> Option<Self> {
        let lib = unsafe {
            Library::new("libnvidia-ml.so.1")
                .or_else(|_| Library::new("/usr/lib/libnvidia-ml.so.1"))
                .ok()?
        };
        unsafe {
            let init: unsafe extern "C" fn() -> i32 = *lib.get(b"nvmlInit_v2\0").ok()?;
            let shutdown: unsafe extern "C" fn() -> i32 = *lib.get(b"nvmlShutdown\0").ok()?;
            let get_handle: unsafe extern "C" fn(u32, *mut *mut c_void) -> i32 =
                *lib.get(b"nvmlDeviceGetHandleByIndex_v2\0").ok()?;
            let get_temp: unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32 =
                *lib.get(b"nvmlDeviceGetTemperature\0").ok()?;

            if init() != 0 {
                return None;
            }
            Some(Self {
                _lib: lib,
                init,
                shutdown,
                get_handle,
                get_temp,
                initialized: true,
            })
        }
    }

    fn gpu_temp(&mut self) -> Option<i32> {
        if !self.initialized {
            if unsafe { (self.init)() } != 0 {
                return None;
            }
            self.initialized = true;
        }
        unsafe {
            let mut dev: *mut c_void = std::ptr::null_mut();
            if (self.get_handle)(0, &mut dev) != 0 || dev.is_null() {
                return None;
            }
            let mut temp: u32 = 0;
            if (self.get_temp)(dev, NVML_TEMPERATURE_GPU, &mut temp) != 0 {
                return None;
            }
            Some(temp as i32)
        }
    }
}

impl Drop for NvmlApi {
    fn drop(&mut self) {
        if self.initialized {
            unsafe {
                let _ = (self.shutdown)();
            }
        }
    }
}

pub struct LinuxSysMon {
    nvml: Option<NvmlApi>,
    nvidia_power_paths: Vec<PathBuf>,
    last_pci_scan: std::time::Instant,
}

impl LinuxSysMon {
    pub fn new() -> Self {
        Self {
            nvml: None,
            nvidia_power_paths: find_nvidia_power_status_paths(),
            last_pci_scan: std::time::Instant::now(),
        }
    }

    pub fn query(&mut self) -> HwStatus {
        if self.last_pci_scan.elapsed() >= std::time::Duration::from_secs(60) {
            self.nvidia_power_paths = find_nvidia_power_status_paths();
            self.last_pci_scan = std::time::Instant::now();
        }
        let ram_pct = read_ram_pct();
        let mut dgpu_asleep = false;

        if !self.nvidia_power_paths.is_empty() {
            let not_awake = self.nvidia_power_paths.iter().all(|p| {
                fs::read_to_string(p)
                    .is_ok_and(|s| matches!(s.trim(), "suspended" | "suspending" | "resuming"))
            });
            if not_awake {
                // Keep hybrid laptop dGPU in D3cold/runtime-suspended without waking it!
                dgpu_asleep = true;
                self.nvml = None;
            }
        }

        let (hwmon_gpu, cpu_temp) = read_hwmon_temps(dgpu_asleep);
        let mut gpu_temp = if dgpu_asleep { None } else { hwmon_gpu };

        if !self.nvidia_power_paths.is_empty() && !dgpu_asleep {
            if self.nvml.is_none() {
                self.nvml = NvmlApi::load();
            }
            if let Some(api) = &mut self.nvml {
                if let Some(t) = api.gpu_temp() {
                    gpu_temp = Some(t);
                }
            }
        }

        HwStatus {
            gpu_temp,
            cpu_temp,
            ram_pct,
            dgpu_asleep,
        }
    }
}

impl Default for LinuxSysMon {
    fn default() -> Self {
        Self::new()
    }
}

pub fn read_ram_pct() -> Option<u8> {
    let content = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total: u64 = 0;
    let mut avail: u64 = 0;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total = rest.split_whitespace().next()?.parse().ok()?;
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail = rest.split_whitespace().next()?.parse().ok()?;
        }
        if total > 0 && avail > 0 {
            break;
        }
    }
    if total == 0 {
        return None;
    }
    let used = total.saturating_sub(avail);
    let pct = ((used as f64 / total as f64) * 100.0)
        .round()
        .clamp(0.0, 100.0) as u8;
    Some(pct)
}

fn find_nvidia_power_status_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/bus/pci/devices") else {
        return paths;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(v) = fs::read_to_string(p.join("vendor")) else {
            continue;
        };
        if !v.trim().eq_ignore_ascii_case("0x10de") {
            continue;
        }
        // Check VGA/3D display controller class (0x03xxxx); fail-closed on read error.
        let Ok(cls) = fs::read_to_string(p.join("class")) else {
            continue;
        };
        if !cls.trim().starts_with("0x03") {
            continue;
        }
        paths.push(p.join("power/runtime_status"));
    }
    paths
}

fn read_hwmon_temps(skip_nvidia: bool) -> (Option<i32>, Option<i32>) {
    let mut gpu_temp: Option<i32> = None;
    let mut cpu_temp: Option<i32> = None;
    let Ok(entries) = fs::read_dir("/sys/class/hwmon") else {
        return (None, None);
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let Ok(name) = fs::read_to_string(dir.join("name")) else {
            continue;
        };
        let name = name.trim();
        match name {
            "nvidia" | "nouveau" if skip_nvidia => continue,
            "nvidia" | "nouveau" | "amdgpu" | "radeon" => {
                if let Some(t) = read_hwmon_temp_celsius(&dir, name) {
                    // Prefer discrete/dedicated over generic if nvidia appears, else amdgpu
                    if gpu_temp.is_none() || name == "nvidia" {
                        gpu_temp = Some(t);
                    }
                }
            }
            "k10temp" | "coretemp" | "zenpower" if cpu_temp.is_none() => {
                cpu_temp = read_hwmon_temp_celsius(&dir, name);
            }
            _ => {}
        }
    }
    (gpu_temp, cpu_temp)
}

fn read_hwmon_temp_celsius(hwmon_dir: &Path, chip_name: &str) -> Option<i32> {
    let preferred: &[&str] = match chip_name {
        "amdgpu" | "radeon" => &["edge", "junction"],
        "k10temp" | "zenpower" => &["tctl", "tdie"],
        "coretemp" => &["package id 0", "core 0"],
        _ => &[],
    };
    let mut best: Option<(usize, i32)> = None;
    for idx in 1..=8 {
        let input_path = hwmon_dir.join(format!("temp{idx}_input"));
        if !input_path.exists() {
            continue;
        }
        let label = fs::read_to_string(hwmon_dir.join(format!("temp{idx}_label")))
            .ok()
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_default();
        let rank = preferred
            .iter()
            .position(|&p| label == p)
            .unwrap_or(preferred.len() + idx);
        if best.is_some_and(|(cur_rank, _)| cur_rank <= rank) {
            continue;
        }
        if let Ok(raw) = fs::read_to_string(&input_path) {
            if let Ok(milli) = raw.trim().parse::<i64>() {
                let c = (milli as f64 / 1000.0).round() as i32;
                if (-20..=150).contains(&c) {
                    best = Some((rank, c));
                }
            }
        }
    }
    best.map(|(_, c)| c).or_else(|| {
        let raw = fs::read_to_string(hwmon_dir.join("temp1_input")).ok()?;
        let milli: i64 = raw.trim().parse().ok()?;
        Some((milli as f64 / 1000.0).round() as i32)
    })
}
