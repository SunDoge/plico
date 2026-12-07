//! Focus traversal and type-to-select for attached menus.

use plico::{Modifiers, widgets::PrefixSearch};
use plico_renderer::{KeyEvent, KeyPhase};

use super::{EventResult, NodeId, Tree, Widget};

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
        let menu = self.top_interactive_overlay()?;
        let widget = self.inner.pod(menu).widget.as_deref()?;
        let opener = widget.overlay_anchor()?;
        let focused = self.inner.focused?;
        (widget.is_menu_overlay() && (opener == focused || self.inner.contains_node(menu, focused)))
            .then_some((menu, opener))
    }

    pub(super) fn move_menu_focus(&mut self, key: &str) -> bool {
        if !matches!(key, "ArrowDown" | "ArrowUp" | "Home" | "End") {
            return false;
        }
        let Some((id, _)) = self.focused_menu() else {
            return false;
        };
        let mut items = Vec::new();
        self.inner.collect_focusable(id, &mut items);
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
        let mut items = Vec::new();
        self.inner.collect_focusable(menu, &mut items);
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
