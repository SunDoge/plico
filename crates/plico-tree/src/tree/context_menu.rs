//! Route explicit context-menu requests to the nearest declared target.

use kurbo::Point;
use plico::Modifiers;
use plico_renderer::{KeyEvent, KeyPhase, PointerButton, PointerPhase, UiEvent};

use crate::widgets::{
    FlexWidget,
    context_menu::{ContextOpening, ContextTarget},
};

use super::{EventResult, NodeId, Tree, TreeInner, Widget};

impl TreeInner {
    pub(crate) fn context_at(&self, point: Point) -> Option<NodeId> {
        self.hit_at(point, |id, _, _| self.context_target(id).map(|_| id))
    }

    pub(super) fn context_target(&self, id: NodeId) -> Option<&ContextTarget> {
        self.get_pod(id)?
            .widget
            .as_deref()?
            .as_any()
            .downcast_ref::<FlexWidget>()?
            .context_menu
            .as_deref()
    }

    fn context_target_mut(&mut self, id: NodeId) -> Option<&mut ContextTarget> {
        self.pod_mut(id)
            .widget
            .as_deref_mut()?
            .as_any_mut()
            .downcast_mut::<FlexWidget>()?
            .context_menu
            .as_deref_mut()
    }

    fn context_ancestor(&self, mut node: NodeId) -> Option<NodeId> {
        if self.is_inert(node) {
            return None;
        }
        loop {
            if self.context_target(node).is_some() {
                return Some(node);
            }
            let pod = self.get_pod(node)?;
            if pod.widget.as_deref().is_some_and(Widget::is_overlay) {
                return None;
            }
            node = pod.parent?;
        }
    }
}

impl Tree {
    pub(crate) fn context_menu_request(&self, event: &UiEvent) -> Option<(NodeId, Option<Point>)> {
        match event {
            UiEvent::Pointer(pointer)
                if pointer.phase == PointerPhase::Down
                    && (pointer.button == Some(PointerButton::Secondary)
                        || (cfg!(target_os = "macos")
                            && pointer.button == Some(PointerButton::Primary)
                            && pointer.modifiers == Modifiers::CONTROL)) =>
            {
                let point = Point::new(pointer.position.x, pointer.position.y);
                self.inner.context_at(point).map(|id| (id, Some(point)))
            }
            UiEvent::Key(key)
                if key.phase == KeyPhase::Down
                    && !key.repeat
                    && !key.synthetic
                    && ((key.key == "F10" && key.modifiers == Modifiers::SHIFT)
                        || (key.key == "ContextMenu" && key.modifiers.is_empty())) =>
            {
                self.inner
                    .context_ancestor(self.inner.focused?)
                    .map(|id| (id, None))
            }
            _ => None,
        }
    }

    pub(super) fn open_context_menu(&mut self, event: &UiEvent) -> Option<EventResult> {
        let (target, pointer) = self.context_menu_request(event)?;
        let focused = pointer
            .and_then(|point| self.inner.pointer_target(point))
            .or(self.inner.focused);
        let restore_focus = focused.into_iter().chain([target]).find(|&id| {
            self.inner.contains_node(target, id)
                && self
                    .inner
                    .get_pod(id)
                    .and_then(|pod| pod.widget.as_deref())
                    .is_some_and(Widget::focusable)
        });
        let menus: Vec<_> = self
            .inner
            .popup_controls
            .iter()
            .filter_map(|(&anchor, &menu)| {
                (anchor != target
                    && !self.inner.contains_node(menu, target)
                    && self
                        .inner
                        .pod(menu)
                        .widget
                        .as_deref()
                        .is_some_and(Widget::is_menu_overlay))
                .then_some(menu)
            })
            .collect();
        for menu in menus {
            if let Some(widget) = self.inner.pod_mut(menu).widget.as_deref_mut() {
                widget.dismiss_overlay();
            }
        }
        self.inner.context_target_mut(target)?.opening = Some(ContextOpening {
            pointer,
            restore_focus,
        });
        self.needs_rebuild = true;
        Some(EventResult::REBUILD)
    }

    pub(super) fn run_context_shortcut(&mut self, event: &KeyEvent) -> Option<EventResult> {
        let target = self.inner.context_ancestor(self.inner.focused?)?;
        let context = self.inner.context_target_mut(target)?;
        let binding = context
            .bindings
            .iter()
            .copied()
            .find(|binding| binding.matches(event))?;
        context.shortcut = Some(binding);
        self.needs_rebuild = true;
        Some(EventResult {
            consume_key_text: true,
            ..EventResult::REBUILD
        })
    }
}
