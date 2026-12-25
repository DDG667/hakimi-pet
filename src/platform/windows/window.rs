use crate::core::ai::{
    clear_all_memory, execute_ambient_request, load_memory_store_with_gen, memory_generation,
    save_memory_store_if_gen, sync_and_load_ambient_memory, AiResult,
};
use crate::core::config::{
    config_path, is_ai_diagnose_hint_seen, is_roast_disabled, load_config, load_saved_pos,
    mark_ai_diagnose_hint_seen, save_config, save_pos, toggle_roast_disabled, DRAG_CANCEL_DIST_PX,
    LONG_PRESS_MS,
};
use crate::core::i18n::{msg_config_opened, msg_roast_toggled, msg_tray_tip, msg_welcome};
use crate::core::mood::Mood;
use crate::core::pet::{AiDialogAction, MenuAction, PetState, Rect, SliderKind, StateOutcome};
use crate::core::update::{
    check_latest_release, cleanup_stale_update_artifacts, perform_self_update, UpdateOutcome,
    UpdateStatus,
};
use crate::platform::windows::ipc::{spawn_ipc_server, IpcEvent, SingleInstanceGuard};
use crate::platform::windows::media::spawn_media_listener;
use crate::platform::windows::sysmon::query_hw_status;
use crate::platform::{HwStatus, TrackInfo};
use crate::render::text::{AiDialogHitTarget, MenuHitTarget};
use crate::render::{copy_rgba_to_bgra, Renderer};
use std::cell::RefCell;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW,
    MonitorFromWindow, ReleaseDC, ScreenToClient, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemServices::MK_CONTROL;
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    IsWindowEnabled, ReleaseCapture, SetCapture,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ChildWindowFromPointEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClassNameW, GetCursorPos, GetForegroundWindow, GetMessageW, GetWindow, GetWindowLongW,
    GetWindowRect, IsIconic, IsWindowVisible, KillTimer, LoadCursorW, LoadIconW, PostMessageW,
    PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SetCursor, SetTimer, ShowWindow,
    SystemParametersInfoW, TranslateMessage, UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW,
    CWP_SKIPDISABLED, CWP_SKIPINVISIBLE, CWP_SKIPTRANSPARENT, GWL_EXSTYLE, GWL_STYLE, GW_HWNDNEXT,
    IDC_ARROW, IDC_HAND, IDC_SIZEALL, IDI_APPLICATION, MSG, SM_CXSCREEN, SM_CYSCREEN,
    SPI_GETWORKAREA, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_APP, WM_CAPTURECHANGED, WM_DESTROY,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MOUSEHWHEEL,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_SETCURSOR, WM_TIMER, WNDCLASSEXW, WS_CAPTION,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const TIMER_ANIM: usize = 1;
const TIMER_IDLE: usize = 2;
const TIMER_LONG_PRESS: usize = 3;
const TIMER_BUBBLE: usize = 4;
const TIMER_HW: usize = 5;
const TIMER_POMODORO: usize = 6;
const TIMER_FULLSCREEN: usize = 7;
const WM_APP_IPC: u32 = WM_APP + 1;
const WM_APP_TRAY: u32 = WM_APP + 2;
const WM_APP_QUIT: u32 = WM_APP + 3;
const WM_APP_RELEASE_CAPTURE: u32 = WM_APP + 4;
const WM_APP_HIDE_WINDOW: u32 = WM_APP + 5;
const WM_APP_SHOW_WINDOW: u32 = WM_APP + 6;

enum WinMsg {
    Ipc(IpcEvent),
    Media(bool, Option<TrackInfo>),
    HwUpdated(HwStatus),
    AiCompleted(AiResult),
    UpdateChecked(UpdateStatus),
    UpdateProgress(UpdateStatus),
    PackZipImported(Result<Option<crate::core::packs::ImportedPack>, String>),
    UpdateDeferredExit,
}

struct WinApp {
    hwnd: HWND,
    ready: bool,
    taskbar_created_msg: u32,
    last_tray_toggle: Option<Instant>,
    hw_query_in_flight: Arc<AtomicBool>,
    last_hw_poll_sec: u64,
    pet: PetState,
    renderer: Renderer,
    scale: f64,
    work_area: RECT,
    rx: Receiver<WinMsg>,
    tx: Sender<WinMsg>,
    hwnd_slot: Arc<AtomicIsize>,
    last_menu_targets: Vec<MenuHitTarget>,
    last_dialog_targets: Vec<AiDialogHitTarget>,
    last_avatar_rect: Rect,
    last_bubble_rect: Option<Rect>,
    last_menu_rect: Option<Rect>,
    last_dialog_rect: Option<Rect>,
    last_win_pos: (i32, i32),
    left_pressed: bool,
    press_screen: POINT,
    prev_drag_screen: POINT,
    drag_start_margins: (i32, i32),
    moved_too_far: bool,
    hover_cursor: bool,
    pomodoro_fast: bool,
    dib_dc: HDC,
    dib_bmp: HBITMAP,
    dib_bits: *mut std::ffi::c_void,
    dib_w: i32,
    dib_h: i32,
}

impl Drop for WinApp {
    fn drop(&mut self) {
        unsafe {
            if !self.dib_bmp.is_null() {
                DeleteObject(self.dib_bmp as _);
                self.dib_bmp = std::ptr::null_mut();
            }
            if !self.dib_dc.is_null() {
                DeleteDC(self.dib_dc);
                self.dib_dc = std::ptr::null_mut();
            }
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn is_foreground_fullscreen(own_hwnd: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() || fg == own_hwnd || IsWindowVisible(fg) == 0 || IsIconic(fg) != 0 {
            return false;
        }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(fg, cls.as_mut_ptr(), cls.len() as i32);
        if n > 0 {
            let name = String::from_utf16_lossy(&cls[..n as usize]);
            if matches!(
                name.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return false;
            }
        }
        let mut rc: RECT = std::mem::zeroed();
        if GetWindowRect(fg, &mut rc) == 0 {
            return false;
        }
        let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        if mon.is_null() {
            return false;
        }
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return false;
        }
        let covers_monitor = rc.left <= mi.rcMonitor.left
            && rc.top <= mi.rcMonitor.top
            && rc.right >= mi.rcMonitor.right
            && rc.bottom >= mi.rcMonitor.bottom;
        if !covers_monitor {
            return false;
        }
        // Exclude standard captioned maximized windows (e.g. with auto-hide taskbar).
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        (style & WS_CAPTION) != WS_CAPTION
    }
}

fn get_work_area() -> RECT {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    unsafe {
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rc as *mut _ as *mut _, 0) == 0 {
            rc.right = windows_sys::Win32::UI::WindowsAndMessaging::GetSystemMetrics(SM_CXSCREEN);
            rc.bottom = windows_sys::Win32::UI::WindowsAndMessaging::GetSystemMetrics(SM_CYSCREEN);
        }
    }
    rc
}

