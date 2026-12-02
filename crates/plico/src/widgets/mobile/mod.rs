//! Platform-styled touch controls. Apps can set one look for a subtree or override an individual control.
//! Port of MyGO ui/mobile at 74c3f26d8725e839a611e7ce0ef38388a906db20 (MIT).
mod bars;
mod drag;
mod drawer;
mod ink;
mod list;
mod pager;
mod sheet;
mod swipe;
mod switch;
mod wheel;
mod zoom;

pub use bars::{
    BottomBarOptions, Destination, TopBarOptions, bottom_bar, floating_button, top_bar,
};
pub use drawer::{DrawerOptions, drawer};
pub use ink::ink;
pub use list::{RowOptions, list_row, section};
pub use pager::{page_dots, page_view};
pub use sheet::{ActionSheetOptions, SheetAction, SheetOptions, action_sheet, sheet};
pub use swipe::{SwipeAction, SwipeOptions, SwipeSelection, SwipeState, swipe_row};
pub use switch::mobile_switch;
pub use wheel::{wheel, wheel_date_picker, wheel_time_picker};
pub use zoom::{ZoomOptions, ZoomState, zoomable};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// Inherit the enclosing look, using the target platform at the root.
    #[default]
    Automatic,
    Cupertino,
    Material,
}

impl Look {
    pub(crate) fn resolve(self, cx: &crate::UiContext) -> Self {
        if self == Self::Automatic {
            current(cx)
        } else {
            self
        }
    }
}

/// Resolved appearance for mobile controls in this declaration.
pub fn current(cx: &crate::UiContext) -> Look {
    match cx.mobile_look {
        Look::Automatic if cfg!(any(target_os = "ios", target_os = "macos")) => Look::Cupertino,
        Look::Automatic => Look::Material,
        look => look,
    }
}

/// Override the default mobile appearance for all descendants, including portals.
/// Passing Automatic explicitly restores the platform default for this subtree.
pub fn with_look<R>(
    cx: &mut crate::UiContext,
    look: Look,
    build: impl FnOnce(&mut crate::UiContext<'_>) -> R,
) -> R {
    cx.with_declaration_settings(cx.localizer, look, build)
}
