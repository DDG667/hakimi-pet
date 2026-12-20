use crate::platform::HwStatus;
use libloading::Library;
use std::ffi::c_void;
use std::mem::size_of;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

const NVML_TEMPERATURE_GPU: u32 = 0;

struct WinNvml {
    _lib: Library,
    shutdown: unsafe extern "C" fn() -> i32,
    get_handle: unsafe extern "C" fn(u32, *mut *mut c_void) -> i32,
    get_temp: unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32,
}

impl WinNvml {
    fn load() -> Option<Self> {
        let lib = unsafe { Library::new("nvml.dll").ok()? };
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
                shutdown,
                get_handle,
                get_temp,
            })
        }
    }

    fn gpu_temp(&self) -> Option<i32> {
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

impl Drop for WinNvml {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.shutdown)();
        }
    }
}

pub fn query_hw_status() -> HwStatus {
    let mut mem: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    mem.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    let ram_pct = unsafe {
        if GlobalMemoryStatusEx(&mut mem) != 0 {
            Some(mem.dwMemoryLoad.min(100) as u8)
        } else {
            None
        }
    };

    static NVML: std::sync::Mutex<Option<WinNvml>> = std::sync::Mutex::new(None);
    let gpu_temp = NVML.lock().ok().and_then(|mut guard| {
        if guard.is_none() {
            *guard = WinNvml::load();
        }
        guard.as_ref().and_then(WinNvml::gpu_temp)
    });

    HwStatus {
        gpu_temp,
        cpu_temp: None,
        ram_pct,
        dgpu_asleep: false,
    }
}
