use crate::core::i18n::Language;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::PathBuf;

pub const AVATAR_BASE_SIZE: i32 = 136;
pub const DEFAULT_MARGIN_RIGHT: i32 = 16;
pub const DEFAULT_MARGIN_BOTTOM: i32 = 12;
pub const LONG_PRESS_MS: u64 = 220;
pub const MANUAL_POSE_GRACE_SEC: u64 = 45;
pub const HW_ALERT_COOLDOWN_SEC: u64 = 600;
pub const LATE_NIGHT_COOLDOWN_SEC: u64 = 2700;
pub const FLOAT_AMP_NORMAL: f64 = 6.0;
pub const FLOAT_AMP_STEALTH: f64 = 4.0;
pub const FLOAT_PERIOD_NORMAL: f64 = 2.8;
pub const FLOAT_PERIOD_STEALTH: f64 = 4.5;
pub const FLOAT_PERIOD_MUSIC: f64 = 1.9;
pub const BUBBLE_FADE_IN_MS: u64 = 160;
pub const BUBBLE_FADE_OUT_MS: u64 = 220;
pub const DRAG_CANCEL_DIST_PX: f64 = 10.0;
pub const TILT_PAD_X: i32 = 12;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppConfig {
    pub language: String,
    pub scale: f32,
    pub normal_opacity: f32,
    pub stealth_opacity: f32,
    pub idle_sleep_sec: u64,
    pub gpu_alert_temp: i32,
    pub ram_alert_pct: u8,
    pub pomodoro_mins: u64,
    pub auto_hide_fullscreen: bool,
    pub media_toast: bool,
    pub late_night_care: bool,
    pub animations: bool,
    pub custom_quips: Vec<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: "zh-CN".to_string(),
            scale: 1.0,
            normal_opacity: 1.0,
            stealth_opacity: 0.36,
            idle_sleep_sec: 180,
            gpu_alert_temp: 80,
            ram_alert_pct: 90,
            pomodoro_mins: 25,
            auto_hide_fullscreen: true,
            media_toast: true,
            late_night_care: true,
            animations: true,
            custom_quips: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn clamp(&mut self) {
        self.language = Language::normalize_config_spec(&self.language);
        self.scale = (self.scale.clamp(0.6, 1.8) * 100.0).round() / 100.0;
        self.normal_opacity = (self.normal_opacity.clamp(0.40, 1.0) * 100.0).round() / 100.0;
        self.stealth_opacity = (self.stealth_opacity.clamp(0.15, 0.70) * 100.0).round() / 100.0;
        self.idle_sleep_sec = self.idle_sleep_sec.clamp(30, 3600);
        self.gpu_alert_temp = self.gpu_alert_temp.clamp(55, 105);
        self.ram_alert_pct = self.ram_alert_pct.clamp(50, 99);
        self.pomodoro_mins = self.pomodoro_mins.clamp(1, 120);
    }

    pub fn avatar_size(&self) -> i32 {
        ((AVATAR_BASE_SIZE as f32) * self.scale).round().clamp(72.0, 260.0) as i32
    }

    pub fn resolved_language(&self) -> Language {
        Language::resolve(&self.language)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedPos {
    pub right: i32,
    pub bottom: i32,
}

impl Default for SavedPos {
    fn default() -> Self {
        Self {
            right: DEFAULT_MARGIN_RIGHT,
            bottom: DEFAULT_MARGIN_BOTTOM,
        }
    }
}

pub fn state_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local).join("hakimi-pet");
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            return PathBuf::from(profile)
                .join("AppData")
                .join("Local")
                .join("hakimi-pet");
        }
        return PathBuf::from(".");
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(xdg) = std::env::var("XDG_STATE_HOME") {
            if !xdg.trim().is_empty() {
                return PathBuf::from(xdg);
            }
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        PathBuf::from(home).join(".local").join("state")
    }
}

pub fn config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        state_dir()
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.trim().is_empty() {
                return PathBuf::from(xdg).join("hakimi-pet");
            }
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        PathBuf::from(home).join(".config").join("hakimi-pet")
    }
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    let Ok(raw) = fs::read_to_string(path) else {
        return AppConfig::default();
    };
    let mut cfg: AppConfig = toml::from_str(&raw).unwrap_or_default();
    cfg.clamp();
    cfg
}

