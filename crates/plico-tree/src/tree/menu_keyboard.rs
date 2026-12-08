//! Focus traversal and type-to-select for attached menus.

use plico::{Direction, Modifiers, widgets::PrefixSearch};
use plico_renderer::{KeyEvent, KeyPhase};

use super::{EventResult, NodeId, Tree, TreeInner, Widget};
use crate::widgets::ButtonWidget;

impl TreeInner {
    pub(crate) fn menu_entries(&self, menu: NodeId) -> Vec<NodeId> {
        fn collect(tree: &TreeInner, id: NodeId, out: &mut Vec<NodeId>) {
            let pod = tree.pod(id);
            let Some(widget) = pod.widget.as_deref() else {
                return;
            };
            if pod.layout_hidden || widget.is_inert() || widget.is_overlay() {
                return;
            }
            if widget.focusable() && widget.tab_stop() {
                out.push(id);
            }
            for &(_, child) in &pod.children {
                collect(tree, child, out);
            }
        }
        let mut out = Vec::new();
        for &(_, child) in &self.pod(menu).children {
            collect(self, child, &mut out);
        }
        out
    }

    fn submenu_direction(&self, opener: NodeId) -> Option<Direction> {
        self.get_pod(opener)?
            .widget
            .as_deref()?
            .as_any()
            .downcast_ref::<ButtonWidget>()?
            .submenu_direction()
    }

    pub(super) fn containing_menu(&self, mut id: NodeId) -> Option<(NodeId, NodeId)> {
        while let Some(parent) = self.get_pod(id)?.parent {
            let widget = self.get_pod(parent)?.widget.as_deref()?;
            if widget.is_menu_overlay() {
                return Some((parent, widget.overlay_anchor()?));
            }
            id = parent;
        }
        None
    }
}

impl Tree {
    pub(super) fn top_interactive_overlay(&self) -> Option<NodeId> {
        self.inner
            .overlays
            .iter()
            .rev()
            .find(|&&id| !self.inner.is_inert(id))
            .copied()
    }

    pub(super) fn focused_menu(&self) -> Option<(NodeId, NodeId)> {
        let focused = self.inner.focused?;
        self.inner.overlays.iter().rev().copied().find_map(|menu| {
            let widget = self.inner.pod(menu).widget.as_deref()?;
            let opener = widget.overlay_anchor()?;
            (!self.inner.is_inert(menu)
                && widget.is_menu_overlay()
                && (opener == focused || self.inner.contains_node(menu, focused)))
            .then_some((menu, opener))
        })
    }

    /// Leave dialogs through their original Tab position, skipping their whole subtree.
    pub(super) fn dismiss_dialog_popover_on_tab(&mut self) -> Option<NodeId> {
        let focused = self.inner.focused?;
        let (popup, anchor) = self.inner.overlays.iter().rev().find_map(|&popup| {
            let widget = self.inner.pod(popup).widget.as_deref()?;
            let anchor = widget.overlay_anchor()?;
            (widget.dismisses_on_tab()
                && !self.inner.is_inert(popup)
                && (focused == anchor || self.inner.contains_node(popup, focused)))
            .then_some((popup, anchor))
        })?;
        if let Some(widget) = self.inner.pod_mut(popup).widget.as_deref_mut() {
            widget.dismiss_overlay();
        }
        self.inner.set_focus(Some(anchor));
        Some(popup)
    }

    pub(super) fn move_submenu_focus(&mut self, key: &KeyEvent) -> Option<EventResult> {
        if key.phase != KeyPhase::Down || !key.modifiers.is_empty() {
            return None;
        }
        let horizontal = match key.key.as_str() {
            "ArrowLeft" => Some(false),
            "ArrowRight" => Some(true),
            "Enter" | "Space" | " " => None,
            _ => return None,
        };
        let (menu, opener) = self.focused_menu()?;
        if let Some(forward) = horizontal
            && self
                .inner
                .submenu_direction(opener)
                .is_some_and(|direction| forward != (direction == Direction::Ltr))
        {
            self.inner
                .pod_mut(menu)
                .widget
                .as_deref_mut()?
                .dismiss_overlay();
            self.needs_rebuild = true;
            return Some(EventResult::REBUILD);
        }
        let target = self.inner.focused?;
        let direction = self.inner.submenu_direction(target)?;
        if horizontal.is_some_and(|forward| forward != (direction == Direction::Ltr)) {
            return None;
        }
        if let Some(&child) = self.inner.popup_controls.get(&target)
            && let Some(&first) = self.inner.menu_entries(child).first()
        {
            self.inner.focus_with_reveal(first);
            self.needs_paint = true;
            return Some(EventResult {
                request_paint: true,
                ..EventResult::HANDLED
            });
        }
        (!key.repeat && self.activate(target)).then_some(EventResult::REBUILD)
    }

    pub(super) fn move_menu_focus(&mut self, key: &str) -> bool {
        if !matches!(key, "ArrowDown" | "ArrowUp" | "Home" | "End") {
            return false;
        }
        let Some((id, _)) = self.focused_menu() else {
            return false;
        };
        let items = self.inner.menu_entries(id);
        let Some(&first) = items.first() else {
            return true;
        };
        let index = self
            .inner
            .focused
            .and_then(|focused| items.iter().position(|&item| item == focused));
        let next = match (key, index) {
            ("End", _) | ("ArrowUp", None) => items[items.len() - 1],
            ("ArrowUp", Some(index)) => items[(index + items.len() - 1) % items.len()],
            ("ArrowDown", Some(index)) => items[(index + 1) % items.len()],
            _ => first,
        };
        self.inner.focus_with_reveal(next);
        self.needs_paint = true;
        true
    }

    pub(super) fn menu_typeahead(&mut self, key: &KeyEvent) -> Option<EventResult> {
        if key.phase != KeyPhase::Down
            || !(key.modifiers.is_empty() || key.modifiers == Modifiers::SHIFT)
            || self
                .inner
                .focused_widget()
                .and_then(|pod| pod.widget.as_deref())
                .is_some_and(Widget::accepts_text_input)
        {
            return None;
        }
        let typed = match key.key.as_str() {
            "Space" => " ",
            typed => typed,
        };
        let mut chars = typed.chars();
        let ch = chars.next()?;
        if chars.next().is_some() || ch.is_control() || (ch.is_whitespace() && ch != ' ') {
            return None;
        }
        let (menu, _) = self.focused_menu()?;
        let now = self.inner.event_time;
        let mut search = self
            .inner
            .menu_search
            .take()
            .filter(|(previous, _)| *previous == menu)
            .map_or_else(PrefixSearch::default, |(_, search)| search);
        if ch == ' ' && !search.in_progress(now) {
            return None;
        }
        let items = self.inner.menu_entries(menu);
        let active = items
            .iter()
            .position(|&item| Some(item) == self.inner.focused);
        let next = search.find(typed, now, active, items.len(), |index, prefix| {
            self.inner
                .pod(items[index])
                .widget
                .as_deref()
                .and_then(|widget| {
                    widget
                        .as_any()
                        .downcast_ref::<crate::widgets::ButtonWidget>()
                })
                .is_some_and(|button| {
                    button
                        .aria_label
                        .as_deref()
                        .unwrap_or(&button.label)
                        .to_lowercase()
                        .starts_with(prefix)
                })
        });
        self.inner.menu_search = Some((menu, search));
        if let Some(index) = next {
            self.inner.focus_with_reveal(items[index]);
            self.needs_paint = true;
        }
        Some(EventResult {
            consume_key_text: true,
            request_paint: next.is_some(),
            ..EventResult::HANDLED
        })
    }
}
