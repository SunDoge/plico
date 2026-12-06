//! Read-only edit menu anchoring follows MyGO ui/textselection.go, e577a4d7 (MIT).

use kurbo::Point;
use plico::{ContextMenuItem, TextEditMenuLabels};

use crate::tree::TreeInner;

use super::{Span, hit_endpoint, in_active_modal, text_widget, visible_bounds};

pub(crate) struct SelectionMenu {
    span: Span,
    focus_revision: u64,
    clipboard: Option<String>,
    has_text: bool,
    pub position: Point,
    pub keyboard: bool,
}

impl SelectionMenu {
    pub(crate) fn items(&self) -> Vec<ContextMenuItem> {
        TextEditMenuLabels::default().items(
            true,
            false,
            self.clipboard.is_some(),
            false,
            self.has_text,
        )
    }
}

impl TreeInner {
    pub(crate) fn prepare_selection_menu(
        &mut self,
        pointer: Option<Point>,
    ) -> Option<SelectionMenu> {
        let position = if let Some(point) = pointer {
            let (scope, node) = self.text_selection.hit(self, point)?;
            let at = hit_endpoint(self, node, point)?;
            let inside = self
                .text_selection
                .range(node)
                .is_some_and(|range| (range.start..=range.end).contains(&at.byte));
            if !inside {
                self.text_selection.span = Some(Span {
                    scope,
                    anchor: at,
                    head: at,
                });
            }
            self.text_selection.cancel_drag();
            self.set_focus(Some(node));
            self.pressed = None;
            self.refresh_text_selection();
            point
        } else {
            let span = self.text_selection.focused_span(self)?;
            let text = text_widget(self, span.head.node)?;
            let pod = self.get_pod(span.head.node)?;
            let visible = visible_bounds(self, span.head.node)?;
            let [x, _, _, y] = text
                .selection_layout()?
                .caret_rect(span.head.byte.min(text.content.len()))?;
            let anchor = pod.local_to_world(kurbo::Vec2::new(f64::from(x), f64::from(y)));
            Point::new(
                anchor.x.clamp(visible.x0, visible.x1),
                anchor.y.clamp(visible.y0, visible.y1),
            )
        };

        let span = self.text_selection.focused_span(self)?;
        let clipboard = self.text_selection.selected_text(self, span.scope);
        let has_text = self
            .text_selection
            .paragraphs(self, span.scope)
            .into_iter()
            .any(|id| text_widget(self, id).is_some_and(|text| !text.content.is_empty()));
        Some(SelectionMenu {
            span,
            focus_revision: self.focus_revision,
            clipboard,
            has_text,
            position,
            keyboard: pointer.is_none(),
        })
    }

    pub(crate) fn selection_menu_current(&self, menu: &SelectionMenu) -> bool {
        // The popup can temporarily own platform focus while the same text
        // node retains logical focus in the owner window.
        self.focus_revision == menu.focus_revision
            && self.text_selection.span == Some(menu.span)
            && self
                .focused
                .and_then(|id| self.text_selection.scope_of(self, id))
                == Some(menu.span.scope)
            && in_active_modal(self, menu.span.scope)
            && self.text_selection.selected_text(self, menu.span.scope) == menu.clipboard
    }

    pub(crate) fn selection_menu_copy(&self, menu: SelectionMenu) -> Option<String> {
        self.selection_menu_current(&menu)
            .then_some(menu.clipboard)
            .flatten()
    }

    pub(crate) fn selection_menu_select_all(&mut self, menu: SelectionMenu) -> bool {
        if !menu.has_text || !self.selection_menu_current(&menu) {
            return false;
        }
        let mut selection = std::mem::take(&mut self.text_selection);
        let selected = selection.select_all(self, menu.span.scope).is_some();
        selection.update_ranges(self);
        self.text_selection = selection;
        selected
    }
}
