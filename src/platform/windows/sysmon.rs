use crate::platform::HwStatus;
use libloading::Library;
use std::ffi::c_void;
use std::mem::size_of;
use std::time::{Duration, Instant};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

const NVML_TEMPERATURE_GPU: u32 = 0;
const CR_SUCCESS: u32 = 0;
const CM_GETIDLIST_FILTER_ENUMERATOR: u32 = 0x0000_0001;
const CM_GETIDLIST_FILTER_PRESENT: u32 = 0x0000_0100;
const CM_LOCATE_DEVNODE_NORMAL: u32 = 0;
const DEVPROP_TYPE_GUID: u32 = 0x0000_000D;
const DEVPROP_TYPE_BINARY: u32 = 0x0000_1003;
const POWER_DEVICE_D0: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DevPropKey {
    fmtid: Guid,
    pid: u32,
}

const GUID_DEVCLASS_DISPLAY: Guid = Guid {
    data1: 0x4d36_e968,
    data2: 0xe325,
    data3: 0x11ce,
    data4: [0xbf, 0xc1, 0x08, 0x00, 0x2b, 0xe1, 0x03, 0x18],
};

const DEVPKEY_DEVICE_CLASS_GUID: DevPropKey = DevPropKey {
    fmtid: Guid {
        data1: 0xa45c_254e,
        data2: 0xdf1c,
        data3: 0x4efd,
        data4: [0x80, 0x20, 0x67, 0xd1, 0x46, 0xa8, 0x50, 0xe0],
    },
    pid: 10,
};

const DEVPKEY_DEVICE_POWER_DATA: DevPropKey = DevPropKey {
    fmtid: Guid {
        data1: 0xa45c_254e,
        data2: 0xdf1c,
        data3: 0x4efd,
        data4: [0x80, 0x20, 0x67, 0xd1, 0x46, 0xa8, 0x50, 0xe0],
    },
    pid: 32,
};

struct CfgMgrApi {
    _lib: Library,
    get_id_list_size: unsafe extern "system" fn(*mut u32, *const u16, u32) -> u32,
    get_id_list: unsafe extern "system" fn(*const u16, *mut u16, u32, u32) -> u32,
    locate_devnode: unsafe extern "system" fn(*mut u32, *const u16, u32) -> u32,
    get_property:
        unsafe extern "system" fn(u32, *const DevPropKey, *mut u32, *mut u8, *mut u32, u32) -> u32,
}

