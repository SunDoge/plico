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
    let base = Theme::from_dark(dark);
    let color = Theme::color_pair(dark);
    Theme {
        foreground: color(0x1d1d20, 0xf4f4f6),
        muted: color(0x68686f, 0xa9a9b2),
        surface: color(0xf5f5f7, 0x262628),
        panel: color(0xffffff, 0x333335),
        control: color(0xf6f6f8, 0x3b3b3e),
        control_hover: color(0xeaecef, 0x48484c),
        control_pressed: color(0xe1e3e9, 0x414147),
        border: color(0xe1e2e7, 0x49494e),
        selection: color(0xe3e4e8, 0x414147),
        accent: color(0x0868d7, 0x80b1ff),
        on_accent: color(base.on_accent, 0x071c3a),
        accent_hover: color(0x095cc2, 0x9dc4ff),
        accent_pressed: color(0x094fa7, 0x6da1f8),
        danger: color(base.danger, 0xff8892),
        focus: color(0x4385df, 0x709de1),
        metrics: Metrics {
            desktop_chrome: true,
            font_size: control.font() as u16,
            label_size: TextRole::Callout.style().size.min(control.font()) as u16,
            title_size: TextRole::Title1.style().size as u16,
            control_height: control.height() as u16,
            collection_row_height: sidebar.row_height() as u16,
            radius: control.radius() as u16,
            ..base.metrics
        },
        ..base
    }
}
