#![doc = include_str!("../README.md")]
mod actions;
mod fields;
mod navigation;
mod progress;
mod selection;
mod surfaces;
mod theme;
mod typography;

pub use actions::{
    Button, ButtonSize, ButtonVariant, Card, button, card, extended_fab, fab, icon_button,
};
pub use fields::{search_bar, text_field};
pub use navigation::{NAVIGATION_HEIGHT, app_bar, drawer_items, list_item, navigation_bar, tabs};
pub use plico_tree::widgets::mobile::ink as ripple;
pub use progress::{circular_progress, linear_progress};
pub use selection::{Toggle, checkbox, filter_chip, radio_group, switch};
pub use surfaces::{
    MenuItem, Snackbar, bottom_sheet, close_panel, date_picker, dialog, drawer, menu,
};
pub use theme::{MaterialTheme, Palette, Variant};
pub use typography::Type;

use plico_tree::widgets::StateLayer;

const ACTION_LAYER: StateLayer = StateLayer::new(0.08, 0.10);
const HALO: StateLayer = StateLayer::new(0.10, 0.16);
