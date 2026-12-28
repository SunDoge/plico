//! Platform-styled touch controls. Apps can set one look for a subtree or override an individual control.
//! Port of MyGO ui/mobile at 74c3f26d8725e839a611e7ce0ef38388a906db20 (MIT).
mod bars;
mod drawer;
mod list;
mod sheet;
mod swipe;
mod zoom;

pub use bars::{BottomBarOptions, Destination, TopBarOptions};
pub use drawer::DrawerOptions;
pub use list::RowOptions;
pub use sheet::{ActionSheetOptions, SheetAction, SheetOptions};
pub use swipe::{SwipeAction, SwipeOptions, SwipeSelection};
pub use zoom::{ZoomOptions, ZoomState};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// Inherit the enclosing look, using the target platform at the root.
    #[default]
    Automatic,
    Cupertino,
    Material,
}

impl Look {
    /// Resolve an explicit cupertino flag.
    pub const fn from_cupertino(cupertino: bool) -> Self {
        if cupertino {
            Self::Cupertino
        } else {
            Self::Material
        }
    }
}
