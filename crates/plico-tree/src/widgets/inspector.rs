//! Docked element inspector panel for `plico-tree`.

mod diagnostics;
mod outline;
pub(crate) mod picker;

use std::{cell::Cell, collections::HashMap, rc::Rc};

use outline::Outline;
use picker::Picker;

use plico::{Color, CursorStyle, Direction, KeyEvent, Modifiers, Position, Shortcut};
use plico_renderer::{PointerButton, PointerPhase, SemanticNode, SemanticRole, UiEvent};
use taffy::{
    Dimension, Display as TaffyDisplay, FlexDirection, LengthPercentageAuto,
    Position as TaffyPosition, Style as TaffyStyle,
};

use crate::widgets::{column, row, tabs, toggle_button, tree_with_label};
use crate::{
    AccessCx, Align, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, NodeId, PaintCx,
    Scene, Size, Ui, Widget, WidgetSpec,
};

const MIN_PANEL: f32 = 260.;
const MIN_CONTENT: f32 = 160.;
const NARROW: f32 = 520.;
const DEFAULT_WIDTH: f32 = 420.;

struct InspectorState {
    requested_width: Rc<Cell<f32>>,
    tab: usize,
    rtl: bool,
    picker: Rc<Cell<Picker>>,
    selected: Option<NodeId>,
    expanded: HashMap<NodeId, bool>,
}

impl Default for InspectorState {
    fn default() -> Self {
        Self {
            requested_width: Rc::new(Cell::new(DEFAULT_WIDTH)),
            tab: 0,
            rtl: false,
            picker: Rc::default(),
            selected: None,
            expanded: HashMap::new(),
        }
    }
}

fn panel_width(available: f32, requested: f32) -> f32 {
    if available < NARROW {
        available / 2.
    } else {
        requested.clamp(MIN_PANEL, (available - MIN_CONTENT).max(MIN_PANEL))
    }
}

/// Window-level shortcuts for a docked inspector.
#[derive(Default)]
pub struct InspectorControls {
    open: bool,
    toggle_picker: bool,
}

impl InspectorControls {
    pub fn handle_key(&mut self, event: &KeyEvent) -> bool {
        let toggle = if cfg!(target_os = "macos") {
            Shortcut::new("i", Modifiers::META.union(Modifiers::ALT))
        } else {
            Shortcut::primary("i").shift()
        };
        if Shortcut::new("F12", Modifiers::empty()).matches(event) || toggle.matches(event) {
            self.open = !self.open;
            self.toggle_picker = false;
        } else if Shortcut::primary("c").shift().matches(event) {
            self.open = true;
            self.toggle_picker = !self.toggle_picker;
        } else {
            return false;
        }
        true
    }

    pub fn show<R>(&mut self, ui: &mut Ui<'_>, content: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        dock(
            ui,
            self.open,
            std::mem::take(&mut self.toggle_picker),
            content,
        )
    }
}

/// Declare a bounded content area with an optional docked element inspector.

pub fn inspector<R>(ui: &mut Ui<'_>, open: bool, content: impl FnOnce(&mut Ui<'_>) -> R) -> R {
    dock(ui, open, false, content)
}

