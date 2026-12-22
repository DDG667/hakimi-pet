pub mod core;
pub mod platform;
pub mod render;

#[cfg(not(target_os = "android"))]
pub mod cli;

#[cfg(target_os = "android")]
pub use platform::android;