fn add_tray_icon(hwnd: HWND, tip_text: &str) {
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_APP_TRAY;
        nid.hIcon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
        let tip = to_wide(tip_text);
        let n = tip.len().min(nid.szTip.len());
        nid.szTip[..n].copy_from_slice(&tip[..n]);
        Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn remove_tray_icon(hwnd: HWND) {
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

pub fn run_daemon() -> Result<(), String> {
    let _guard = SingleInstanceGuard::acquire()?;
    cleanup_stale_update_artifacts();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let hwnd_slot = Arc::new(AtomicIsize::new(0));
    let (tx, rx) = mpsc::channel::<WinMsg>();

    let ipc_tx = tx.clone();
    let ipc_hwnd = hwnd_slot.clone();
    spawn_ipc_server(move |ev| {
        let _ = ipc_tx.send(WinMsg::Ipc(ev));
        let h = ipc_hwnd.load(Ordering::Relaxed);
        if h != 0 {
            unsafe {
                PostMessageW(h as HWND, WM_APP_IPC, 0, 0);
            }
        }
    })?;

    let ai_tx = tx.clone();
    let media_tx = tx;
    let media_hwnd = hwnd_slot.clone();
    spawn_media_listener(move |playing, track| {
        let _ = media_tx.send(WinMsg::Media(playing, track));
        let h = media_hwnd.load(Ordering::Relaxed);
        if h != 0 {
            unsafe {
                PostMessageW(h as HWND, WM_APP_IPC, 0, 0);
            }
        }
    });

    let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let class_name = to_wide("HakimiPetWindow");
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: std::ptr::null_mut(),
        hCursor: std::ptr::null_mut(),
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: std::ptr::null_mut(),
    };
    unsafe { RegisterClassExW(&wc) };

    let saved = load_saved_pos();
    let mut config = load_config();
    let (active_pack, pack_warn) = crate::core::packs::reload_active_pack(&config.active_pack);
    config.active_pack = active_pack.id().to_string();
    crate::core::config::warn_once_if_insecure_http_key(&config.ai);
    let work_area = get_work_area();
    let mut pet = PetState::new(saved.right, saved.bottom, is_roast_disabled(), config);
    pet.autostart_enabled = crate::platform::is_autostart_enabled();
    pet.ai_diagnose_hint_seen = is_ai_diagnose_hint_seen();
    let (store, amb_gen) = sync_and_load_ambient_memory(&pet.config.ai);
    pet.load_ai_memory_store_with_gen(store, amb_gen);
    let lang = pet.lang();
    let welcome = if let Some(warn) = pack_warn {
        warn
    } else {
        active_pack
            .welcome_override(lang)
            .unwrap_or_else(|| msg_welcome(lang))
            .to_string()
    };
    pet.show_message(welcome, Mood::Paw, 6);
    let taskbar_created_msg = unsafe { RegisterWindowMessageW(to_wide("TaskbarCreated").as_ptr()) };

    let app_cell = Box::new(RefCell::new(WinApp {
        hwnd: std::ptr::null_mut(),
        ready: false,
        taskbar_created_msg,
        last_tray_toggle: None,
        hw_query_in_flight: Arc::new(AtomicBool::new(false)),
        last_hw_poll_sec: pet.config.hw_poll_sec,
        pet,
        renderer: Renderer::new_with_lang(lang),
        scale: 1.0,
        work_area,
        rx,
        tx: ai_tx,
        hwnd_slot: hwnd_slot.clone(),
        last_menu_targets: Vec::new(),
        last_dialog_targets: Vec::new(),
        last_avatar_rect: Rect::new(0, 0, 160, 142),
        last_bubble_rect: None,
        last_menu_rect: None,
        last_dialog_rect: None,
        last_win_pos: (0, 0),
        left_pressed: false,
        press_screen: POINT { x: 0, y: 0 },
        prev_drag_screen: POINT { x: 0, y: 0 },
        drag_start_margins: (saved.right, saved.bottom),
        moved_too_far: false,
        hover_cursor: false,
        pomodoro_fast: false,
        dib_dc: std::ptr::null_mut(),
        dib_bmp: std::ptr::null_mut(),
        dib_bits: std::ptr::null_mut(),
        dib_w: 0,
        dib_h: 0,
    }));

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            to_wide("HakimiPet").as_ptr(),
            WS_POPUP,
            0,
            0,
            200,
            200,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance,
            &*app_cell as *const RefCell<WinApp> as *mut _,
        )
    };
    if hwnd.is_null() {
        return Err("CreateWindowExW failed".to_string());
    }
    hwnd_slot.store(hwnd as isize, Ordering::SeqCst);
    let (tray_tip, init_anim_ms, init_hw, init_hw_poll_ms) = {
        let mut app = app_cell.borrow_mut();
        app.hwnd = hwnd;
        app.ready = true;
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        app.scale = if dpi > 0 { dpi as f64 / 96.0 } else { 1.0 };
        app.sync_work_area();
        app.render_layered();
        (
            msg_tray_tip(app.pet.lang()),
            app.pet.next_animation_delay().as_millis() as u32,
            app.pet.config.hw_monitor,
            (app.pet.config.hw_poll_sec.clamp(5, 120) * 1000) as u32,
        )
    };
    add_tray_icon(hwnd, tray_tip);
    if init_hw {
        app_cell.borrow().spawn_hw_query();
    }

    unsafe {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(hwnd, TIMER_ANIM, init_anim_ms, None);
        SetTimer(hwnd, TIMER_IDLE, 14_000, None);
        SetTimer(hwnd, TIMER_HW, init_hw_poll_ms, None);
        SetTimer(hwnd, TIMER_POMODORO, 5_000, None);
        SetTimer(hwnd, TIMER_BUBBLE, 6_000, None);
        SetTimer(hwnd, TIMER_FULLSCREEN, 1_000, None);
        PostMessageW(hwnd, WM_APP_IPC, 0, 0);
    }

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    unsafe {
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    remove_tray_icon(hwnd);
    hwnd_slot.store(0, Ordering::SeqCst);
    drop(app_cell);
    Ok(())
}

