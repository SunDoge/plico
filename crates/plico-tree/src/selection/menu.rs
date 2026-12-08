//! Read-only edit menu anchoring follows MyGO ui/textselection.go, e577a4d7 (MIT).

use kurbo::Point;
use plico::{ContextMenuItem, SelectionCopyMode, TextEditMenuLabels};
use plico_renderer::ClipboardRequest;

use crate::tree::TreeInner;

use super::{Endpoint, Span, hit_endpoint, inline_menu::InlineMenu, text_widget, visible_bounds};

pub(crate) struct SelectionMenu {
    span: Span,
    focus_revision: u64,
    clipboard: Option<ClipboardRequest>,
    source_copy: Option<(String, ClipboardRequest)>,
    has_text: bool,
    inline: Option<InlineMenu>,
    pub position: Point,
    pub keyboard: bool,
}

impl SelectionMenu {
    pub(crate) fn items(&mut self) -> Vec<ContextMenuItem> {
        let mut items = TextEditMenuLabels::default().items(
            true,
            false,
            self.clipboard.is_some(),
            false,
            self.has_text,
        );
        if let Some((label, _)) = &self.source_copy {
            for item in &mut items {
                if let ContextMenuItem::Item { id, .. } = item
                    && id == "selectAll"
                {
                    *id = "select-all".into();
                }
            }
            items.push(ContextMenuItem::Item {
                id: "copy-source".into(),
                label: label.clone(),
                enabled: true,
                checked: false,
            });
        }
        if let Some(inline) = &mut self.inline {
            let mut actions = std::mem::take(&mut inline.items);
            if !matches!(actions.last(), Some(ContextMenuItem::Separator)) {
                actions.push(ContextMenuItem::Separator);
            }
            actions.append(&mut items);
            return actions;
        }
        items
    }
}

impl TreeInner {
    pub(crate) fn prepare_selection_menu(
        &mut self,
        pointer: Option<Point>,
        has_explicit_menu: bool,
    ) -> Option<SelectionMenu> {
        let inline = self.build_inline_menu(pointer);
        if has_explicit_menu && inline.is_none() {
            return None;
        }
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
        } else if let Some(inline) = &inline {
            if self.text_selection.focused_span(self).is_none() {
                let link = text_widget(self, inline.target.paragraph)?
                    .inline_link(inline.target.index)?
                    .0;
                let at = Endpoint {
                    node: inline.target.paragraph,
                    byte: link.range().start,
                };
                self.text_selection.span = Some(Span {
                    scope: inline.target.scope,
                    anchor: at,
                    head: at,
                });
                self.refresh_text_selection();
            }
            let bounds = visible_bounds(self, self.focused?)?;
            Point::new(bounds.x0, bounds.y1)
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
        let clipboard = self
            .text_selection
            .copy(self, span.scope, SelectionCopyMode::Display);
        let source_copy = self
            .text_selection
            .copy_providers
            .get(&span.scope)
            .and_then(|provider| {
                self.text_selection
                    .copy(self, span.scope, SelectionCopyMode::Source)
                    .map(|content| (provider.source_label.clone(), content))
            });

        let has_text = self
            .text_selection
            .paragraphs(self, span.scope)
            .into_iter()
            .any(|id| text_widget(self, id).is_some_and(|text| !text.content.is_empty()));
        Some(SelectionMenu {
            span,
            focus_revision: self.focus_revision,
            clipboard,
            source_copy,
            has_text,
            inline,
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
            && self.in_active_modal(menu.span.scope)
            && self
                .text_selection
                .copy(self, menu.span.scope, SelectionCopyMode::Display)
                == menu.clipboard
    }

    pub(crate) fn selection_menu_release_matches(&self, menu: &SelectionMenu, at: Point) -> bool {
        menu.inline
            .as_ref()
            .is_none_or(|inline| self.inline_menu_at(at) == Some(inline.target))
    }

    pub(crate) fn selection_menu_command(&mut self, menu: SelectionMenu, command: &str) -> bool {
        if !self.selection_menu_current(&menu) {
            return false;
        }
        menu.inline
            .is_some_and(|inline| self.finish_inline_menu(inline, command))
    }

    pub(crate) fn selection_menu_copy(
        &self,
        menu: SelectionMenu,
        mode: SelectionCopyMode,
    ) -> Option<ClipboardRequest> {
        if !self.selection_menu_current(&menu) {
            return None;
        }
        match mode {
            SelectionCopyMode::Display => menu.clipboard,
            SelectionCopyMode::Source => {
                let (_, content) = menu.source_copy?;
                (self
                    .text_selection
                    .copy(self, menu.span.scope, mode)
                    .as_ref()
                    == Some(&content))
                .then_some(content)
            }
        }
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
