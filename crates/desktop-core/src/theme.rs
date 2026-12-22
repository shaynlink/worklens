//! Semantic Light/Dark theme tokens aligned with Worklens design specifications.

use serde::{Deserialize, Serialize};

/// User-selected appearance preference persisted via LiliaDB (`preferences_set`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    #[must_use]
    pub fn from_preference(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

/// Platform-neutral sRGB color with alpha channel `[0.0, 1.0]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RgbaColor {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl RgbaColor {
    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::rgba(r, g, b, 255)
    }

    #[must_use]
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: r as f64 / 255.0,
            g: g as f64 / 255.0,
            b: b as f64 / 255.0,
            a: a as f64 / 255.0,
        }
    }
}

/// Architecture component palette entry (service, lib, ci, tool, module, package, dependency).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ComponentHue {
    pub background: RgbaColor,
    pub foreground: RgbaColor,
    pub border: RgbaColor,
}

/// Resolved semantic color palette for a light or dark frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub window_bg: RgbaColor,
    pub canvas_bg: RgbaColor,
    pub surface_default: RgbaColor,
    pub surface_subtle: RgbaColor,
    pub surface_active: RgbaColor,
    pub sidebar_bg: RgbaColor,
    pub border_subtle: RgbaColor,
    pub border_default: RgbaColor,
    pub text_primary: RgbaColor,
    pub text_secondary: RgbaColor,
    pub text_muted: RgbaColor,
    pub accent: RgbaColor,
    pub accent_bg: RgbaColor,
    pub success: RgbaColor,
    pub warning: RgbaColor,
    pub destructive: RgbaColor,
    pub destructive_bg: RgbaColor,
}

impl ThemePalette {
    #[must_use]
    pub const fn for_appearance(is_dark: bool) -> Self {
        if is_dark { Self::dark() } else { Self::light() }
    }

    #[must_use]
    pub const fn light() -> Self {
        Self {
            is_dark: false,
            window_bg: RgbaColor::rgb(0xff, 0xff, 0xff),
            canvas_bg: RgbaColor::rgb(0xfa, 0xfa, 0xfa),
            surface_default: RgbaColor::rgb(0xff, 0xff, 0xff),
            surface_subtle: RgbaColor::rgb(0xf4, 0xf4, 0xf5),
            surface_active: RgbaColor::rgb(0xe4, 0xe4, 0xe7),
            sidebar_bg: RgbaColor::rgba(0xf5, 0xf5, 0xf8, 235),
            border_subtle: RgbaColor::rgb(0xe4, 0xe4, 0xe7),
            border_default: RgbaColor::rgb(0xd4, 0xd4, 0xd8),
            text_primary: RgbaColor::rgb(0x18, 0x18, 0x1b),
            text_secondary: RgbaColor::rgb(0x52, 0x52, 0x5b),
            text_muted: RgbaColor::rgb(0x71, 0x71, 0x7a),
            accent: RgbaColor::rgb(0x00, 0x7a, 0xff),
            accent_bg: RgbaColor::rgb(0xea, 0xf3, 0xff),
            success: RgbaColor::rgb(0x05, 0x96, 0x69),
            warning: RgbaColor::rgb(0xb4, 0x53, 0x09),
            destructive: RgbaColor::rgb(0xb9, 0x3b, 0x34),
            destructive_bg: RgbaColor::rgb(0xff, 0xf1, 0xf2),
        }
    }

    #[must_use]
    pub const fn dark() -> Self {
        Self {
            is_dark: true,
            window_bg: RgbaColor::rgb(0x14, 0x15, 0x18),
            canvas_bg: RgbaColor::rgb(0x14, 0x15, 0x18),
            surface_default: RgbaColor::rgb(0x1c, 0x1c, 0x20),
            surface_subtle: RgbaColor::rgb(0x20, 0x21, 0x26),
            surface_active: RgbaColor::rgb(0x27, 0x27, 0x2a),
            sidebar_bg: RgbaColor::rgba(0x1e, 0x1f, 0x24, 230),
            border_subtle: RgbaColor::rgba(0xff, 0xff, 0xff, 26),
            border_default: RgbaColor::rgba(0xff, 0xff, 0xff, 32),
            text_primary: RgbaColor::rgb(0xf4, 0xf4, 0xf5),
            text_secondary: RgbaColor::rgb(0xd4, 0xd4, 0xd8),
            text_muted: RgbaColor::rgb(0xa1, 0xa1, 0xaa),
            accent: RgbaColor::rgb(0x38, 0x94, 0xff),
            accent_bg: RgbaColor::rgba(0x38, 0x94, 0xff, 42),
            success: RgbaColor::rgb(0x34, 0xd3, 0x99),
            warning: RgbaColor::rgb(0xfb, 0xbf, 0x24),
            destructive: RgbaColor::rgb(0xef, 0x44, 0x44),
            destructive_bg: RgbaColor::rgba(0xef, 0x44, 0x44, 40),
        }
    }

