use std::time::Duration;

use plico::{Color, Position};
use plico_renderer::{PointerEvent, SemanticNode, SemanticRole, UiEvent};

use super::spring::{AxisDrag, DragSpring, primary_or_touch};
use super::{drawer::DrawerPanel, sheet::SheetPanel};
use crate::style::FlexDirection;
use crate::{
    AccessCx, BoxConstraints, BoxStyle, DirtyFlags, EventCx, EventResult, LayoutCx, Length, NodeId,
    PaintCx, Presentation, Scene, Size, Ui, Widget, WidgetSpec,
};

pub(super) enum SlidePanelKind {
    Drawer(DrawerPanel),
    Sheet(SheetPanel),
}

pub(super) struct SlidePanel {
    label: String,
    size: Size,
    kind: SlidePanelKind,
}

impl SlidePanel {
    pub(super) fn new(label: &str, size: Size, kind: SlidePanelKind) -> Self {
        Self {
            label: label.to_owned(),
            size,
            kind,
        }
    }

    pub(super) fn show(self, ui: &mut Ui<'_>, x: f32, y: f32) -> NodeId {
        let (node, ()) = ui.widget(self);
        let presentation = Presentation::default().translated(x, y);
        if ui.tree.pod(node).presentation != presentation {
            ui.tree.pod_mut(node).presentation = presentation;
            ui.tree.mark_dirty(node, GEOMETRY_DIRTY);
        }
        node
    }

    fn box_style(&self) -> BoxStyle {
        BoxStyle {
            width: Length::Px(self.size.width),
            height: Length::Px(self.size.height),
            background: Some(match &self.kind {
                SlidePanelKind::Sheet(sheet) => sheet.background,
                SlidePanelKind::Drawer(_) => Color::Surface,
            }),
            radius: match self.kind {
                SlidePanelKind::Drawer(_) => 0.,
                SlidePanelKind::Sheet(_) => 16.,
            },
            position: Position::Relative,
            ..BoxStyle::default()
        }
    }
}

const GEOMETRY_DIRTY: DirtyFlags = DirtyFlags::LAYOUT
    .union(DirtyFlags::PAINT)
    .union(DirtyFlags::ACCESS);

pub(super) struct SlidePanelWidget {
    panel: SlidePanel,
}

impl SlidePanelWidget {
    pub(super) fn left(&self) -> f32 {
        match &self.panel.kind {
            SlidePanelKind::Drawer(drawer) => drawer.base_left,
            SlidePanelKind::Sheet(_) => 0.,
        }
    }
}

impl WidgetSpec for SlidePanel {
    type Widget = SlidePanelWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, ()) {
        (SlidePanelWidget { panel: self }, ())
    }

    fn update(mut self, widget: &mut Self::Widget) -> (DirtyFlags, ()) {
        let old = &widget.panel;
        let mut dirty = DirtyFlags::empty();
        if self.label != old.label {
            dirty |= DirtyFlags::ACCESS;
        }
        let placement_changed = match (&self.kind, &old.kind) {
            (SlidePanelKind::Drawer(new), SlidePanelKind::Drawer(old)) => {
                (new.base_left - old.base_left).abs() > 0.5 || new.end != old.end
            }
            (SlidePanelKind::Sheet(new), SlidePanelKind::Sheet(old)) => {
                if new.background != old.background {
                    dirty |= DirtyFlags::PAINT;
                }
                (new.vh - old.vh).abs() > 0.5
            }
            _ => true,
        };
        if placement_changed
            || (self.size.width - old.size.width).abs() > 0.5
            || (self.size.height - old.size.height).abs() > 0.5
        {
            dirty |= GEOMETRY_DIRTY;
        } else {
            self.size = old.size;
            match (&mut self.kind, &old.kind) {
                (SlidePanelKind::Drawer(new), SlidePanelKind::Drawer(old)) => {
                    new.base_left = old.base_left;
                }
                (SlidePanelKind::Sheet(new), SlidePanelKind::Sheet(old)) => new.vh = old.vh,
                _ => {}
            }
        }
        widget.panel = self;
        (dirty, ())
    }
}

