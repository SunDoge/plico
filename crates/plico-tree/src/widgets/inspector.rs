//! Docked element inspector panel for `plico-tree`.

use std::cell::Cell;
use std::rc::Rc;

use plico::{Color, CursorStyle, Position};
use plico_renderer::{PointerButton, PointerPhase, SemanticNode, SemanticRole, UiEvent};
use taffy::{
    Dimension, Display as TaffyDisplay, FlexDirection, LengthPercentageAuto,
    Position as TaffyPosition, Style as TaffyStyle,
};

use crate::widgets::{column, row, tabs, text, toggle_button, tree_item, tree_with_label};
use crate::{
    AccessCx, Align, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Scene,
    Size, Ui, Widget, WidgetSpec,
};

const MIN_PANEL: f32 = 260.;
const MIN_CONTENT: f32 = 160.;
const NARROW: f32 = 520.;
const DEFAULT_WIDTH: f32 = 420.;

struct InspectorState {
    requested_width: Rc<Cell<f32>>,
    tab: usize,
    rtl: bool,
    picking: bool,
    selected: usize,
    root_open: bool,
}

impl Default for InspectorState {
    fn default() -> Self {
        Self {
            requested_width: Rc::new(Cell::new(DEFAULT_WIDTH)),
            tab: 0,
            rtl: false,
            picking: false,
            selected: 0,
            root_open: true,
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

/// Declare a bounded content area with an optional docked element inspector.
#[track_caller]
#[rustfmt::skip]
pub fn inspector<R>(ui: &mut Ui<'_>, open: bool, content: impl FnOnce(&mut Ui<'_>) -> R) -> R {
    let available = ui.viewport_size()[0].max(1.);
    ui.local(InspectorState::default, |state, ui| {
        let requested_handle = Rc::clone(&state.requested_width);
        let width = panel_width(available, state.requested_width.get());
        let leading = (available - width).max(0.);
        row().size_full().align(Align::Stretch).position(Position::Relative).show(ui, |ui| {
            let result = column().grow(1.).width(0.).min_width(0.).clip(true).show(ui, content).inner;
            if open {
                column().shrink(0.).width(width).min_width(0.).padding(8.).gap(6.).background(Color::Panel)
                    .show(ui, |ui| {
                        row().gap(6.).align(Align::Center).show(ui, |ui| {
                            if toggle_button("Pick element", &mut state.picking).show(ui)
                                && state.picking
                            {
                                state.tab = 0;
                            }
                            toggle_button("RTL", &mut state.rtl).show(ui);
                        });
                        tabs(&mut state.tab, &["Elements", "Performance", "Issues"]).show(ui);
                        match state.tab {
                            0 => {
                                tree_with_label(ui, "Elements", |ui| {
                                    if tree_item(
                                        ui,
                                        "Root",
                                        state.selected == 0,
                                        Some(&mut state.root_open),
                                        0,
                                        |ui| {
                                            text("Root").show(ui);
                                        },
                                    ).clicked()
                                    {
                                        state.selected = 0;
                                    }
                                    if state.root_open
                                        && tree_item(
                                            ui,
                                            "Content",
                                            state.selected == 1,
                                            None,
                                            1,
                                            |ui| {
                                                text("Content").show(ui);
                                            },
                                        ).clicked()
                                    {
                                        state.selected = 1;
                                    }
                                });
                            }
                            1 => {
                                column().gap(6.).padding(4.).show(ui, |ui| {
                                    text("Waiting for frame samples").color(Color::Muted).show(ui);
                                    text("Slowest").weight(600).show(ui);
                                });
                            }
                            _ => {
                                column().gap(6.).padding(4.).show(ui, |ui| {
                                    text("No issues so far.").color(Color::Muted).show(ui);
                                });
                            }
                        }
                    });
                if available >= NARROW {
                    ui.widget(InspectorDividerSpec {
                        available,
                        leading,
                        requested: requested_handle,
                    });
                }
            }
            result
        }).inner
    })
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
