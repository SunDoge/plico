//! Context menus with explicit pointer/keyboard targets, following MyGO ui/popovermenu.go.

use std::hash::Hash;

use plico::{AttachmentPoint, Direction, Motion, Shortcut};
use plico_renderer::SemanticRole;

use crate::{NodeId, Ui};

use super::{
    Flex, FlexWidget, MenuItem,
    menu::{MenuLayout, command_shortcuts, show_level},
    popup::{Placement, PlacementTarget, Portal},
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
    focusable: bool,
}

pub fn context_menu(label: &str) -> ContextMenu<'_> {
    ContextMenu {
        label,
        width: 220.,
        focusable: true,
    }
}

impl ContextMenu<'_> {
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
                    .widget
                    .as_deref_mut()
                    .and_then(|widget| widget.as_any_mut().downcast_mut::<FlexWidget>())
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
                let (points, gap) = if placement.is_some() {
                    ([AttachmentPoint::TopStart; 2], 0.)
                } else {
                    (
                        [AttachmentPoint::BottomStart, AttachmentPoint::TopStart],
                        4.,
                    )
                };
                let command = Portal {
                    label: self.label,
                    place: Placement {
                        anchor,
                        target: placement.map(PlacementTarget::Pointer),
                        points,
                        direction,
                        width: Some(self.width),
                        height_limit: f32::INFINITY,
                        gap,
                        margin: 12.,
                    },
                    role: SemanticRole::Menu,
                    motion: Motion::Quick,
                    keyboard: placement
                        .is_none()
                        .then_some(plico::MenuKeyboardFocus::First),
                }
                .show(ui, open, |ui| {
                    let action = show_level(
                        ui,
                        MenuLayout {
                            direction,
                            width: self.width,
                            glass: false,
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
