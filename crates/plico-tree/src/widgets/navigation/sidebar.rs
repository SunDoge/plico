//! A retained source list with one focus owner, using MyGO's navigation rules.

mod entry;
pub use entry::{
    SidebarChoice, SidebarEntry, SidebarSection, sidebar_choice, sidebar_entry, sidebar_section,
};

use plico::{Direction, widgets::PrefixSearch};
use plico_renderer::{KeyPhase, SemanticNode, SemanticRole, UiEvent};
use std::rc::Rc;

use crate::{
    AccessCx, BoxConstraints, Color, DirtyFlags, EventCx, EventResult, LayoutCx, NodeId, PaintCx,
    Scene, Size, Ui, Widget, WidgetSpec, impl_box_style_methods,
    style::{BoxStyle, FlexDirection},
    widgets::{column, scroll},
};

#[derive(Clone, Copy)]
struct Scope {
    owner: NodeId,
    level: usize,
}

#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct Sidebar {
    label: String,
    style: BoxStyle,
}

/// A scrollable source list with one keyboard tab stop and stable, user-owned selection.
pub fn sidebar() -> Sidebar {
    Sidebar {
        label: "Sidebar".into(),
        style: BoxStyle {
            shrink: 0.,
            ..BoxStyle::default()
        },
    }
}

impl Sidebar {
    impl_box_style_methods!(style);

    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn show<R>(self, ui: &mut Ui<'_>, children: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let metrics = ui.theme().metrics;
        let spacing = f32::from(metrics.spacing);
        let direction = ui.env::<Direction>().copied().unwrap_or(Direction::Ltr);
        let background = self.style.background.unwrap_or(Color::Surface);
        let (owner, ()) = ui.widget(self);
        let Some(widget) = sidebar_widget(ui, owner) else {
            unreachable!("the sidebar widget is retained during declaration");
        };
        let previous = widget.active.take();
        widget.rows.clear();
        let result = ui.with_parent(owner, |ui| {
            scroll()
                .size_full()
                .background(background)
                .show(ui, |ui| {
                    column()
                        .direction(direction)
                        .width_full()
                        .padding(spacing * 2.5)
                        .gap(spacing * 0.5)
                        .show(ui, |ui| ui.provide(Scope { owner, level: 1 }, children))
                        .inner
                })
                .inner
        });
        if let Some(widget) = sidebar_widget(ui, owner) {
            widget.pending = None;
            let active = widget.active;
            if active != previous {
                ui.tree.mark_dirty(owner, DirtyFlags::ACCESS);
                if let Some(id) = active
                    && ui.is_focused(owner)
                {
                    ui.reveal_in_scroll(id);
                }
            }
        }
        result
    }
}

fn sidebar_widget<'a>(ui: &'a mut Ui<'_>, owner: NodeId) -> Option<&'a mut SidebarWidget> {
    ui.tree
        .pod_mut(owner)
        .widget
        .as_deref_mut()?
        .as_any_mut()
        .downcast_mut()
}

#[derive(Clone)]
struct Choice {
    id: NodeId,
    label: Rc<str>,
}

pub struct SidebarWidget {
    label: String,
    style: BoxStyle,
    rows: Vec<Choice>,
    active: Option<NodeId>,
    pending: Option<NodeId>,
    search: PrefixSearch,
}

impl SidebarWidget {
    fn navigate(&mut self, key: &str, now: std::time::Duration) -> Option<NodeId> {
        let last = self.rows.len().checked_sub(1)?;
        let at = self
            .active
            .and_then(|id| self.rows.iter().position(|row| row.id == id));
        let target = match key {
            "ArrowDown" => at.map_or(0, |i| (i + 1).min(last)),
            "ArrowUp" => at.map_or(last, |i| i.saturating_sub(1)),
            "Home" => 0,
            "End" => last,
            typed => self
                .search
                .find(typed, now, at, self.rows.len(), |i, prefix| {
                    self.rows[i].label.starts_with(prefix)
                })?,
        };
        Some(self.rows[target].id)
    }
}

impl Widget for SidebarWidget {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let desired = self.style.resolve_size(constraints, 220., 168.);
        if let Some(&child) = cx.children().first() {
            cx.layout_child(child, BoxConstraints::tight(desired));
            cx.place_child(child, crate::Point::ZERO);
        }
        desired
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        cx.paint_children(scene);
    }

    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Column)
    }

    fn focusable(&self) -> bool {
        !self.style.disabled
    }
    fn interactive(&self) -> bool {
        !self.style.disabled
    }
    fn is_inert(&self) -> bool {
        self.style.disabled
    }

    fn rebuild_on_focus(&self) -> bool {
        true
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if let UiEvent::Key(key) = event
            && cx.focused()
            && key.phase == KeyPhase::Down
            && (key.modifiers.is_empty() || key.modifiers == plico::Modifiers::SHIFT)
            && let Some(next) = self.navigate(&key.key, cx.now())
        {
            self.pending = Some(next);
            return EventResult {
                consume_key_text: true,
                ..EventResult::REBUILD
            };
        }
        EventResult::IGNORED
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Tree;
        node.label = Some(self.label.clone());
        node.active_descendant = self.active.map(NodeId::raw);
        node.states.focusable_collection = true;
        node.disabled = self.style.disabled;
    }

    crate::impl_widget_any!();
}

impl WidgetSpec for Sidebar {
    type Widget = SidebarWidget;
    type Response = ();

    fn mount(self) -> (SidebarWidget, ()) {
        (
            SidebarWidget {
                label: self.label,
                style: self.style,
                rows: Vec::new(),
                active: None,
                pending: None,
                search: PrefixSearch::default(),
            },
            (),
        )
    }

    fn update(self, widget: &mut SidebarWidget) -> (DirtyFlags, ()) {
        let mut dirty = DirtyFlags::empty();
        if widget.label != self.label {
            widget.label = self.label;
            dirty |= DirtyFlags::ACCESS;
        }
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT | DirtyFlags::ACCESS;
        }
        (dirty, ())
    }
}
