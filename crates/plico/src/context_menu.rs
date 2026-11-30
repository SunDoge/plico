//! Host-neutral declarations for the desktop context-menu effect.
use crate::{Entity, Key, UiContext};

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

fn has_commands(items: &[ContextMenuItem]) -> bool {
    items.iter().any(|item| match item {
        ContextMenuItem::Item { .. }
        | ContextMenuItem::Checkbox { .. }
        | ContextMenuItem::Command(_) => true,
        ContextMenuItem::Submenu { items, .. } => has_commands(items),
        ContextMenuItem::Separator => false,
    })
}

impl UiContext<'_> {
    /// Open a context menu at a window-relative point on a desktop host.
    /// The caller reads a command from this same declaration on completion.
    pub fn open_context_menu(
        &mut self,
        tag: Option<Key>,
        position: Option<[i32; 2]>,
        items: Vec<ContextMenuItem>,
    ) {
        self.open_tagged_context_menu(tag, None, position, items);
    }

    pub(crate) fn open_tagged_context_menu(
        &mut self,
        tag: Option<Key>,
        item: Option<Key>,
        position: Option<[i32; 2]>,
        items: Vec<ContextMenuItem>,
    ) {
        if !self.inherited.disabled
            && self
                .engine
                .context_menu_request
                .as_ref()
                .is_none_or(|request| !request.anchored)
            && has_commands(&items)
        {
            self.engine.context_menu_request = Some(ContextMenuInvocation {
                owner: self.parent,
                tag,
                item,
                position,
                anchored: false,
                right_to_left: false,
                keyboard_focus: None,
                items,
            });
        }
    }

    pub(crate) fn open_button_menu(&mut self, items: Vec<ContextMenuItem>) {
        let owner = self.parent;
        let keyboard_focus = self
            .engine
            .menu_keyboard_focus
            .take()
            .filter(|(entity, _)| *entity == owner)
            .map(|(_, focus)| focus);
        if self.inherited.disabled
            || self.engine.anchored_menu_owner.is_some()
            || self.engine.context_menu_request.is_some()
            || !has_commands(&items)
        {
            return;
        }
        let right_to_left = self
            .engine
            .node(owner)
            .is_some_and(|n| n.style.layout.direction == crate::Direction::Rtl);
        self.engine.anchored_menu_owner = Some(owner);
        self.engine.context_menu_request = Some(ContextMenuInvocation {
            owner,
            tag: None,
            item: None,
            position: None,
            anchored: true,
            right_to_left,
            keyboard_focus,
            items,
        });
    }

    /// Give this container its own context menu, including when it is inside
    /// another control with a fallback menu. Returns the chosen command.
    pub fn context_menu(
        &mut self,
        items: impl FnOnce() -> Vec<ContextMenuItem>,
    ) -> Option<ContextMenuSelection> {
        self.engine.nodes.get_mut(self.parent).unwrap().context_menu = true;
        if self.secondary_clicked() {
            self.open_context_menu(None, None, items());
        }
        self.context_menu_selection()
    }

    /// Consume the next chosen command for this declaration, if any.
    pub fn context_menu_selection(&mut self) -> Option<ContextMenuSelection> {
        let choices = &mut self.engine.context_menu_selections;
        let index = choices
            .iter()
            .position(|(owner, _)| *owner == self.parent)?;
        Some(choices.remove(index).1)
    }
}
