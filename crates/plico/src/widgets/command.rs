//! Searchable modal command palette, ported from MyGO ui/command/command.go
//! (MIT, revision 2b2ff53d; see third_party/mygo-LICENSE).
mod search;
use crate::Shortcut;
mod session;
#[doc(hidden)]
pub use session::CommandSearch;

/// An app-defined action. IDs must be nonempty and unique in the palette.
/// Shortcuts are presented to the user. Applications own the bindings.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct CommandItem {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub keywords: String,
    pub shortcut: Option<Shortcut>,
    pub disabled: bool,
}

impl CommandItem {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            ..Default::default()
        }
    }
}

/// Application-owned palette options. Set `open` to show it. Closing clears the query.
#[derive(Default, Clone, PartialEq)]
pub struct CommandPalette {
    pub open: bool,
    pub query: String,
    pub label: String,
    pub placeholder: String,
    pub empty_text: String,
    /// Maximum panel width in DIPs, default 560.
    pub width: f32,
    /// Maximum results viewport height in DIPs, default 320.
    pub height: f32,
}
