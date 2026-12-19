use tiny_skia::Color;

#[inline]
pub fn col(c: [u8; 4]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], c[3])
}

/// Tokyo Night Storm + Android 15 / Material 3 Expressive Palette
pub const SURFACE_CONTAINER: [u8; 4] = [26, 29, 44, 242]; // #1a1d2c @ 95%
pub const SURFACE_TONAL: [u8; 4] = [36, 40, 59, 245]; // #24283b
pub const SURFACE_TONAL_HOVER: [u8; 4] = [47, 53, 77, 250]; // #2f354d
pub const OUTLINE_SUBTLE: [u8; 4] = [122, 162, 247, 92]; // #7aa2f7 @ 36%

pub const PRIMARY: [u8; 4] = [122, 162, 247, 255]; // #7aa2f7
pub const PRIMARY_CONTAINER: [u8; 4] = [54, 72, 128, 225];
pub const PRIMARY_CONTAINER_HOVER: [u8; 4] = [68, 90, 156, 240];

pub const TEXT_PRIMARY: [u8; 3] = [230, 236, 255]; // #e6ecff
pub const TEXT_SECONDARY: [u8; 3] = [154, 165, 206]; // #9aa5ce

pub const BUBBLE_NORMAL_BG: [u8; 4] = [26, 29, 44, 240];
pub const BUBBLE_NORMAL_BORDER: [u8; 4] = [122, 162, 247, 178];

pub const BUBBLE_ROAST_BG: [u8; 4] = [34, 26, 48, 242];
pub const BUBBLE_ROAST_BORDER: [u8; 4] = [187, 154, 247, 200];

pub const BUBBLE_ANGRY_BG: [u8; 4] = [44, 24, 38, 244];
pub const BUBBLE_ANGRY_BORDER: [u8; 4] = [247, 118, 142, 224];

pub const SWITCH_TRACK_OFF: [u8; 4] = [54, 60, 86, 255];
pub const SWITCH_THUMB_OFF: [u8; 4] = [154, 165, 206, 255];
pub const SWITCH_TRACK_ON: [u8; 4] = PRIMARY;
pub const SWITCH_THUMB_ON: [u8; 4] = [240, 245, 255, 255];

pub const SLIDER_TRACK_BG: [u8; 4] = [50, 56, 82, 255];
pub const SLIDER_TRACK_ACTIVE: [u8; 4] = PRIMARY;
pub const SLIDER_THUMB: [u8; 4] = [204, 210, 255, 255]; // #ccd2ff
