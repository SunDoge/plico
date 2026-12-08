//! Roving focus for toolbars and joined toggle groups.

use plico::Direction;
use plico_renderer::{KeyEvent, KeyPhase};

use crate::widgets::{
    ButtonWidget, FlexWidget, ToggleWidget, toggle_group::GroupFocus, toolbar::ToolbarWidget,
};

use super::{NodeId, Tree, TreeInner, Widget};

impl TreeInner {
    pub(super) fn toolbar_widget(&self, id: NodeId) -> Option<&ToolbarWidget> {
        self.get_pod(id)?.widget.as_deref()?.as_any().downcast_ref()
    }

    pub(super) fn toggle_group(&self, id: NodeId) -> Option<&GroupFocus> {
        self.get_pod(id)?
            .widget
            .as_deref()?
            .as_any()
            .downcast_ref::<FlexWidget>()?
            .toggle_group
            .as_deref()
    }

    pub(super) fn roving_tab_entry(
        &self,
        group: NodeId,
        last_focus: Option<NodeId>,
    ) -> Option<NodeId> {
        let members = self.roving_members(group);
        [self.focused, last_focus]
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

    fn roving_members(&self, group: NodeId) -> Vec<NodeId> {
        fn collect(tree: &TreeInner, id: NodeId, out: &mut Vec<NodeId>) {
            let pod = tree.pod(id);
            let Some(widget) = pod.widget.as_deref() else {
                return;
            };
            if pod.layout_hidden
                || widget.is_inert()
                || widget.is_overlay()
                || tree.toggle_group(id).is_some_and(|group| group.disabled)
            {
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
        collect(self, group, &mut entries);
        entries
    }

    fn roving_ancestors(&self, mut id: NodeId) -> (Option<NodeId>, Option<NodeId>) {
        let mut group = None;
        while let Some(pod) = self.get_pod(id) {
            if pod.widget.as_deref().is_some_and(Widget::is_overlay) {
                break;
            }
            if self.toolbar_widget(id).is_some() {
                return (Some(id), group);
            }
            if group.is_none() && self.toggle_group(id).is_some() {
                group = Some(id);
            }
            let Some(parent) = pod.parent else { break };
            id = parent;
        }
        (None, group)
    }

    pub(super) fn remember_roving_focus(&mut self, focused: NodeId) {
        let (toolbar, group) = self.roving_ancestors(focused);
        if let Some(id) = toolbar
            && let Some(toolbar) = self
                .pod_mut(id)
                .widget
                .as_deref_mut()
                .and_then(|widget| widget.as_any_mut().downcast_mut::<ToolbarWidget>())
        {
            toolbar.last_focus = Some(focused);
        }
        if let Some(id) = group
            && let Some(group) = self
                .pod_mut(id)
                .widget
                .as_deref_mut()
                .and_then(|widget| widget.as_any_mut().downcast_mut::<FlexWidget>())
                .and_then(|widget| widget.toggle_group.as_deref_mut())
        {
            group.last_focus = Some(focused);
        }
    }
}

impl Tree {
    pub(super) fn move_roving_focus(&mut self, key: &KeyEvent) -> bool {
        if key.phase != KeyPhase::Down || !key.modifiers.is_empty() {
            return false;
        }
        let vertical = match key.key.as_str() {
            "ArrowUp" | "ArrowDown" => true,
            "ArrowLeft" | "ArrowRight" | "Home" | "End" => false,
            _ => return false,
        };
        let Some(focused) = self.inner.focused else {
            return false;
        };
        let (toolbar, group) = self.inner.roving_ancestors(focused);
        let toolbar = toolbar.filter(|_| !vertical);
        let Some(owner) = toolbar.or(group) else {
            return false;
        };
        let direction = self
            .inner
            .toolbar_widget(owner)
            .map(|bar| bar.style.direction)
            .or_else(|| self.inner.toggle_group(owner).map(|group| group.direction))
            .unwrap_or_default();

        // Nested toggle groups are part of the toolbar's horizontal sequence.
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
        let entries = self.inner.roving_members(owner);
        let Some(index) = entries.iter().position(|&id| id == focused) else {
            return false;
        };
        let count = entries.len();
        let next = match key.key.as_str() {
            "Home" => 0,
            "End" => count - 1,
            "ArrowUp" => (index + count - 1) % count,
            "ArrowLeft" if direction == Direction::Ltr => (index + count - 1) % count,
            "ArrowRight" if direction == Direction::Rtl => (index + count - 1) % count,
            _ => (index + 1) % count,
        };
        self.inner.focus_with_reveal(entries[next]);
        self.needs_paint = true;
        true
    }
}