#[rustfmt::skip]
fn dock<R>(
    ui: &mut Ui<'_>,
    open: bool,
    toggle_picker: bool,
    content: impl FnOnce(&mut Ui<'_>) -> R,
) -> R {
    let available = ui.viewport_size()[0].max(1.);
    ui.local(InspectorState::default, |state, ui| {
        let requested_handle = Rc::clone(&state.requested_width);
        let width = panel_width(available, state.requested_width.get());
        let leading = (available - width).max(0.);
        row().size_full().align(Align::Stretch).position(Position::Relative).show(ui, |ui| {
            let inherited = ui.env::<Direction>().copied().unwrap_or(Direction::Ltr);
            let direction = if open && state.rtl { Direction::Rtl } else { inherited };
            let (root, result) = column().grow(1.).width(0.).min_width(0.).clip(true).direction(direction)
                .show_id(ui, |ui| ui.provide(direction, content));
            if !open {
                if ui.tree.inspector_picker.as_ref().is_some_and(|(id, _)| *id == root) {
                    ui.tree.inspector_picker = None;
                }
                state.picker.set(Picker::default());
                state.selected = None;
                state.expanded.clear();
                return result.inner;
            }

            let mut pick = state.picker.get();
            if toggle_picker {
                pick.active = !pick.active;
                pick.hovered = None;
                state.tab = 0;
            }
            let outline = Outline::snapshot(ui.tree, root, true);
            state.expanded.retain(|id, _| ui.tree.get_pod(*id).is_some());
            state.selected = state.selected.filter(|id| ui.tree.contains_node(root, *id));
            if let Some(target) = pick.selected.take()
                && let Some(outline) = &outline
                && outline.reveal(target, &mut state.expanded)
            {
                state.selected = Some(target);
            }
            highlight(ui, root, pick.hovered.or(state.selected));
            column().shrink(0.).width(width).min_width(0.).padding(8.).gap(6.).background(Color::Panel)
                .show(ui, |ui| {
                    row().gap(6.).align(Align::Center).show(ui, |ui| {
                        if toggle_button("Pick element", &mut pick.active).show(ui) {
                            state.tab = 0;
                            pick.hovered = None;
                            ui.request_rebuild();
                        }
                        if toggle_button("RTL", &mut state.rtl).show(ui) {
                            ui.request_rebuild();
                        }
                    });
                    tabs(&mut state.tab, &["Elements", "Performance", "Issues"]).show(ui);
                    match state.tab {
                        0 => {
                            crate::widgets::scroll().grow(1.).width_full().show(ui, |ui| {
                                tree_with_label(ui, "Elements", |ui| {
                                    if let Some(outline) = &outline {
                                        outline.show(ui, &mut state.selected, &mut state.expanded, 0);
                                    }
                                });
                            });
                            if let Some(target) = state.selected
                                && let Some(node) =
                                    outline.as_ref().and_then(|outline| outline.find(target))
                            {
                                diagnostics::selection(ui, target, &node.name);
                            }
                        }
                        1 => diagnostics::performance(ui, root),
                        _ => diagnostics::issues(ui, root),
                    }
                });
            state.picker.set(pick);
            if pick.active {
                ui.tree.inspector_picker = Some((root, Rc::clone(&state.picker)));
            } else if ui.tree.inspector_picker.as_ref().is_some_and(|(id, _)| *id == root) {
                ui.tree.inspector_picker = None;
            }
            if available >= NARROW {
                ui.widget(InspectorDividerSpec {
                    available,
                    leading,
                    requested: requested_handle,
                });
            }
            result.inner
        }).inner
    })
}

fn highlight(ui: &mut Ui<'_>, root: NodeId, target: Option<NodeId>) {
    let Some(target) = target else { return };
    let (Some(bounds), Some(content), Some(dock)) =
        (ui.rect_of(target), ui.rect_of(root), ui.rect_of(ui.parent))
    else {
        return;
    };
    let rect = bounds.intersect(content);
    if rect.width() > 0. && rect.height() > 0. {
        column()
            .key("inspector-highlight")
            .absolute((rect.x0 - dock.x0) as f32, (rect.y0 - dock.y0) as f32)
            .size(rect.width() as f32, rect.height() as f32)
            .border(1.5, Color::Accent)
            .show(ui, |_| {});
    }
}

struct InspectorDividerSpec {
    available: f32,
    leading: f32,
    requested: Rc<Cell<f32>>,
}

struct InspectorDividerWidget {
    available: f32,
    leading: f32,
    requested: Rc<Cell<f32>>,
    dragging: bool,
    drag_start_x: f64,
    drag_start_leading: f32,
}

impl WidgetSpec for InspectorDividerSpec {
    type Widget = InspectorDividerWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            InspectorDividerWidget {
                available: self.available,
                leading: self.leading,
                requested: self.requested,
                dragging: false,
                drag_start_x: 0.,
                drag_start_leading: self.leading,
            },
            (),
        )
    }

    fn update(self, w: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let changed = (w.available - self.available).abs() > f32::EPSILON
            || (w.leading - self.leading).abs() > f32::EPSILON;
        w.available = self.available;
        w.leading = self.leading;
        w.requested = self.requested;
        let dirty = if changed {
            DirtyFlags::LAYOUT | DirtyFlags::PAINT | DirtyFlags::ACCESS
        } else {
            DirtyFlags::empty()
        };
        (dirty, ())
    }
}

impl Widget for InspectorDividerWidget {
    fn taffy_style(&self) -> TaffyStyle {
        TaffyStyle {
            display: TaffyDisplay::Flex,
            flex_direction: FlexDirection::Row,
            position: TaffyPosition::Absolute,
            inset: taffy::Rect {
                left: LengthPercentageAuto::length(self.leading - 3.),
                right: LengthPercentageAuto::auto(),
                top: LengthPercentageAuto::length(0.),
                bottom: LengthPercentageAuto::length(0.),
            },
            size: taffy::Size {
                width: Dimension::length(6.),
                height: Dimension::auto(),
            },
            ..Default::default()
        }
    }

    fn layout(&mut self, _cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        Size::new(6., constraints.max.height.min(100_000.))
    }

    fn paint(&self, _cx: &mut PaintCx<'_>, _scene: &mut Scene) {}

    fn interactive(&self) -> bool {
        true
    }

    fn pointer_cursor(&self) -> Option<CursorStyle> {
        Some(CursorStyle::EwResize)
    }

    fn captured_cursor(&self) -> Option<CursorStyle> {
        self.dragging.then_some(CursorStyle::EwResize)
    }

    fn on_event(&mut self, _cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let max_leading = (self.available - MIN_PANEL).max(MIN_CONTENT);
        match event {
            UiEvent::Pointer(ev)
                if ev.phase == PointerPhase::Down && ev.button == Some(PointerButton::Primary) =>
            {
                self.dragging = true;
                self.drag_start_x = ev.position.x;
                self.drag_start_leading = self.leading;
                EventResult::HANDLED
            }
            UiEvent::Pointer(ev) if self.dragging && ev.phase == PointerPhase::Move => {
                let next_leading = (self.drag_start_leading
                    + (ev.position.x - self.drag_start_x) as f32)
                    .clamp(MIN_CONTENT, max_leading);
                self.requested.set(self.available - next_leading);
                EventResult::REBUILD
            }
            UiEvent::Pointer(ev)
                if self.dragging && matches!(ev.phase, PointerPhase::Up | PointerPhase::Cancel) =>
            {
                if ev.phase == PointerPhase::Up {
                    let next_leading = (self.drag_start_leading
                        + (ev.position.x - self.drag_start_x) as f32)
                        .clamp(MIN_CONTENT, max_leading);
                    self.requested.set(self.available - next_leading);
                }
                self.dragging = false;
                EventResult::REBUILD
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        let max_leading = (self.available - MIN_PANEL).max(MIN_CONTENT);
        node.role = SemanticRole::Separator;
        node.label = Some("Inspector divider".into());
        node.numeric_value = Some(f64::from(self.leading));
        node.min_numeric_value = Some(f64::from(MIN_CONTENT));
        node.max_numeric_value = Some(f64::from(max_leading));
    }

    crate::impl_widget_any!();
}
