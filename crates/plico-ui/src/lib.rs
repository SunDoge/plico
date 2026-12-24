//! Desktop defaults for Plico's retained builders. Use `desktop_theme` from
//! TreeView::theme and mount each returned builder at the caller's own site.
//! Theme presets require no wrapper nodes. Composite controls manage their own layout.
mod actions;
mod controls;
mod header_bar;
mod navigation;
pub mod nova;
mod sizing;
mod surface;
mod typography;

pub use actions::*;
pub use controls::*;
pub use header_bar::*;
pub use navigation::*;
pub use sizing::{ControlSize, SidebarSize};
pub use surface::*;
pub use typography::{Leading, TextRole, TypeStyle};

use plico::{Metrics, Theme};

/// A neutral content plane and a raised panel in either appearance.
/// System text scaling happens at the host boundary, in logical points.
pub fn desktop_theme(dark: bool) -> Theme {
    theme_for(dark, ControlSize::Regular, SidebarSize::Medium)
}

/// Compact desktop chrome keeps full menu and toggle hit areas.
pub fn compact_theme(dark: bool) -> Theme {
    theme_for(dark, ControlSize::Small, SidebarSize::Small)
}

fn theme_for(dark: bool, control: ControlSize, sidebar: SidebarSize) -> Theme {
    let mut theme = if dark {
        Theme {
            foreground: 0xf4f4f6,
            muted: 0xa9a9b2,
            surface: 0x262628,
            panel: 0x333335,
            control: 0x3b3b3e,
            control_hover: 0x48484c,
            control_pressed: 0x414147,
            border: 0x49494e,
            selection: 0x414147,
            accent: 0x80b1ff,
            on_accent: 0x071c3a,
            accent_hover: 0x9dc4ff,
            accent_pressed: 0x6da1f8,
            danger: 0xff8892,
            focus: 0x709de1,
            ..Theme::dark()
        }
    } else {
        Theme {
            foreground: 0x1d1d20,
            muted: 0x68686f,
            surface: 0xf5f5f7,
            panel: 0xffffff,
            control: 0xf6f6f8,
            control_hover: 0xeaecef,
            control_pressed: 0xe1e3e9,
            border: 0xe1e2e7,
            selection: 0xe3e4e8,
            accent: 0x0868d7,
            accent_hover: 0x095cc2,
            accent_pressed: 0x094fa7,
            focus: 0x4385df,
            ..Theme::light()
        }
    };
    theme.metrics = Metrics {
        desktop_chrome: true,
        font_size: control.font() as u16,
        label_size: TextRole::Callout.style().size.min(control.font()) as u16,
        title_size: TextRole::Title1.style().size as u16,
        control_height: control.height() as u16,
        collection_row_height: sidebar.row_height() as u16,
        radius: control.radius() as u16,
        ..Metrics::default()
    };
    theme
}
