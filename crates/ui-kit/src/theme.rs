//! Native AppKit theme translation and font/color helpers derived from [`ThemePalette`].

use objc2::rc::Retained;
use objc2_app_kit::{
    NSColor, NSFont, NSFontWeightBold, NSFontWeightMedium, NSFontWeightRegular,
    NSFontWeightSemibold,
};
use worklens_desktop_core::theme::{RgbaColor, ThemePalette};

/// Standard spacing scale (logical points).
pub mod spacing {
    pub const XS: f64 = 4.0;
    pub const SM: f64 = 8.0;
    pub const MD: f64 = 12.0;
    pub const LG: f64 = 16.0;
    pub const XL: f64 = 24.0;
}

/// Converts a platform-neutral [`RgbaColor`] into an AppKit `NSColor`.
#[must_use]
pub fn ns_color(color: RgbaColor) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(color.r, color.g, color.b, color.a)
}

/// Resolved AppKit color and font kit matching a portable [`ThemePalette`].
pub struct UiTheme {
    pub palette: ThemePalette,
    pub window_bg: Retained<NSColor>,
    pub canvas_bg: Retained<NSColor>,
    pub surface_default: Retained<NSColor>,
    pub surface_subtle: Retained<NSColor>,
    pub surface_active: Retained<NSColor>,
    pub border_subtle: Retained<NSColor>,
    pub border_default: Retained<NSColor>,
    pub text_primary: Retained<NSColor>,
    pub text_secondary: Retained<NSColor>,
    pub text_muted: Retained<NSColor>,
    pub accent: Retained<NSColor>,
    pub accent_bg: Retained<NSColor>,
    pub success: Retained<NSColor>,
    pub warning: Retained<NSColor>,
    pub destructive: Retained<NSColor>,
    pub destructive_bg: Retained<NSColor>,
}

impl UiTheme {
    #[must_use]
    pub fn from_palette(palette: ThemePalette) -> Self {
        Self {
            window_bg: ns_color(palette.window_bg),
            canvas_bg: ns_color(palette.canvas_bg),
            surface_default: ns_color(palette.surface_default),
            surface_subtle: ns_color(palette.surface_subtle),
            surface_active: ns_color(palette.surface_active),
            border_subtle: ns_color(palette.border_subtle),
            border_default: ns_color(palette.border_default),
            text_primary: ns_color(palette.text_primary),
            text_secondary: ns_color(palette.text_secondary),
            text_muted: ns_color(palette.text_muted),
            accent: ns_color(palette.accent),
            accent_bg: ns_color(palette.accent_bg),
            success: ns_color(palette.success),
            warning: ns_color(palette.warning),
            destructive: ns_color(palette.destructive),
            destructive_bg: ns_color(palette.destructive_bg),
            palette,
        }
    }

    #[must_use]
    pub fn heading_font(size: f64) -> Retained<NSFont> {
        // SAFETY: `NSFontWeightSemibold` is a valid AppKit font-weight constant.
        unsafe { NSFont::systemFontOfSize_weight(size, NSFontWeightSemibold) }
    }

    #[must_use]
    pub fn bold_font(size: f64) -> Retained<NSFont> {
        // SAFETY: `NSFontWeightBold` is a valid AppKit font-weight constant.
        unsafe { NSFont::systemFontOfSize_weight(size, NSFontWeightBold) }
    }

    #[must_use]
    pub fn medium_font(size: f64) -> Retained<NSFont> {
        // SAFETY: `NSFontWeightMedium` is a valid AppKit font-weight constant.
        unsafe { NSFont::systemFontOfSize_weight(size, NSFontWeightMedium) }
    }

    #[must_use]
    pub fn body_font(size: f64) -> Retained<NSFont> {
        // SAFETY: `NSFontWeightRegular` is a valid AppKit font-weight constant.
        unsafe { NSFont::systemFontOfSize_weight(size, NSFontWeightRegular) }
    }

    #[must_use]
    pub fn mono_font(size: f64) -> Retained<NSFont> {
        // SAFETY: `NSFontWeightRegular` is a valid AppKit font-weight constant.
        unsafe { NSFont::monospacedSystemFontOfSize_weight(size, NSFontWeightRegular) }
    }
}
