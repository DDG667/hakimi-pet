/// Callbacks from the Rust core to the Android shell (implemented via JNI on device,
/// or a mock in host unit tests).
pub trait Host: Send + Sync {
    /// Ask Kotlin to open the text input dialog. kind: 0 = API key/URL, 1 = model, 2 = follow-up.
    fn request_clipboard_input(&self, kind: i32);
    /// Write text to the system clipboard; returns false on failure.
    fn write_clipboard(&self, text: &str) -> bool;
    /// Open an http(s) URL in the system browser.
    fn open_url(&self, url: &str);
    /// Show/notify the config file path.
    fn notify_config_path(&self, path: &str);
    /// Stop the foreground pet service.
    fn stop_service(&self);
    /// Whether boot autostart is enabled in Android preferences.
    fn is_autostart_enabled(&self) -> bool;
    /// Update Android boot autostart preference; returns true on success.
    fn set_autostart_enabled(&self, enabled: bool) -> bool;
}

#[cfg(target_os = "android")]
pub fn write_clipboard_text(text: &str) -> Result<(), String> {
    if super::jni_bridge::call_write_clipboard(text) {
        Ok(())
    } else {
        Err("clipboard write failed".to_string())
    }
}

#[cfg(target_os = "android")]
pub fn open_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("refused to open non-http(s) URL".to_string());
    }
    super::jni_bridge::call_open_url(url);
    Ok(())
}

#[cfg(target_os = "android")]
pub fn open_config_file(path: &std::path::Path) -> Result<(), String> {
    super::jni_bridge::call_notify_config_path(&path.to_string_lossy());
    Ok(())
}
