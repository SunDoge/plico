//! Context menus with explicit pointer/keyboard targets, following MyGO ui/popovermenu.go.

use std::hash::Hash;

use plico::{AttachmentPoint, Direction, Shortcut};
use plico_renderer::SemanticRole;

use crate::{NodeId, Ui};

use super::{
    Flex, FlexWidget, MenuItem,
    menu::{MenuLayout, command_shortcuts, show_level},
    popup::{PlacementTarget, Portal},
};

#[derive(Clone, Copy)]
pub(crate) struct ContextOpening {
    pub(crate) pointer: Option<kurbo::Point>,
    pub(crate) restore_focus: Option<NodeId>,
}

pub(crate) struct ContextTarget {
    pub(crate) focusable: bool,
    pub(crate) opening: Option<ContextOpening>,
    pub(crate) shortcut: Option<Shortcut>,
    pub(crate) bindings: Vec<Shortcut>,
}

impl ContextTarget {
    pub(super) fn new(focusable: bool) -> Self {
        Self {
            focusable,
            opening: None,
            shortcut: None,
            bindings: Vec::new(),
        }
    }
}

#[must_use = "call .show(ui, target, items, children) to render"]
pub struct ContextMenu<'a> {
    label: &'a str,
    width: f32,
    native: Option<bool>,
    focusable: bool,
}

pub fn context_menu(label: &str) -> ContextMenu<'_> {
    ContextMenu {
        label,
        width: 220.,
        native: None,
        focusable: true,
    }
}

impl ContextMenu<'_> {
    /// Prefer the host menu. The desktop theme defaults to NSMenu on macOS.
    /// The host controls width and styling. Unsupported items retain the
    /// in-tree menu.
    pub fn native(mut self, enabled: bool) -> Self {
        self.native = Some(enabled);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() {
            self.width = width.max(0.);
        }
        self
    }

    /// Set to false when an existing child is the intended keyboard target.
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }

    /// Declare the target and return a command selected by menu or scoped shortcut.
    pub fn show<A: Copy + Hash, R>(
        self,
        ui: &mut Ui<'_>,
        target: Flex,
        items: &[MenuItem<'_, A>],
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> (R, Option<A>) {
        let native = !cfg!(target_arch = "wasm32")
            && self
                .native
                .unwrap_or(cfg!(target_os = "macos") && ui.theme().metrics.desktop_chrome);
        ui.local(
            || (false, None),
            |(open, placement), ui| {
                let (anchor, content) = target
                    .with_context_menu(self.label, self.focusable)
                    .show_id(ui, children);
                let bindings = command_shortcuts(items);
                let (opening, shortcut) = if let Some(target) = ui
                    .tree
                    .pod_mut(anchor)
                    .widget_mut::<FlexWidget>()
                    .and_then(|flex| flex.context_menu.as_deref_mut())
                {
                    target.bindings.clear();
                    target.bindings.extend(bindings.iter().map(|&(key, _)| key));
                    (target.opening.take(), target.shortcut.take())
                } else {
                    *open = false;
                    (None, None)
                };
                if let Some(opening) = opening {
                    *open = true;
                    *placement = opening.pointer;
                }
                let shortcut_action = shortcut.and_then(|key| {
                    bindings
                        .into_iter()
                        .find_map(|(binding, action)| (key == binding).then_some(action))
                });
                if shortcut_action.is_some() {
                    *open = false;
                }
                let direction = ui.env::<Direction>().copied().unwrap_or(Direction::Ltr);
                let menus = &mut ui.tree.native_menus;
                let selected = menus.selections.remove(&anchor);
                if native {
                    if let Some(command) = selected {
                        return (content.inner, super::menu::native_choice(items, &command));
                    }
                    if *open
                        && !menus.open.contains(&anchor)
                        && let Some(commands) = super::menu::native_items(items)
                        && !commands.is_empty()
                    {
                        *open = false;
                        menus.open.insert(anchor);
                        menus
                            .requests
                            .push_back(super::native_menu::NativeMenuRequest {
                                anchor,
                                position_anchor: anchor,
                                pointer: *placement,
                                keyboard: placement
                                    .is_none()
                                    .then_some(plico::MenuKeyboardFocus::First),
                                rtl: direction == Direction::Rtl,
                                items: commands,
                            });
                        ui.tree.tooltips.popup_opened(anchor);
                    }
                    if menus.open.contains(&anchor) {
                        *open = false;
                        return (content.inner, None);
                    }
                }
                let mut popup = Portal::below(
                    self.label,
                    SemanticRole::Menu,
                    anchor,
                    direction,
                    Some(self.width),
                    4.,
                );
                if let Some(point) = *placement {
                    popup.place.target = Some(PlacementTarget::Pointer(point));
                    popup.place.points = [AttachmentPoint::TopStart; 2];
                    popup.place.gap = 0.;
                } else {
                    popup.keyboard = Some(plico::MenuKeyboardFocus::First);
                }
                let command = popup
                    .show(ui, open, |ui| {
                        let action = show_level(
                            ui,
                            MenuLayout {
                                direction,
                                width: self.width,
                                glass: false,
                                row_height: None,
                            },
                            items,
                        );
                        (action, action.is_some())
                    })
                    .flatten();
                if let Some(opening) = opening
                    && let Some(&popup) = ui.tree.popup_controls.get(&anchor)
                {
                    if let Some(restore) = opening.restore_focus {
                        ui.tree.modal_openers.insert(popup, restore);
                    }
                    if let Some(&first) = ui.tree.menu_entries(popup).first()
                        && !ui.is_focused(first)
                    {
                        ui.set_focus(first);
                    }
                }
                (content.inner, command.or(shortcut_action))
            },
        )
    }
}