pub fn save_config(cfg: &AppConfig) {
    let mut clamped = cfg.clone();
    clamped.clamp();
    let dir = config_dir();
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = config_path();
    let tmp_path = dir.join(".config.toml.tmp");
    let Ok(toml_str) = toml::to_string_pretty(&clamped) else {
        return;
    };
    if let Ok(mut file) = fs::File::create(&tmp_path) {
        if file.write_all(toml_str.as_bytes()).is_ok() && file.sync_all().is_ok() {
            let _ = fs::rename(&tmp_path, &path);
        } else {
            let _ = fs::remove_file(&tmp_path);
        }
    }
}

pub fn pos_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        state_dir().join("pos.json")
    }
    #[cfg(not(target_os = "windows"))]
    {
        state_dir().join("hakimi-pet-pos.json")
    }
}

pub fn roast_off_path() -> PathBuf {
    state_dir().join("hakimi-roast.off")
}

#[cfg(not(target_os = "windows"))]
fn current_uid() -> u32 {
    unsafe { libc::geteuid() }
}

pub fn pid_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        state_dir().join("hakimi_pet.pid")
    }
    #[cfg(not(target_os = "windows"))]
    {
        PathBuf::from(format!("/tmp/hakimi_pet_{}.pid", current_uid()))
    }
}

pub fn sock_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        PathBuf::from(r"\\.\pipe\hakimi_pet")
    }
    #[cfg(not(target_os = "windows"))]
    {
        PathBuf::from(format!("/tmp/hakimi_pet_{}.sock", current_uid()))
    }
}

pub fn log_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        state_dir().join("hakimi-pet.log")
    }
    #[cfg(not(target_os = "windows"))]
    {
        PathBuf::from(format!("/tmp/hakimi_pet_{}.log", current_uid()))
    }
}

pub fn load_saved_pos() -> SavedPos {
    let path = pos_path();
    let Ok(raw) = fs::read_to_string(path) else {
        return SavedPos::default();
    };
    serde_json::from_str::<SavedPos>(&raw).unwrap_or_default()
}

pub fn save_pos(right: i32, bottom: i32) {
    let dir = state_dir();
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = pos_path();
    let tmp_path = dir.join(".hakimi-pet-pos.json.tmp");
    let data = SavedPos { right, bottom };
    let Ok(json) = serde_json::to_string(&data) else {
        return;
    };
    if let Ok(mut file) = fs::File::create(&tmp_path) {
        if file.write_all(json.as_bytes()).is_ok() && file.sync_all().is_ok() {
            let _ = fs::rename(&tmp_path, &path);
        } else {
            let _ = fs::remove_file(&tmp_path);
        }
    }
}

pub fn is_roast_disabled() -> bool {
    roast_off_path().exists()
}

pub fn toggle_roast_disabled() -> bool {
    let path = roast_off_path();
    if path.exists() {
        let _ = fs::remove_file(&path);
        false
    } else {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::File::create(&path);
        true
    }
}

pub fn local_hour_minute() -> (u32, u32) {
    #[cfg(not(target_os = "windows"))]
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if !libc::localtime_r(&now, &mut tm).is_null() {
            return (tm.tm_hour.clamp(0, 23) as u32, tm.tm_min.clamp(0, 59) as u32);
        }
        (12, 0)
    }

    #[cfg(target_os = "windows")]
    unsafe {
        let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st);
        (st.wHour as u32, st.wMinute as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_toml_roundtrip_and_clamp() {
        let mut cfg = AppConfig {
            language: "ja_JP".to_string(),
            scale: 9.0,
            normal_opacity: 0.1,
            stealth_opacity: 0.99,
            idle_sleep_sec: 5,
            gpu_alert_temp: 150,
            ram_alert_pct: 10,
            pomodoro_mins: 0,
            auto_hide_fullscreen: false,
            media_toast: false,
            late_night_care: true,
            animations: true,
            custom_quips: vec!["测试自定义台词，喵~".to_string()],
        };
        cfg.clamp();
        assert_eq!(cfg.language, "ja");
        assert!((cfg.scale - 1.8).abs() < 0.001);
        assert!((cfg.normal_opacity - 0.40).abs() < 0.001);
        assert!((cfg.stealth_opacity - 0.70).abs() < 0.001);
        assert_eq!(cfg.idle_sleep_sec, 30);
        assert_eq!(cfg.gpu_alert_temp, 105);
        assert_eq!(cfg.ram_alert_pct, 50);
        assert_eq!(cfg.pomodoro_mins, 1);

        let serialized = toml::to_string_pretty(&cfg).unwrap();
        let parsed: AppConfig = toml::from_str(&serialized).unwrap();
        assert_eq!(parsed, cfg);
    }
}
