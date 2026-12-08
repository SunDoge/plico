use std::{cell::Cell, rc::Rc};

use kurbo::Point;
use plico::{KeyPhase, Modifiers};
use plico_renderer::{PointerButton, PointerPhase, UiEvent};

use crate::{NodeId, tree::TreeInner};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Picker {
    pub active: bool,
    pub selected: Option<NodeId>,
    pub hovered: Option<NodeId>,
    pressed: bool,
}

pub(crate) type PickerTarget = (NodeId, Rc<Cell<Picker>>);

/// Keep inspection input ahead of native menus, drags, and application events.
pub(crate) fn input(tree: &TreeInner, event: &UiEvent) -> (bool, bool) {
    let Some((root, state)) = &tree.inspector_picker else {
        return (false, false);
    };
    let previous = state.get();
    if !previous.active || tree.get_pod(*root).is_none() {
        return (false, false);
    }
    let mut next = previous;
    let handled = match event {
        UiEvent::Key(key)
            if key.phase == KeyPhase::Down
                && key.key == "Escape"
                && key.modifiers == Modifiers::empty() =>
        {
            next.active = false;
            next.hovered = None;
            next.pressed = false;
            true
        }
        UiEvent::Pointer(pointer) => {
            let at = Point::new(pointer.position.x, pointer.position.y);
            let target = tree.hit_at(at, |id, _, _| tree.contains_node(*root, id).then_some(id));
            match pointer.phase {
                PointerPhase::Move => {
                    next.hovered = target;
                    next.pressed || target.is_some()
                }
                PointerPhase::Down if pointer.button == Some(PointerButton::Primary) => {
                    next.pressed = target.is_some();
                    next.pressed
                }
                PointerPhase::Up if next.pressed => {
                    next.pressed = false;
                    next.hovered = None;
                    if let Some(target) = target {
                        next.active = false;
                        next.selected = Some(target);
                    }
                    true
                }
                PointerPhase::Cancel => {
                    next.pressed = false;
                    next.hovered = None;
                    previous.pressed
                }
                _ => false,
            }
        }
        _ => false,
    };
    state.set(next);
    (handled, previous != next)
}