impl CfgMgrApi {
    fn load() -> Option<Self> {
        let lib: Library = unsafe {
            libloading::os::windows::Library::load_with_flags(
                "cfgmgr32.dll",
                windows_sys::Win32::System::LibraryLoader::LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
            .ok()?
            .into()
        };
        unsafe {
            let get_id_list_size = *lib.get(b"CM_Get_Device_ID_List_SizeW\0").ok()?;
            let get_id_list = *lib.get(b"CM_Get_Device_ID_ListW\0").ok()?;
            let locate_devnode = *lib.get(b"CM_Locate_DevNodeW\0").ok()?;
            let get_property = *lib.get(b"CM_Get_DevNode_PropertyW\0").ok()?;
            Some(Self {
                _lib: lib,
                get_id_list_size,
                get_id_list,
                locate_devnode,
                get_property,
            })
        }
    }

    fn is_nvidia_dgpu_asleep(&self) -> bool {
        let filter: Vec<u16> = "PCI\0".encode_utf16().collect();
        let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
        let mut len: u32 = 0;
        if unsafe { (self.get_id_list_size)(&mut len, filter.as_ptr(), flags) } != CR_SUCCESS
            || len == 0
        {
            return false;
        }
        let mut buf = vec![0u16; len as usize];
        if unsafe { (self.get_id_list)(filter.as_ptr(), buf.as_mut_ptr(), len, flags) }
            != CR_SUCCESS
        {
            return false;
        }
        let mut found_nvidia_gpu = false;
        let mut all_asleep = true;
        let mut start = 0usize;
        while start < buf.len() && buf[start] != 0 {
            let end = buf[start..]
                .iter()
                .position(|&c| c == 0)
                .map_or(buf.len(), |d| start + d);
            let id_slice = &buf[start..end];
            let id_str = String::from_utf16_lossy(id_slice);
            start = end + 1;
            if !id_str.to_ascii_uppercase().starts_with(r"PCI\VEN_10DE") {
                continue;
            }
            let id_w: Vec<u16> = id_slice.iter().copied().chain(std::iter::once(0)).collect();
            let mut devinst: u32 = 0;
            if unsafe {
                (self.locate_devnode)(&mut devinst, id_w.as_ptr(), CM_LOCATE_DEVNODE_NORMAL)
            } != CR_SUCCESS
            {
                continue;
            }
            let mut prop_type: u32 = 0;
            let mut guid: Guid = unsafe { std::mem::zeroed() };
            let mut guid_size = size_of::<Guid>() as u32;
            let rc_cls = unsafe {
                (self.get_property)(
                    devinst,
                    &DEVPKEY_DEVICE_CLASS_GUID,
                    &mut prop_type,
                    &mut guid as *mut Guid as *mut u8,
                    &mut guid_size,
                    0,
                )
            };
            if rc_cls != CR_SUCCESS
                || prop_type != DEVPROP_TYPE_GUID
                || guid != GUID_DEVCLASS_DISPLAY
            {
                continue;
            }
            found_nvidia_gpu = true;
            let mut pwr_type: u32 = 0;
            let mut pwr_buf = [0u8; 64];
            let mut pwr_size = pwr_buf.len() as u32;
            let rc_pwr = unsafe {
                (self.get_property)(
                    devinst,
                    &DEVPKEY_DEVICE_POWER_DATA,
                    &mut pwr_type,
                    pwr_buf.as_mut_ptr(),
                    &mut pwr_size,
                    0,
                )
            };
            if rc_pwr != CR_SUCCESS || pwr_type != DEVPROP_TYPE_BINARY || pwr_size < 8 {
                all_asleep = false;
                continue;
            }
            // CM_POWER_DATA: PD_Size (u32 @ 0), PD_MostRecentPowerState (u32 @ 4)
            let state = u32::from_ne_bytes([pwr_buf[4], pwr_buf[5], pwr_buf[6], pwr_buf[7]]);
            if state <= POWER_DEVICE_D0 {
                all_asleep = false;
            }
        }
        found_nvidia_gpu && all_asleep
    }
}

struct WinNvml {
    _lib: Library,
    shutdown: unsafe extern "C" fn() -> i32,
    get_handle: unsafe extern "C" fn(u32, *mut *mut c_void) -> i32,
    get_temp: unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32,
}

impl WinNvml {
    fn load() -> Option<Self> {
        let lib: Library = unsafe {
            libloading::os::windows::Library::load_with_flags(
                "nvml.dll",
                windows_sys::Win32::System::LibraryLoader::LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
            .ok()?
            .into()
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

#[derive(Default)]
struct WinSysMonState {
    cfgmgr: Option<CfgMgrApi>,
    cfgmgr_tried: bool,
    nvml: Option<WinNvml>,
    nvml_last_fail: Option<Instant>,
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

    static STATE: std::sync::Mutex<Option<WinSysMonState>> = std::sync::Mutex::new(None);
    let (gpu_temp, dgpu_asleep) = STATE
        .lock()
        .ok()
        .map(|mut guard| {
            let st = guard.get_or_insert_with(WinSysMonState::default);
            if !st.cfgmgr_tried {
                st.cfgmgr_tried = true;
                st.cfgmgr = CfgMgrApi::load();
            }
            if st
                .cfgmgr
                .as_ref()
                .is_some_and(CfgMgrApi::is_nvidia_dgpu_asleep)
            {
                st.nvml = None;
                return (None, true);
            }
            if st.nvml.is_none() {
                let retry_ok = st
                    .nvml_last_fail
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(60));
                if retry_ok {
                    st.nvml = WinNvml::load();
                    if st.nvml.is_none() {
                        st.nvml_last_fail = Some(Instant::now());
                    } else {
                        st.nvml_last_fail = None;
                    }
                }
            }
            let temp = st.nvml.as_ref().and_then(WinNvml::gpu_temp);
            (temp, false)
        })
        .unwrap_or((None, false));

    HwStatus {
        gpu_temp,
        cpu_temp: None,
        ram_pct,
        dgpu_asleep,
    }
}
