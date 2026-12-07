//! Horizontal toolbar navigation and a single Tab entry for the group.

use plico::Direction;
use plico_renderer::{KeyEvent, KeyPhase};

use crate::widgets::{ButtonWidget, ToggleWidget, toolbar::ToolbarWidget};

use super::{NodeId, Tree, TreeInner, Widget};

impl TreeInner {
    pub(super) fn toolbar_widget(&self, id: NodeId) -> Option<&ToolbarWidget> {
        self.get_pod(id)?.widget.as_deref()?.as_any().downcast_ref()
    }

    pub(super) fn toolbar_tab_entry(&self, bar: NodeId, toolbar: &ToolbarWidget) -> Option<NodeId> {
        let members = self.toolbar_members(bar);
        [self.focused, toolbar.last_focus]
            .into_iter()
            .flatten()
            .find(|id| members.contains(id))
            .or_else(|| {
                members
                    .iter()
                    .copied()
                    .find(|&id| self.pod(id).widget.as_deref().is_some_and(Widget::tab_stop))
            })
    }

    fn toolbar_members(&self, bar: NodeId) -> Vec<NodeId> {
        fn collect(tree: &TreeInner, id: NodeId, out: &mut Vec<NodeId>) {
            let pod = tree.pod(id);
            let Some(widget) = pod.widget.as_deref() else {
                return;
            };
            if pod.layout_hidden || widget.is_inert() || widget.is_overlay() {
                return;
            }
            if widget.focusable() {
                out.push(id);
            }
            for &(_, child) in &pod.children {
                collect(tree, child, out);
            }
        }
        let mut entries = Vec::new();
        collect(self, bar, &mut entries);
        entries
    }

    fn toolbar_ancestor(&self, mut id: NodeId) -> Option<NodeId> {
        loop {
            let pod = self.get_pod(id)?;
            if pod.widget.as_deref().is_some_and(Widget::is_overlay) {
                return None;
            }
            if self.toolbar_widget(id).is_some() {
                return Some(id);
            }
            id = pod.parent?;
        }
    }

    pub(super) fn remember_toolbar_focus(&mut self, focused: NodeId) {
        if let Some(bar) = self.toolbar_ancestor(focused)
            && let Some(toolbar) = self
                .pod_mut(bar)
                .widget
                .as_deref_mut()
                .and_then(|widget| widget.as_any_mut().downcast_mut::<ToolbarWidget>())
        {
            toolbar.last_focus = Some(focused);
        }
    }
}

impl Tree {
    pub(super) fn move_toolbar_focus(&mut self, key: &KeyEvent) -> bool {
        if key.phase != KeyPhase::Down
            || !key.modifiers.is_empty()
            || !matches!(
                key.key.as_str(),
                "ArrowLeft" | "ArrowRight" | "Home" | "End"
            )
        {
            return false;
        }
        let Some(focused) = self.inner.focused else {
            return false;
        };
        let Some(bar) = self.inner.toolbar_ancestor(focused) else {
            return false;
        };
        let Some(toolbar) = self.inner.toolbar_widget(bar) else {
            return false;
        };
        let direction = toolbar.style.direction;

        // Buttons inside nested groups participate in the toolbar's arrow
        // order. Editable fields and other controls retain their own keys.
        if !self
            .inner
            .pod(focused)
            .widget
            .as_deref()
            .is_some_and(|widget| {
                widget.as_any().is::<ButtonWidget>() || widget.as_any().is::<ToggleWidget>()
            })
        {
            return false;
        }
        let entries = self.inner.toolbar_members(bar);
        let Some(index) = entries.iter().position(|&id| id == focused) else {
            return false;
        };
        let count = entries.len();
        let next = match key.key.as_str() {
            "Home" => 0,
            "End" => count - 1,
            "ArrowLeft" if direction == Direction::Ltr => (index + count - 1) % count,
            "ArrowRight" if direction == Direction::Rtl => (index + count - 1) % count,
            _ => (index + 1) % count,
        };
        self.inner.focus_with_reveal(entries[next]);
        self.needs_paint = true;
        true
    }
}
