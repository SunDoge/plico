//! Platform-styled touch controls. Forms can override the look per component.
//! Port of MyGO ui/mobile at 74c3f26d8725e839a611e7ce0ef38388a906db20 (MIT).
mod bars;
mod drawer;
pub use drawer::{DrawerOptions, drawer};
mod ink;
mod list;
mod switch;
pub use ink::ink;
pub use list::{RowOptions, list_row, section};
pub use switch::mobile_switch;

pub use bars::{
    BottomBarOptions, Destination, TopBarOptions, bottom_bar, floating_button, top_bar,
};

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
