pub mod core;
pub mod render;
pub mod platform;

#[cfg(not(target_os = "android"))]
pub mod cli;

#[cfg(target_os = "android")]
pub use platform::android;