impl WinApp {
    fn sync_work_area(&mut self) {
        self.work_area = get_work_area();
        let w = ((self.work_area.right - self.work_area.left) as f64 / self.scale).round() as i32;
        let h = ((self.work_area.bottom - self.work_area.top) as f64 / self.scale).round() as i32;
        self.pet.update_screen_bounds(w, h);
    }

    fn save_config_checked(&self) {
        if let Err(e) = save_config(&self.pet.config) {
            eprintln!("[hakimi-pet] {e}");
        }
    }

    fn spawn_hw_query(&self) {
        if self
            .hw_query_in_flight
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
            .is_err()
        {
            return;
        }
        let tx = self.tx.clone();
        let hwnd_slot = self.hwnd_slot.clone();
        let flag = self.hw_query_in_flight.clone();
        let spawned = std::thread::Builder::new()
            .name("hakimi-win-hw".to_string())
            .spawn(move || {
                let hw = query_hw_status();
                flag.store(false, Ordering::Release);
                let _ = tx.send(WinMsg::HwUpdated(hw));
                let h = hwnd_slot.load(Ordering::Relaxed);
                if h != 0 {
                    unsafe {
                        PostMessageW(h as HWND, WM_APP_IPC, 0, 0);
                    }
                }
            });
        if spawned.is_err() {
            self.hw_query_in_flight.store(false, Ordering::Release);
        }
    }