impl Widget for SlidePanelWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.panel.box_style().to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, _constraints: BoxConstraints) -> Size {
        let size = self.panel.size;
        cx.layout_children(self.taffy_style(), BoxConstraints::tight(size));
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.panel.box_style());
        cx.paint_children(scene);
    }

    crate::widget::capabilities!(interactive = true);

    fn gesture_slop(&self, _down: &PointerEvent) -> f64 {
        match self.panel.kind {
            SlidePanelKind::Drawer(_) => 6.,
            SlidePanelKind::Sheet(_) => f64::from(super::sheet::DRAG_THRESHOLD.next_up()),
        }
    }

    fn gesture_axis(&self, _down: &plico_renderer::PointerEvent) -> Option<crate::GestureAxis> {
        Some(match self.panel.kind {
            SlidePanelKind::Drawer(_) => crate::GestureAxis::Horizontal,
            SlidePanelKind::Sheet(_) => crate::GestureAxis::Vertical,
        })
    }

    fn observe_pointer_down(&mut self, cx: &mut EventCx<'_>, event: &PointerEvent) {
        match &mut self.panel.kind {
            SlidePanelKind::Drawer(drawer) => drawer.observe_pointer_down(cx, event),
            SlidePanelKind::Sheet(sheet) => {
                if primary_or_touch(event) {
                    sheet.observe_pointer_down(cx, event);
                }
            }
        }
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        match &mut self.panel.kind {
            SlidePanelKind::Drawer(drawer) => drawer.on_event(cx, event, self.panel.size.width),
            SlidePanelKind::Sheet(sheet) => sheet.on_event(cx, event),
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Dialog;
        node.label = Some(self.panel.label.clone());
    }
}

/// Motion along the closing axis of a drawer or sheet.
pub(super) struct SlideState {
    pub(super) spring: DragSpring,
    pub(super) drag: AxisDrag,
    pub(super) target: f32,
    pub(super) was_open: bool,
    pub(super) dismiss_requested: bool,
}

impl SlideState {
    pub(super) fn new(closed: f32) -> Self {
        Self {
            spring: DragSpring::new(closed),
            drag: AxisDrag::default(),
            target: closed,
            was_open: false,
            dismiss_requested: false,
        }
    }

    pub(super) fn sync(
        &mut self,
        now: Duration,
        open: &mut bool,
        closed: f32,
        initial_target: f32,
        no_dismiss: bool,
    ) {
        if *open && !self.was_open {
            self.spring.position = closed;
            self.spring.velocity = 0.;
            self.retarget(now, initial_target);
            self.dismiss_requested = false;
        } else if !*open && self.was_open {
            self.retarget(now, closed);
        } else if !*open && self.target != closed {
            // A hidden panel must follow the viewport edge even before its
            // first opening. Preserve the visible extent during dismissal.
            self.spring.position += closed - self.target;
            self.target = closed;
        }
        self.was_open = *open;

        if std::mem::take(&mut self.dismiss_requested) && !no_dismiss {
            *open = false;
            self.was_open = false;
            self.retarget(now, closed);
        }
    }

    pub(super) fn close(&mut self, now: Duration, closed: f32) {
        self.was_open = false;
        self.drag.end();
        self.retarget(now, closed);
    }

    fn retarget(&mut self, now: Duration, target: f32) {
        self.target = target;
        self.spring.last_time = Some(now);
    }

    pub(super) fn begin_drag(
        &mut self,
        event: &PointerEvent,
        now: Duration,
        along: f32,
        dragging: bool,
    ) {
        self.drag
            .begin(event, now, &mut self.spring, along, dragging);
    }

    pub(super) fn step(&mut self, spring: [f32; 2], now: Duration, reduce_motion: bool) -> bool {
        self.spring
            .step(spring, now, self.target, self.drag.dragging, reduce_motion)
    }
}
