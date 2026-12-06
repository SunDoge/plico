//! Pointer and keyboard inspection for a retained plot area.

use kurbo::{Affine, Stroke};
use plico_renderer::{KeyPhase, PointerPhase, SemanticNode, UiEvent};

use crate::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Scene, Size, Ui,
    Widget, WidgetSpec,
    widgets::{Flex, FlexWidget},
};

/// An event for a plot inspector. Pointer fractions use chart coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Inspection {
    Point([f32; 2]),
    Leave,
    Previous,
    Next,
    First,
    Last,
    Clear,
}

struct Inspector {
    area: FlexWidget,
    keyboard: bool,
    point: Option<[f32; 2]>,
    event: Option<Inspection>,
    value: Option<String>,
}

impl Widget for Inspector {
    fn presentation(&self) -> crate::Presentation {
        self.area.presentation()
    }

    fn taffy_style(&self) -> taffy::Style {
        self.area.taffy_style()
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.area.layout(cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        self.area.paint(cx, scene);
        if self.keyboard && cx.focused() {
            scene.stroke(
                &Stroke::new(1.),
                Affine::IDENTITY,
                crate::style::resolve_color(cx.theme(), crate::Color::Accent),
                None,
                &cx.rect().inflate(-0.5, -0.5),
            );
        }
    }

    fn accessibility(&self, cx: &AccessCx<'_>, node: &mut SemanticNode) {
        self.area.accessibility(cx, node);
        node.states.focusable_collection = self.keyboard;
        node.value.clone_from(&self.value);
    }

    fn clips_children(&self) -> bool {
        self.area.clips_children()
    }

    fn focusable(&self) -> bool {
        self.keyboard
    }

    fn interactive(&self) -> bool {
        true
    }

    fn pointer_cursor(&self) -> Option<crate::CursorStyle> {
        None
    }

    fn hover_changed(&mut self, hovered: bool) -> bool {
        if !hovered && self.point.take().is_some() {
            self.event = Some(Inspection::Leave);
            return true;
        }
        false
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let inspection = match event {
            UiEvent::Pointer(event)
                if matches!(event.phase, PointerPhase::Move | PointerPhase::Down) =>
            {
                let bounds = cx.rect();
                if bounds.is_zero_area() {
                    return EventResult::IGNORED;
                }
                let x = (event.position.x - bounds.x0) / bounds.width();
                let y = 1. - (event.position.y - bounds.y0) / bounds.height();
                let point = [x as f32, y as f32];
                if self.point == Some(point) {
                    return EventResult::IGNORED;
                }
                self.point = Some(point);
                Inspection::Point(point)
            }
            UiEvent::Key(key)
                if self.keyboard
                    && cx.focused()
                    && key.phase == KeyPhase::Down
                    && key.modifiers.is_empty() =>
            {
                match key.key.as_str() {
                    "ArrowLeft" => Inspection::Previous,
                    "ArrowRight" => Inspection::Next,
                    "Home" => Inspection::First,
                    "End" => Inspection::Last,
                    "Escape" => Inspection::Clear,
                    _ => return EventResult::IGNORED,
                }
            }
            _ => return EventResult::IGNORED,
        };
        self.event = Some(inspection);
        EventResult::REBUILD
    }

    crate::impl_widget_any!();
}

struct Spec {
    area: Flex,
    keyboard: bool,
    value: Option<String>,
}

impl WidgetSpec for Spec {
    type Widget = Inspector;
    type Response = Option<Inspection>;

    fn explicit_key(&self) -> Option<crate::Key> {
        self.area.explicit_key()
    }

    fn mount(self) -> (Inspector, Self::Response) {
        let (area, _) = self.area.mount();
        (
            Inspector {
                area,
                keyboard: self.keyboard,
                point: None,
                event: None,
                value: self.value,
            },
            None,
        )
    }

    fn update(self, widget: &mut Inspector) -> (DirtyFlags, Self::Response) {
        let (mut dirty, _) = self.area.update(&mut widget.area);
        if widget.keyboard != self.keyboard {
            widget.keyboard = self.keyboard;
            dirty |= DirtyFlags::ACCESS | DirtyFlags::PAINT;
        }
        if widget.value != self.value {
            widget.value = self.value;
            dirty |= DirtyFlags::ACCESS;
        }
        (dirty, widget.event.take())
    }
}

/// Declare a measured area with normalized pointer events and optional
/// keyboard navigation. The callback receives a new event once.
#[track_caller]
pub fn inspect<R>(
    ui: &mut Ui<'_>,
    area: Flex,
    keyboard: bool,
    value: Option<String>,
    body: impl FnOnce(&mut Ui<'_>, Option<Inspection>) -> R,
) -> R {
    let (id, event) = ui.widget(Spec {
        area,
        keyboard,
        value,
    });
    ui.with_parent(id, |ui| body(ui, event))
}