    fn apply_outcome(&mut self, out: StateOutcome) {
        if out.quit {
            unsafe { PostMessageW(self.hwnd, WM_APP_QUIT, 0, 0) };
            return;
        }
        if let Some((r, b)) = out.save_pos {
            save_pos(r, b);
        }
        if self.pet.config.hw_poll_sec != self.last_hw_poll_sec {
            self.last_hw_poll_sec = self.pet.config.hw_poll_sec;
            let ms = (self.last_hw_poll_sec.clamp(5, 120) * 1000) as u32;
            unsafe {
                SetTimer(self.hwnd, TIMER_HW, ms, None);
            }
        }
        if out.save_config {
            self.save_config_checked();
        }
        if out.reload_pack {
            self.renderer.reload_pack_assets();
        }
        if out.reload_ai_memory {
            crate::core::config::warn_once_if_insecure_http_key(&self.pet.config.ai);
            let (store, gen) = sync_and_load_ambient_memory(&self.pet.config.ai);
            self.pet.load_ai_memory_store_with_gen(store, gen);
        } else if out.save_ai_memory {
            if !self.pet.config.ai.persist_context || !self.pet.config.ai.memory_enabled() {
                let (store, gen) = sync_and_load_ambient_memory(&self.pet.config.ai);
                self.pet.load_ai_memory_store_with_gen(store, gen);
            } else {
                match save_memory_store_if_gen(
                    "ambient",
                    &self.pet.ai_memory_store(),
                    self.pet.ai_ambient_gen,
                ) {
                    Ok(true) => {}
                    Ok(false) => {
                        let (amb_max_chars, amb_max_summary, amb_ratio) =
                            self.pet.config.ai.effective_context_limits("ambient");
                        let (store, gen) = load_memory_store_with_gen(
                            "ambient",
                            self.pet.config.ai.effective_memory_turns(),
                            self.pet.config.ai.memory_ttl_mins,
                            amb_max_chars,
                            amb_max_summary,
                            amb_ratio,
                        );
                        self.pet.load_ai_memory_store_with_gen(store, gen);
                    }
                    Err(e) => {
                        eprintln!("[hakimi-pet] warning: failed to save AI memory: {e}");
                    }
                }
            }
        }
        if let Some(scope) = out.clear_ai_memory {
            match scope {
                crate::core::pet::AiMemoryClearScope::Ambient => {
                    crate::core::ai::clear_memory("ambient");
                    self.pet.ai_ambient_gen = memory_generation("ambient");
                }
                crate::core::pet::AiMemoryClearScope::Chat => {
                    crate::core::ai::clear_memory("chat");
                }
                crate::core::pet::AiMemoryClearScope::All => {
                    clear_all_memory();
                    self.pet.ai_ambient_gen = memory_generation("ambient");
                }
            }
        }
        if out.mark_ai_diagnose_hint_seen {
            mark_ai_diagnose_hint_seen();
        }
        if let Some(clip) = out.copy_to_clipboard {
            if let Err(e) = crate::platform::write_clipboard_text_with_hwnd(self.hwnd, &clip) {
                if let Some(dlg) = self.pet.ai_dialog.as_mut() {
                    dlg.copied = false;
                    dlg.cmd_copied = false;
                    dlg.status_hint = Some(format!("❌ {e}"));
                } else {
                    let msg_out = self.pet.show_message(format!("❌ {e}"), Mood::Sweat, 4);
                    self.apply_outcome(msg_out);
                }
            }
        }
        if let Some(url) = out.open_url {
            let _ = crate::platform::open_url(&url);
        }
        if out.check_update {
            let upd_tx = self.tx.clone();
            let upd_hwnd = self.hwnd_slot.clone();
            let _ = std::thread::Builder::new()
                .name("hakimi-update".to_string())
                .spawn(move || {
                    let status = check_latest_release();
                    let _ = upd_tx.send(WinMsg::UpdateChecked(status));
                    let h = upd_hwnd.load(Ordering::Relaxed);
                    if h != 0 {
                        unsafe {
                            PostMessageW(h as HWND, WM_APP_IPC, 0, 0);
                        }
                    }
                });
        }
        if out.install_update {
            let upd_tx = self.tx.clone();
            let upd_hwnd = self.hwnd_slot.clone();
            let _ = std::thread::Builder::new()
                .name("hakimi-updater".to_string())
                .spawn(move || {
                    let tx_stage = upd_tx.clone();
                    let hwnd_stage = upd_hwnd.clone();
                    let send_msg = |msg: WinMsg| {
                        let _ = tx_stage.send(msg);
                        let h = hwnd_stage.load(Ordering::Relaxed);
                        if h != 0 {
                            unsafe {
                                PostMessageW(h as HWND, WM_APP_IPC, 0, 0);
                            }
                        }
                    };
                    match perform_self_update(|st| send_msg(WinMsg::UpdateProgress(st)), true) {
                        Ok(UpdateOutcome::AlreadyUpToDate { latest }) => {
                            send_msg(WinMsg::UpdateChecked(UpdateStatus::UpToDate { latest }));
                        }
                        Ok(UpdateOutcome::UpdatedAndRestarting { mode, .. }) => {
                            if mode == crate::core::update::ReplaceMode::DeferredHelperExit {
                                send_msg(WinMsg::UpdateDeferredExit);
                            }
                        }
                        Err(e) => {
                            send_msg(WinMsg::UpdateProgress(UpdateStatus::Error(e)));
                        }
                    }
                });
        }
        if out.refresh_autostart {
            let actual = crate::platform::is_autostart_enabled();
            if self.pet.autostart_enabled != actual {
                self.pet.autostart_enabled = actual;
                self.render_layered();
            }
        }
        if let Some(target) = out.set_autostart {
            let res = crate::platform::set_autostart_enabled(target);
            let actual = crate::platform::is_autostart_enabled();
            let r_out = self.pet.on_autostart_result(actual, res);
            self.apply_outcome(r_out);
        }
        if out.toggle_roast {
            self.pet.roast_disabled = toggle_roast_disabled();
            let msg = msg_roast_toggled(self.pet.lang(), self.pet.roast_disabled);
            let mood = if self.pet.roast_disabled {
                Mood::Sleepy
            } else {
                Mood::Sparkle
            };
            let msg_out = self.pet.show_message(msg, mood, 4);
            self.apply_outcome(msg_out);
        }
        if out.paste_ai_clipboard {
            let clip = crate::platform::read_clipboard_text();
            let res_out = self.pet.apply_clipboard_ai_text(clip);
            self.apply_outcome(res_out);
        }
        if out.paste_ai_model_clipboard {
            let clip = crate::platform::read_clipboard_text();
            let res_out = self.pet.apply_clipboard_ai_model(clip);
            self.apply_outcome(res_out);
        }
        if out.follow_up_ai_clipboard {
            let clip = crate::platform::read_clipboard_text();
            let res_out = self.pet.apply_clipboard_ai_followup(clip);
            self.apply_outcome(res_out);
        }
        if out.open_config_file {
            self.save_config_checked();
            let path = config_path();
            let msg_out = match crate::platform::open_config_file(&path) {
                Ok(()) => self
                    .pet
                    .show_message(msg_config_opened(self.pet.lang()), Mood::Peace, 5),
                Err(e) => self
                    .pet
                    .show_message(format!("open config failed: {e}"), Mood::Sweat, 5),
            };
            self.apply_outcome(msg_out);
        }
        if out.import_pack_zip {
            let tx = self.tx.clone();
            let hwnd_slot = self.hwnd_slot.clone();
            let title = crate::core::i18n::msg_pack_picker_title(self.pet.lang()).to_string();
            let _ = std::thread::Builder::new()
                .name("hakimi-pack-import".to_string())
                .spawn(move || {
                    let res = match crate::platform::pick_zip_file(&title) {
                        Ok(Some(path)) => crate::core::packs::import_pack_from_zip(&path).map(Some),
                        Ok(None) => Ok(None),
                        Err(e) => Err(e),
                    };
                    let _ = tx.send(WinMsg::PackZipImported(res));
                    let h = hwnd_slot.load(Ordering::Relaxed);
                    if h != 0 {
                        unsafe {
                            PostMessageW(h as HWND, WM_APP_IPC, 0, 0);
                        }
                    }
                });
        }
        if out.cancel_bubble_timer {
            unsafe { KillTimer(self.hwnd, TIMER_BUBBLE) };
        }
        if let Some(dur) = out.bubble_timeout {
            unsafe { SetTimer(self.hwnd, TIMER_BUBBLE, dur.as_millis() as u32, None) };
        }
        if self.pet.pomodoro_end.is_some() && !self.pomodoro_fast {
            self.pomodoro_fast = true;
            unsafe { SetTimer(self.hwnd, TIMER_POMODORO, 1_000, None) };
        }
        if let Some(req) = out.ai_request {
            let ai_tx = self.tx.clone();
            let ai_hwnd = self.hwnd_slot.clone();
            let _ = std::thread::Builder::new()
                .name("hakimi-ai".to_string())
                .spawn(move || {
                    let res = execute_ambient_request(req);
                    let _ = ai_tx.send(WinMsg::AiCompleted(res));
                    let h = ai_hwnd.load(Ordering::Relaxed);
                    if h != 0 {
                        unsafe {
                            PostMessageW(h as HWND, WM_APP_IPC, 0, 0);
                        }
                    }
                });
        }
        if out.needs_redraw {
            self.render_layered();
            unsafe {
                SetTimer(
                    self.hwnd,
                    TIMER_ANIM,
                    self.pet.next_animation_delay().as_millis() as u32,
                    None,
                );
            }
        }
    }

