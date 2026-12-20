//! Trigger buttons for menus owned and presented by the desktop host.

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet, VecDeque},
};

use plico::{ContextMenuItem, Direction};
use plico_renderer::SemanticPopup;

use crate::{
    NodeId, Ui,
    widgets::{Button, button},
};

pub(crate) struct NativeMenuRequest {
    pub(crate) anchor: NodeId,
    pub(crate) position_anchor: NodeId,
    pub(crate) pointer: Option<kurbo::Point>,
    pub(crate) keyboard: Option<plico::MenuKeyboardFocus>,
    pub(crate) rtl: bool,
    pub(crate) items: Vec<ContextMenuItem>,
}

#[derive(Default)]
pub(crate) struct NativeMenus {
    pub(crate) requests: VecDeque<NativeMenuRequest>,
    pub(crate) open: HashSet<NodeId>,
    pub(crate) selections: HashMap<NodeId, String>,
}

impl NativeMenus {
    pub(crate) fn remove(&mut self, id: NodeId) -> bool {
        self.selections.remove(&id);
        self.open.remove(&id)
    }
}

/// A button that asks the desktop host to present a menu.
#[must_use = "call .show(ui, items) to render"]
pub struct NativeMenuButton<'a> {
    trigger: Button<'a>,
    disabled: bool,
}

impl<'a> NativeMenuButton<'a> {
    pub fn tooltip(mut self, message: impl Into<Cow<'a, str>>) -> Self {
        self.trigger = self.trigger.tooltip(message);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The item factory runs only on activation. Emits a command once when it is selected.
    pub fn show(
        self,
        ui: &mut Ui<'_>,
        items: impl FnOnce() -> Vec<ContextMenuItem>,
    ) -> Option<String> {
        let (anchor, response) = self
            .trigger
            .disabled(self.disabled || cfg!(target_arch = "wasm32"))
            .popup(SemanticPopup::Menu, false)
            .show_id(ui);
        if response.clicked() && !ui.tree.native_menus.open.contains(&anchor) {
            let position_anchor = ui.tree.overflow_openers.remove(&anchor).unwrap_or(anchor);
            let items = items();
            if !items.is_empty() {
                let rtl = ui.env::<Direction>() == Some(&Direction::Rtl);
                ui.tree.native_menus.open.insert(anchor);
                ui.tree.native_menus.requests.push_back(NativeMenuRequest {
                    anchor,
                    position_anchor,
                    pointer: None,
                    keyboard: response.keyboard_activation,
                    rtl,
                    items,
                });
                ui.tree.tooltips.popup_opened(anchor);
            }
        }
        ui.tree.native_menus.selections.remove(&anchor)
    }
}

pub fn native_menu_button<'a>(label: impl Into<Cow<'a, str>>) -> NativeMenuButton<'a> {
    NativeMenuButton {
        trigger: button(label),
        disabled: false,
    }
}
