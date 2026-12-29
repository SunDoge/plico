use crate::widget::prelude::*;

use super::paint::{self, Channel};
use crate::{style::FlexDirection, widgets::slider};

#[derive(Clone, PartialEq)]
pub(super) struct Square {
    pub(super) label: String,
    pub(super) description: String,
    pub(super) hue: u32,
    pub(super) value: [f64; 2],
    pub(super) height: f32,
}

#[derive(plico::Defaults)]
#[required(props)]
pub(super) struct SquareWidget {
    props: Square,
    dragging: bool,
    pending: Option<[f64; 2]>,
}

impl SquareWidget {
    fn change(&mut self, value: [f64; 2]) -> EventResult {
        let value = value.map(|value| value.clamp(0., 1.));
        if value == self.props.value {
            return EventResult::HANDLED;
        }
        self.pending = Some(value);
        EventResult::REBUILD
    }
}

impl Widget for SquareWidget {
    fn taffy_style(&self) -> taffy::Style {
        BoxStyle::default()
            .size(FULL, self.props.height)
            .to_taffy_flex(FlexDirection::Row)
    }

    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        constraints.constrain(Size::new(constraints.min.width, self.props.height))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let [s, v] = self.props.value;
        paint::saturation(cx, scene, self.props.hue, s, v);
    }

    crate::widget::capabilities!(interactive = true, focusable = true);
    fn pointer_cursor(&self) -> Option<CursorStyle> {
        Some(CursorStyle::Crosshair)
    }

    fn set_numeric_value(&mut self, value: f64) -> EventResult {
        if !value.is_finite() {
            return EventResult::IGNORED;
        }
        self.change([value / 100., self.props.value[1]])
    }

    fn step_numeric_value(&mut self, increase: bool) -> EventResult {
        self.set_numeric_value(self.props.value[0] * 100. + if increase { 1. } else { -1. })
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        match event {
            UiEvent::Pointer(pointer) => {
                match pointer.phase {
                    PointerPhase::Down if pointer.button == Some(PointerButton::Primary) => {
                        self.dragging = true;
                        cx.focus_self();
                    }
                    PointerPhase::Move if self.dragging => {}
                    PointerPhase::Up if self.dragging => self.dragging = false,
                    PointerPhase::Cancel if self.dragging => {
                        self.dragging = false;
                        return EventResult::HANDLED;
                    }
                    _ => return EventResult::IGNORED,
                }
                let bounds = cx.rect();
                if bounds.width() <= 0. || bounds.height() <= 0. {
                    return EventResult::HANDLED;
                }
                self.change([
                    (pointer.position.x - bounds.x0) / bounds.width(),
                    (bounds.y1 - pointer.position.y) / bounds.height(),
                ])
            }
            UiEvent::Key(key) if cx.focused() && key.is_plain_press() => {
                let [s, v] = self.props.value;
                match key.key.as_str() {
                    "ArrowLeft" => self.change([s - 0.01, v]),
                    "ArrowRight" => self.change([s + 0.01, v]),
                    "ArrowDown" => self.change([s, v - 0.01]),
                    "ArrowUp" => self.change([s, v + 0.01]),
                    _ => EventResult::IGNORED,
                }
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.set_role_and_label(SemanticRole::Slider, &self.props.label);
        node.value = Some(self.props.description.clone());
        node.set_numeric_range((self.props.value[0] * 100.).round(), 0. ..=100., Some(1.));
    }
}

impl WidgetSpec for Square {
    type Widget = SquareWidget;
    type Response = Option<[f64; 2]>;

    fn mount(self) -> (SquareWidget, Self::Response) {
        (SquareWidget::with_defaults(self), None)
    }

    fn update(self, widget: &mut SquareWidget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        dirty |= DirtyFlags::LAYOUT.only_if(widget.props.height != self.height);
        dirty.update(&mut widget.props, self, DirtyFlags::PAINT_ACCESS);
        (dirty, widget.pending.take())
    }
}

pub(super) fn channel_slider(
    ui: &mut Ui<'_>,
    label: &str,
    value: &mut f64,
    max: f64,
    track: Channel,
) -> bool {
    let spacing = f32::from(ui.theme().metrics.spacing);
    slider(label, value, 0. ..=max)
        .size(FULL, spacing * 4.)
        .channel_inset(spacing * 1.5)
        .color_channel(track, paint::channel)
        .show(ui)
        .changed()
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Swatch {
    pub(super) rgba: u32,
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) radius: f32,
    pub(super) checker: f64,
}

leaf_component!(Swatch => ());

impl Swatch {
    pub(super) fn show(self, ui: &mut Ui<'_>) {
        ui.widget(self);
    }
}

impl Widget for Swatch {
    fn taffy_style(&self) -> taffy::Style {
        BoxStyle::default()
            .size(self.width, self.height)
            .shrink(0.)
            .to_taffy_flex(FlexDirection::Row)
    }

    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        constraints.constrain(Size::new(self.width, self.height))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        paint::swatch(cx, scene, self.rgba, self.radius, self.checker);
    }
}

impl WidgetSpec for Swatch {
    retain_fields!(Self {
        LAYOUT_PAINT => width, height;
        PAINT => rgba, radius, checker;
    });
}