    fn hit_menu_target(&self, lx: f64, ly: f64) -> Option<(usize, &MenuHitTarget, f32)> {
        let mr = self.last_menu_rect?;
        if !mr.contains(lx, ly) {
            return None;
        }
        let mx = lx - mr.x as f64;
        let my = ly - mr.y as f64;
        for (idx, t) in self.last_menu_targets.iter().enumerate() {
            match t {
                MenuHitTarget::Click { rect, .. } if rect.contains(mx, my) => {
                    return Some((idx, t, 0.0));
                }
                MenuHitTarget::Slider {
                    rect, track_rect, ..
                } if rect.contains(mx, my) => {
                    let ratio = ((mx - track_rect.x as f64) / track_rect.w.max(1) as f64)
                        .clamp(0.0, 1.0) as f32;
                    return Some((idx, t, ratio));
                }
                _ => {}
            }
        }
        None
    }

    fn hit_dialog_target(&self, lx: f64, ly: f64) -> Option<(usize, AiDialogAction)> {
        let dr = self.last_dialog_rect?;
        if !dr.contains(lx, ly) {
            return None;
        }
        let dx = lx - dr.x as f64;
        let dy = ly - dr.y as f64;
        for (idx, t) in self.last_dialog_targets.iter().enumerate() {
            if t.rect.contains(dx, dy) {
                return Some((idx, t.action));
            }
        }
        None
    }

