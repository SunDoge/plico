//! Host-neutral declarations for the desktop context-menu effect.
use crate::Key;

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