    #[must_use]
    pub const fn component_hue(&self, kind: &str) -> ComponentHue {
        if self.is_dark {
            match kind.as_bytes() {
                b"service" => ComponentHue {
                    background: RgbaColor::rgba(0x25, 0x63, 0xeb, 42),
                    foreground: RgbaColor::rgb(0x93, 0xc5, 0xfd),
                    border: RgbaColor::rgba(0x60, 0xa5, 0xfa, 90),
                },
                b"lib" => ComponentHue {
                    background: RgbaColor::rgba(0x7c, 0x3a, 0xed, 42),
                    foreground: RgbaColor::rgb(0xc4, 0xb5, 0xfd),
                    border: RgbaColor::rgba(0xa7, 0x8b, 0xfa, 90),
                },
                b"ci" => ComponentHue {
                    background: RgbaColor::rgba(0x05, 0x96, 0x69, 42),
                    foreground: RgbaColor::rgb(0x6e, 0xe7, 0xb7),
                    border: RgbaColor::rgba(0x34, 0xd3, 0x99, 90),
                },
                b"tool" => ComponentHue {
                    background: RgbaColor::rgba(0xb4, 0x53, 0x09, 42),
                    foreground: RgbaColor::rgb(0xfc, 0xd3, 0x4d),
                    border: RgbaColor::rgba(0xfb, 0xbf, 0x24, 90),
                },
                b"package" => ComponentHue {
                    background: RgbaColor::rgba(0x0e, 0x74, 0x90, 42),
                    foreground: RgbaColor::rgb(0x67, 0xe8, 0xf9),
                    border: RgbaColor::rgba(0x22, 0xd3, 0xee, 90),
                },
                b"dependency" => ComponentHue {
                    background: RgbaColor::rgba(0xbe, 0x12, 0x3c, 42),
                    foreground: RgbaColor::rgb(0xfd, 0xa4, 0xaf),
                    border: RgbaColor::rgba(0xfb, 0x71, 0x85, 90),
                },
                _ => ComponentHue {
                    background: RgbaColor::rgba(0x71, 0x71, 0x7a, 42),
                    foreground: RgbaColor::rgb(0xd4, 0xd4, 0xd8),
                    border: RgbaColor::rgba(0xa1, 0xa1, 0xaa, 90),
                },
            }
        } else {
            match kind.as_bytes() {
                b"service" => ComponentHue {
                    background: RgbaColor::rgb(0xef, 0xf6, 0xff),
                    foreground: RgbaColor::rgb(0x25, 0x63, 0xeb),
                    border: RgbaColor::rgb(0xbf, 0xdb, 0xfe),
                },
                b"lib" => ComponentHue {
                    background: RgbaColor::rgb(0xf5, 0xf3, 0xff),
                    foreground: RgbaColor::rgb(0x7c, 0x3a, 0xed),
                    border: RgbaColor::rgb(0xdd, 0xd6, 0xfe),
                },
                b"ci" => ComponentHue {
                    background: RgbaColor::rgb(0xec, 0xfd, 0xf5),
                    foreground: RgbaColor::rgb(0x05, 0x96, 0x69),
                    border: RgbaColor::rgb(0xa7, 0xf3, 0xd0),
                },
                b"tool" => ComponentHue {
                    background: RgbaColor::rgb(0xff, 0xfb, 0xeb),
                    foreground: RgbaColor::rgb(0xb4, 0x53, 0x09),
                    border: RgbaColor::rgb(0xfd, 0xe6, 0x8a),
                },
                b"package" => ComponentHue {
                    background: RgbaColor::rgb(0xec, 0xfe, 0xff),
                    foreground: RgbaColor::rgb(0x0e, 0x74, 0x90),
                    border: RgbaColor::rgb(0xa5, 0xf3, 0xfc),
                },
                b"dependency" => ComponentHue {
                    background: RgbaColor::rgb(0xff, 0xf1, 0xf2),
                    foreground: RgbaColor::rgb(0xbe, 0x12, 0x3c),
                    border: RgbaColor::rgb(0xfd, 0xa4, 0xaf),
                },
                _ => ComponentHue {
                    background: RgbaColor::rgb(0xf4, 0xf4, 0xf5),
                    foreground: RgbaColor::rgb(0x71, 0x71, 0x7a),
                    border: RgbaColor::rgb(0xd4, 0xd4, 0xd8),
                },
            }
        }
    }
}