    fn render_layered(&mut self) {
        if self.pet.is_hidden() {
            self.left_pressed = false;
            self.moved_too_far = false;
            unsafe {
                KillTimer(self.hwnd, TIMER_LONG_PRESS);
                PostMessageW(self.hwnd, WM_APP_RELEASE_CAPTURE, 0, 0);
                PostMessageW(self.hwnd, WM_APP_HIDE_WINDOW, 0, 0);
            }
            return;
        }
        let frame = self.renderer.compute_frame_layout(&self.pet, self.scale);
        if let Some(dlg) = self.pet.ai_dialog.as_mut() {
            dlg.max_scroll_y = frame.dialog_max_scroll_y;
            dlg.scroll_y = dlg.scroll_y.clamp(0, dlg.max_scroll_y);
        }
        let float_px = self.pet.current_float_px();
        let rgba = self
            .renderer
            .render_frame(&self.pet, &frame, self.scale, float_px);

        let w = frame.phys_w as i32;
        let h = frame.phys_h as i32;

        let win_x = self.work_area.right
            - ((frame.layout.eff_margin_right as f64) * self.scale).round() as i32
            - w;
        let win_y = self.work_area.bottom
            - ((frame.layout.eff_margin_bottom as f64) * self.scale).round() as i32
            - h;

        unsafe {
            let screen_dc = GetDC(std::ptr::null_mut());
            if self.dib_dc.is_null() {
                self.dib_dc = CreateCompatibleDC(screen_dc);
            }
            if !self.dib_dc.is_null()
                && (self.dib_bmp.is_null()
                    || self.dib_bits.is_null()
                    || self.dib_w != w
                    || self.dib_h != h)
            {
                if !self.dib_bmp.is_null() {
                    DeleteObject(self.dib_bmp as _);
                    self.dib_bmp = std::ptr::null_mut();
                    self.dib_bits = std::ptr::null_mut();
                }
                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w,
                        biHeight: -h,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB,
                        biSizeImage: 0,
                        biXPelsPerMeter: 0,
                        biYPelsPerMeter: 0,
                        biClrUsed: 0,
                        biClrImportant: 0,
                    },
                    bmiColors: [std::mem::zeroed(); 1],
                };
                let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
                let hbmp = CreateDIBSection(
                    self.dib_dc,
                    &bmi,
                    DIB_RGB_COLORS,
                    &mut bits,
                    std::ptr::null_mut(),
                    0,
                );
                if !hbmp.is_null() && !bits.is_null() {
                    self.dib_bmp = hbmp;
                    self.dib_bits = bits;
                    self.dib_w = w;
                    self.dib_h = h;
                } else if !hbmp.is_null() {
                    DeleteObject(hbmp as _);
                }
            }
            if !self.dib_dc.is_null() && !self.dib_bmp.is_null() && !self.dib_bits.is_null() {
                let dst = std::slice::from_raw_parts_mut(self.dib_bits as *mut u8, rgba.len());
                copy_rgba_to_bgra(rgba, dst);

                let old = SelectObject(self.dib_dc, self.dib_bmp as _);
                let pt_dst = POINT { x: win_x, y: win_y };
                let pt_src = POINT { x: 0, y: 0 };
                let sz = SIZE { cx: w, cy: h };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                UpdateLayeredWindow(
                    self.hwnd,
                    screen_dc,
                    &pt_dst,
                    &sz,
                    self.dib_dc,
                    &pt_src,
                    0,
                    &blend,
                    ULW_ALPHA,
                );
                SelectObject(self.dib_dc, old);
            }
            ReleaseDC(std::ptr::null_mut(), screen_dc);
            if IsWindowVisible(self.hwnd) == 0 {
                PostMessageW(self.hwnd, WM_APP_SHOW_WINDOW, 0, 0);
            }
        }

        self.last_menu_targets = frame.menu_targets;
        self.last_dialog_targets = frame.dialog_targets;
        self.last_avatar_rect = frame.layout.avatar_rect;
        self.last_bubble_rect = frame.layout.bubble_rect;
        self.last_menu_rect = frame.layout.menu_rect;
        self.last_dialog_rect = frame.layout.dialog_rect;
        self.last_win_pos = (win_x, win_y);
    }

    fn drain_channel(&mut self) {
        if !self.ready {
            return;
        }
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                WinMsg::Ipc(IpcEvent::Request { req, reply_tx }) => {
                    let (out, reply) = self.pet.handle_ipc(req);
                    if let (Some(tx), Some(body)) = (reply_tx, reply) {
                        let _ = tx.send(body);
                    }
                    self.apply_outcome(out);
                }
                WinMsg::Media(playing, track) => {
                    let out = self.pet.on_media_state(playing, track);
                    self.apply_outcome(out);
                }
                WinMsg::HwUpdated(hw) => {
                    let out = self.pet.on_hw_updated(hw);
                    self.apply_outcome(out);
                }
                WinMsg::AiCompleted(res) => {
                    let out = self.pet.on_ai_result(res);
                    self.apply_outcome(out);
                }
                WinMsg::UpdateChecked(status) => {
                    let out = self.pet.on_update_checked(status);
                    self.apply_outcome(out);
                }
                WinMsg::UpdateProgress(status) => {
                    let out = self.pet.on_update_progress(status);
                    self.apply_outcome(out);
                }
                WinMsg::PackZipImported(result) => {
                    let out = self.pet.on_pack_zip_imported(result);
                    self.apply_outcome(out);
                }
                WinMsg::UpdateDeferredExit => {
                    unsafe { PostMessageW(self.hwnd, WM_APP_QUIT, 0, 0) };
                }
            }
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == windows_sys::Win32::UI::WindowsAndMessaging::WM_NCCREATE {
        let cs = &*(lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
        windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
            hwnd,
            windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            cs.lpCreateParams as isize,
        );
        return 1;
    }

    let ptr = windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
        hwnd,
        windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
    ) as *const RefCell<WinApp>;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let cell = &*ptr;

    // Handle deferred re-entrant Win32 calls with NO RefMut borrow active.
    match msg {
        WM_APP_QUIT => {
            DestroyWindow(hwnd);
            return 0;
        }
        WM_APP_RELEASE_CAPTURE => {
            ReleaseCapture();
            return 0;
        }
        WM_APP_HIDE_WINDOW => {
            ShowWindow(hwnd, SW_HIDE);
            return 0;
        }
        WM_APP_SHOW_WINDOW => {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            return 0;
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }

    if msg == WM_LBUTTONUP {
        let (was_slider, was_dragging, was_pressed, moved_too_far) = {
            let Ok(mut app) = cell.try_borrow_mut() else {
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            };
            app.drain_channel();
            KillTimer(hwnd, TIMER_LONG_PRESS);
            let was_slider = app.pet.active_slider.take().is_some();
            if was_slider {
                app.save_config_checked();
            }
            let was_dragging = app.pet.dragging;
            let was_pressed = app.left_pressed;
            let moved_too_far = app.moved_too_far;
            app.left_pressed = false;
            (was_slider, was_dragging, was_pressed, moved_too_far)
        };
        ReleaseCapture();
        if !was_slider {
            if let Ok(mut app) = cell.try_borrow_mut() {
                if was_dragging {
                    let out = app.pet.end_drag();
                    app.apply_outcome(out);
                } else if was_pressed && !moved_too_far && !app.pet.stealth {
                    if app.pet.config.hw_monitor {
                        app.spawn_hw_query();
                    }
                    let out = app.pet.short_click();
                    app.apply_outcome(out);
                }
            }
        }
        return 0;
    }

    let Ok(mut app) = cell.try_borrow_mut() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    app.drain_channel();

    if app.taskbar_created_msg != 0 && msg == app.taskbar_created_msg {
        let tip = msg_tray_tip(app.pet.lang());
        add_tray_icon(hwnd, tip);
        return 0;
    }

    let lx = ((lparam & 0xffff) as i16 as f64) / app.scale;
    let ly = (((lparam >> 16) & 0xffff) as i16 as f64) / app.scale;

    match msg {
        WM_TIMER => match wparam {
            TIMER_ANIM => {
                if app.pet.advance_animation() && !app.pet.dragging {
                    app.render_layered();
                }
                SetTimer(
                    hwnd,
                    TIMER_ANIM,
                    app.pet.next_animation_delay().as_millis() as u32,
                    None,
                );
                0
            }
            TIMER_IDLE => {
                let out = app.pet.on_idle_tick();
                app.apply_outcome(out);
                0
            }
            TIMER_HW => {
                if app.pet.config.hw_monitor {
                    app.spawn_hw_query();
                }
                0
            }
            TIMER_POMODORO => {
                let out = app.pet.check_timers_tick();
                app.apply_outcome(out);
                if app.pet.menu_open && app.pet.pomodoro_remaining_secs().is_some() {
                    app.render_layered();
                }
                app.pomodoro_fast = app.pet.pomodoro_end.is_some();
                let next_ms = if app.pomodoro_fast { 1_000 } else { 15_000 };
                SetTimer(hwnd, TIMER_POMODORO, next_ms, None);
                0
            }
            TIMER_BUBBLE => {
                KillTimer(hwnd, TIMER_BUBBLE);
                let out = app.pet.on_bubble_timeout();
                app.apply_outcome(out);
                0
            }
            TIMER_LONG_PRESS => {
                KillTimer(hwnd, TIMER_LONG_PRESS);
                if PetState::can_enter_long_press_drag(
                    app.left_pressed,
                    app.pet.dragging,
                    app.pet.is_hidden(),
                ) {
                    app.moved_too_far = true;
                    let mut cur = POINT { x: 0, y: 0 };
                    if GetCursorPos(&mut cur) != 0 {
                        app.press_screen = cur;
                        app.prev_drag_screen = cur;
                    }
                    app.drag_start_margins = (app.pet.margin_right, app.pet.margin_bottom);
                    let out = app.pet.enter_drag();
                    app.apply_outcome(out);
                }
                0
            }
            TIMER_FULLSCREEN => {
                let is_fs = is_foreground_fullscreen(hwnd);
                let out = app.pet.on_fullscreen_changed(is_fs);
                app.apply_outcome(out);
                0
            }
            _ => 0,
        },
        WM_SETCURSOR => {
            let cursor_id = if app.pet.dragging {
                IDC_SIZEALL
            } else if app.hover_cursor {
                IDC_HAND
            } else {
                IDC_ARROW
            };
            SetCursor(LoadCursorW(std::ptr::null_mut(), cursor_id));
            1
        }
        WM_LBUTTONDOWN => {
            if app.pet.is_hidden() {
                return 0;
            }
            if app.pet.menu_open {
                enum WinHit {
                    Action(MenuAction),
                    Slider(SliderKind, f32),
                    InsidePadding,
                    Outside,
                }
                let in_menu = app.last_menu_rect.is_some_and(|r| r.contains(lx, ly));
                let hit = match app.hit_menu_target(lx, ly) {
                    Some((_, MenuHitTarget::Click { action, .. }, _)) => WinHit::Action(*action),
                    Some((_, MenuHitTarget::Slider { kind, .. }, ratio)) => {
                        WinHit::Slider(*kind, ratio)
                    }
                    None if in_menu => WinHit::InsidePadding,
                    None => WinHit::Outside,
                };
                match hit {
                    WinHit::Action(act) => {
                        let out = app.pet.execute_menu_action(act);
                        app.apply_outcome(out);
                    }
                    WinHit::Slider(kind, ratio) => {
                        app.pet.active_slider = Some(kind);
                        SetCapture(hwnd);
                        let out = app.pet.apply_slider_value(kind, ratio);
                        app.apply_outcome(out);
                    }
                    WinHit::InsidePadding => {}
                    WinHit::Outside => {
                        let out = app.pet.dismiss_menu();
                        app.apply_outcome(out);
                    }
                }
                return 0;
            }
            if app.pet.ai_dialog.is_some()
                && app.last_dialog_rect.is_some_and(|dr| dr.contains(lx, ly))
            {
                if let Some((_, action)) = app.hit_dialog_target(lx, ly) {
                    let out = app.pet.execute_ai_dialog_action(action);
                    app.apply_outcome(out);
                }
                return 0;
            }
            if let Some(br) = app.last_bubble_rect {
                if br.contains(lx, ly) {
                    let out = app.pet.on_bubble_click();
                    app.apply_outcome(out);
                    return 0;
                }
            }
            if app.last_avatar_rect.contains(lx, ly) {
                app.left_pressed = true;
                app.moved_too_far = false;
                GetCursorPos(&mut app.press_screen);
                app.prev_drag_screen = app.press_screen;
                app.drag_start_margins = (app.pet.margin_right, app.pet.margin_bottom);
                SetCapture(hwnd);
                SetTimer(hwnd, TIMER_LONG_PRESS, LONG_PRESS_MS as u32, None);
            }
            0
        }
        WM_MOUSEMOVE => {
            if let Some(kind) = app.pet.active_slider {
                if let Some(mr) = app.last_menu_rect {
                    for t in &app.last_menu_targets {
                        if let MenuHitTarget::Slider {
                            track_rect,
                            kind: k,
                            ..
                        } = t
                        {
                            if *k == kind {
                                let mx = lx - mr.x as f64;
                                let ratio =
                                    ((mx - track_rect.x as f64) / track_rect.w.max(1) as f64)
                                        .clamp(0.0, 1.0) as f32;
                                let out = app.pet.apply_slider_value(kind, ratio);
                                app.apply_outcome(out);
                                break;
                            }
                        }
                    }
                }
                return 0;
            }

            if app.pet.dragging {
                let mut cur = POINT { x: 0, y: 0 };
                GetCursorPos(&mut cur);
                let total_dx = ((cur.x - app.press_screen.x) as f64 / app.scale).round() as i32;
                let total_dy = ((cur.y - app.press_screen.y) as f64 / app.scale).round() as i32;
                let step_dx = (cur.x - app.prev_drag_screen.x) as f64 / app.scale;
                app.prev_drag_screen = cur;
                app.pet.margin_right = app.drag_start_margins.0 - total_dx;
                app.pet.margin_bottom = app.drag_start_margins.1 - total_dy;
                app.pet.clamp_margins();
                app.pet.update_drag_tilt(step_dx);
                app.render_layered();
            } else if app.left_pressed {
                let mut cur = POINT { x: 0, y: 0 };
                GetCursorPos(&mut cur);
                let dist = (((cur.x - app.press_screen.x) as f64 / app.scale).powi(2)
                    + ((cur.y - app.press_screen.y) as f64 / app.scale).powi(2))
                .sqrt();
                if PetState::can_start_motion_drag(
                    app.left_pressed,
                    app.pet.dragging,
                    app.pet.is_hidden(),
                    dist,
                    DRAG_CANCEL_DIST_PX,
                ) {
                    KillTimer(hwnd, TIMER_LONG_PRESS);
                    app.moved_too_far = true;
                    let out = app.pet.enter_drag();
                    app.apply_outcome(out);
                    let total_dx = ((cur.x - app.press_screen.x) as f64 / app.scale).round() as i32;
                    let total_dy = ((cur.y - app.press_screen.y) as f64 / app.scale).round() as i32;
                    let step_dx = (cur.x - app.prev_drag_screen.x) as f64 / app.scale;
                    app.prev_drag_screen = cur;
                    app.pet.margin_right = app.drag_start_margins.0 - total_dx;
                    app.pet.margin_bottom = app.drag_start_margins.1 - total_dy;
                    app.pet.clamp_margins();
                    app.pet.update_drag_tilt(step_dx);
                    app.render_layered();
                }
            } else if app.pet.menu_open {
                let hit = app.hit_menu_target(lx, ly).map(|(i, _, _)| i);
                app.hover_cursor = hit.is_some();
                if hit != app.pet.menu_hover {
                    app.pet.menu_hover = hit;
                    app.render_layered();
                }
            } else if app.pet.ai_dialog.is_some() {
                let hit = app.hit_dialog_target(lx, ly).map(|(i, _)| i);
                app.hover_cursor = hit.is_some();
                if hit != app.pet.ai_dialog_hover {
                    app.pet.ai_dialog_hover = hit;
                    app.render_layered();
                }
            } else {
                app.hover_cursor = app.pet.bubble_is_actionable()
                    && app.last_bubble_rect.is_some_and(|br| br.contains(lx, ly));
            }
            0
        }
        WM_CAPTURECHANGED => {
            KillTimer(hwnd, TIMER_LONG_PRESS);
            app.left_pressed = false;
            if app.pet.active_slider.take().is_some() {
                app.save_config_checked();
            }
            if app.pet.dragging {
                let out = app.pet.end_drag();
                app.apply_outcome(out);
            }
            0
        }
        WM_RBUTTONDOWN => {
            if app.pet.is_hidden() {
                return 0;
            }
            let out = app.pet.right_click();
            app.apply_outcome(out);
            0
        }
        WM_MBUTTONDOWN => {
            if app.pet.is_hidden() {
                return 0;
            }
            if !app.pet.stealth {
                let out = app.pet.hide_bubble();
                app.apply_outcome(out);
            }
            0
        }
        WM_MOUSEWHEEL => {
            let keys = (wparam & 0xffff) as u32;
            let wheel_delta = ((wparam >> 16) as i16) as f32;
            let sx = (lparam & 0xffff) as i16 as i32;
            let sy = ((lparam >> 16) & 0xffff) as i16 as i32;
            let mlx = (sx - app.last_win_pos.0) as f64 / app.scale;
            let mly = (sy - app.last_win_pos.1) as f64 / app.scale;

            if !app.pet.menu_open
                && app
                    .pet
                    .ai_dialog
                    .as_ref()
                    .is_some_and(|d| d.max_scroll_y > 0)
                && app.last_dialog_rect.is_some_and(|dr| dr.contains(mlx, mly))
                && wheel_delta.abs() > 0.0
            {
                let step_px = -(wheel_delta / 120.0 * 36.0).round() as i32;
                if app.pet.scroll_ai_dialog(step_px) {
                    app.render_layered();
                }
            } else if (keys & MK_CONTROL) != 0 && !app.pet.stealth {
                let step = if wheel_delta > 0.0 { 0.05 } else { -0.05 };
                let out = app.pet.adjust_scale(step);
                app.apply_outcome(out);
            } else if app.pet.menu_open && wheel_delta.abs() > 0.0 {
                let up = wheel_delta > 0.0;
                enum WinWheelHit {
                    Slider(SliderKind),
                    Action(MenuAction),
                }
                let hit = match app.hit_menu_target(mlx, mly) {
                    Some((_, MenuHitTarget::Slider { kind, .. }, _)) => {
                        Some(WinWheelHit::Slider(*kind))
                    }
                    Some((_, MenuHitTarget::Click { action, .. }, _)) => match action {
                        MenuAction::OpenAiProviders => Some(WinWheelHit::Action(if up {
                            MenuAction::CycleAiProviderPrev
                        } else {
                            MenuAction::CycleAiProvider
                        })),
                        MenuAction::OpenAiFormats => Some(WinWheelHit::Action(if up {
                            MenuAction::CycleAiFormatPrev
                        } else {
                            MenuAction::CycleAiFormat
                        })),
                        MenuAction::OpenAiModels => Some(WinWheelHit::Action(if up {
                            MenuAction::CycleAiModelPrev
                        } else {
                            MenuAction::CycleAiModel
                        })),
                        MenuAction::OpenAiMemory => Some(WinWheelHit::Action(if up {
                            MenuAction::CycleAiMemoryTurnsPrev
                        } else {
                            MenuAction::CycleAiMemoryTurns
                        })),
                        _ => None,
                    },
                    None => None,
                };
                match hit {
                    Some(WinWheelHit::Slider(kind)) => {
                        let step = if up { 0.04 } else { -0.04 };
                        let cur_ratio = app.pet.slider_ratio(kind);
                        let mut out = app.pet.apply_slider_value(kind, cur_ratio + step);
                        out.save_config = true;
                        app.apply_outcome(out);
                    }
                    Some(WinWheelHit::Action(act)) => {
                        let out = app.pet.execute_menu_action(act);
                        app.apply_outcome(out);
                    }
                    None => {}
                }
            } else if !app.pet.menu_open {
                forward_wheel_to_window_below(hwnd, sx, sy, WM_MOUSEWHEEL, wparam, lparam);
            }
            0
        }
        WM_MOUSEHWHEEL => {
            if !app.pet.menu_open {
                let sx = (lparam & 0xffff) as i16 as i32;
                let sy = ((lparam >> 16) & 0xffff) as i16 as i32;
                forward_wheel_to_window_below(hwnd, sx, sy, WM_MOUSEHWHEEL, wparam, lparam);
            }
            0
        }
        WM_APP_TRAY => {
            let sub_msg = lparam as u32;
            if sub_msg == WM_RBUTTONUP_CODE || sub_msg == WM_LBUTTONUP {
                let ready = app
                    .last_tray_toggle
                    .is_none_or(|t| t.elapsed() >= Duration::from_millis(300));
                if ready {
                    app.last_tray_toggle = Some(Instant::now());
                    let out = app.pet.right_click();
                    app.apply_outcome(out);
                }
            }
            0
        }
        WM_DPICHANGED => {
            let dpi = (wparam & 0xffff) as f64;
            if dpi > 0.0 {
                app.scale = dpi / 96.0;
            }
            app.sync_work_area();
            app.render_layered();
            0
        }
        WM_DISPLAYCHANGE => {
            app.sync_work_area();
            app.render_layered();
            0
        }
        WM_APP_IPC => {
            app.drain_channel();
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

const WM_RBUTTONUP_CODE: u32 = 0x0205;

unsafe fn forward_wheel_to_window_below(
    self_hwnd: HWND,
    sx: i32,
    sy: i32,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) {
    let mut cur = GetWindow(self_hwnd, GW_HWNDNEXT);
    while !cur.is_null() {
        if IsWindowVisible(cur) != 0
            && IsWindowEnabled(cur) != 0
            && IsIconic(cur) == 0
            && (GetWindowLongW(cur, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT) == 0
        {
            let mut r = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetWindowRect(cur, &mut r) != 0
                && sx >= r.left
                && sx < r.right
                && sy >= r.top
                && sy < r.bottom
            {
                let mut target = cur;
                for _ in 0..16 {
                    let mut pt = POINT { x: sx, y: sy };
                    if ScreenToClient(target, &mut pt) == 0 {
                        break;
                    }
                    let child = ChildWindowFromPointEx(
                        target,
                        pt,
                        CWP_SKIPINVISIBLE | CWP_SKIPDISABLED | CWP_SKIPTRANSPARENT,
                    );
                    if child.is_null() || child == target {
                        break;
                    }
                    target = child;
                }
                PostMessageW(target, msg, wparam, lparam);
                break;
            }
        }
        cur = GetWindow(cur, GW_HWNDNEXT);
    }
}
