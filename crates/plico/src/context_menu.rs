//! Host-neutral declarations for the desktop context-menu effect.
use crate::{Entity, Key};

pub use plico_platform::effect::{
    ContextMenuCommand, ContextMenuItem, MenuKeyboardFocus, MenuMark, MenuShortcut,
};

/// Result of a menu opened by this declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextMenuSelection {
    /// The caller's tag from the original request.
    pub tag: Option<Key>,
    #[doc(hidden)]
    pub item: Option<Key>,
    /// The selected item's identifier.
    pub command: String,
}

#[doc(hidden)]
pub struct ContextMenuInvocation {
    pub owner: Entity,
    pub tag: Option<Key>,
    #[doc(hidden)]
    pub item: Option<Key>,
    pub position: Option<[i32; 2]>,
    pub anchored: bool,
    pub right_to_left: bool,
    pub keyboard_focus: Option<MenuKeyboardFocus>,
    pub items: Vec<ContextMenuItem>,
}
