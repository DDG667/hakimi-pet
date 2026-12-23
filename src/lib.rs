pub mod core;
pub mod platform;
pub mod render;

pub use crate::core::config::{
    config_dir, init_config_dir, init_state_dir, load_config, save_config, state_dir, AppConfig,
};
pub use crate::core::i18n::Language;
pub use crate::core::mood::Mood;
pub use crate::core::pet::{PetState, StateOutcome};
pub use crate::core::status::{HwStatus, TrackInfo};
pub use crate::render::text::{
    font_config, init_font_config, try_load_font_system, FontConfig, FontSource,
};
pub use crate::render::{release_heap_to_os, Renderer};
