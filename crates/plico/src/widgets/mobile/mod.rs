//! Platform-styled touch controls. Forms can override the look per component.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Cupertino,
    Material,
}

impl Default for Look {
    fn default() -> Self {
        if cfg!(any(target_os = "ios", target_os = "macos")) {
            Self::Cupertino
        } else {
            Self::Material
        }
    }
}
