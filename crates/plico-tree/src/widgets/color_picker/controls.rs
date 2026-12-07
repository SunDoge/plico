use std::{cell::Cell, time::Duration};

use plico::{Animation, Easing, ValueChannel};
use plico_renderer::{KeyPhase, PointerButton, PointerPhase, SemanticNode, SemanticRole, UiEvent};

use super::paint::{self, Channel};
use crate::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Response, Scene,
    Size, Ui, Widget, WidgetSpec,
    style::{BoxStyle, FlexDirection, Length},
    widgets::{Slider, slider, slider::SliderWidget},
};

#[derive(Clone, PartialEq)]
pub(super) struct Square {
    pub(super) label: String,
    pub(super) description: String,
    pub(super) hue: u32,
    pub(super) value: [f64; 2],
    pub(super) height: f32,
}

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
        BoxStyle {
            width: Length::Percent(100.),
            height: self.props.height.into(),
            ..BoxStyle::default()
        }
        .to_taffy_flex(FlexDirection::Row)
    }

    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        constraints.constrain(Size::new(constraints.min.width, self.props.height))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let [s, v] = self.props.value;
        paint::saturation(cx, scene, self.props.hue, s, v);
    }

    fn interactive(&self) -> bool {
        true
    }
    fn focusable(&self) -> bool {
        true
    }

    fn pointer_cursor(&self) -> Option<crate::CursorStyle> {
        Some(crate::CursorStyle::Crosshair)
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
            UiEvent::Key(key)
                if cx.focused() && key.phase == KeyPhase::Down && key.modifiers.is_empty() =>
            {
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
        node.role = SemanticRole::Slider;
        node.label = Some(self.props.label.clone());
        node.value = Some(self.props.description.clone());
        node.min_numeric_value = Some(0.);
        node.max_numeric_value = Some(100.);
        node.numeric_value = Some((self.props.value[0] * 100.).round());
        node.numeric_value_step = Some(1.);
    }

    crate::impl_widget_any!();
}

impl WidgetSpec for Square {
    type Widget = SquareWidget;
    type Response = Option<[f64; 2]>;

    fn mount(self) -> (SquareWidget, Self::Response) {
        (
            SquareWidget {
                props: self,
                dragging: false,
                pending: None,
            },
            None,
        )
    }

    fn update(self, widget: &mut SquareWidget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.props.height != self.height {
            dirty |= DirtyFlags::LAYOUT;
        }
        if widget.props != self {
            widget.props = self;
            dirty |= DirtyFlags::PAINT | DirtyFlags::ACCESS;
        }
        (dirty, widget.pending.take())
    }
}

#[track_caller]
pub(super) fn channel_slider(
    ui: &mut Ui<'_>,
    label: &str,
    value: &mut f64,
    max: f64,
    track: Channel,
) -> bool {
    let spacing = f32::from(ui.theme().metrics.spacing);
    let slider = slider(label, value, 0. ..=max)
        .width_full()
        .height(spacing * 4.)
        .channel_inset(spacing * 1.5);
    ui.widget(ChannelSpec {
        slider,
        track,
        now: ui.now(),
    })
    .1
    .changed()
}

struct ChannelSpec<'a> {
    slider: Slider<'a>,
    track: Channel,
    now: Duration,
}

struct ChannelWidget {
    slider: SliderWidget,
    track: Channel,
    press: Cell<ValueChannel>,
}

impl Widget for ChannelWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.slider.taffy_style()
    }
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.slider.layout(cx, constraints)
    }
    fn interactive(&self) -> bool {
        self.slider.interactive()
    }
    fn focusable(&self) -> bool {
        self.slider.focusable()
    }
    fn pointer_cursor(&self) -> Option<crate::CursorStyle> {
        self.slider.pointer_cursor()
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let mut channel = self.press.get();
        let (growth, moving) = channel.sample(
            cx.now(),
            f32::from(cx.pressed()),
            Animation::tween(Duration::from_millis(150), Easing::EaseOut),
            cx.display_preferences().reduce_motion,
        );
        self.press.set(channel);
        if moving {
            cx.repaint_next_frame();
        }
        let fraction = (self.slider.value - self.slider.min) / (self.slider.max - self.slider.min);
        paint::channel(cx, scene, self.track, fraction, 1. + 0.2 * growth);
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let mut result = self.slider.on_event(cx, event);
        // The knob animates even if the press or release does not change the value.
        if result.handled
            && let UiEvent::Pointer(pointer) = event
            && matches!(
                pointer.phase,
                PointerPhase::Down | PointerPhase::Up | PointerPhase::Cancel
            )
        {
            result.request_paint = true;
        }
        result
    }

    fn set_numeric_value(&mut self, value: f64) -> EventResult {
        self.slider.set_numeric_value(value)
    }
    fn step_numeric_value(&mut self, increase: bool) -> EventResult {
        self.slider.step_numeric_value(increase)
    }

    fn accessibility(&self, cx: &AccessCx<'_>, node: &mut SemanticNode) {
        self.slider.accessibility(cx, node);
    }

    crate::impl_widget_any!();
}

impl WidgetSpec for ChannelSpec<'_> {
    type Widget = ChannelWidget;
    type Response = Response;

    fn mount(self) -> (ChannelWidget, Response) {
        let (slider, response) = self.slider.mount();
        (
            ChannelWidget {
                slider,
                track: self.track,
                press: Cell::new(ValueChannel::new(0., self.now)),
            },
            response,
        )
    }

    fn update(self, widget: &mut ChannelWidget) -> (DirtyFlags, Response) {
        let (mut dirty, response) = self.slider.update(&mut widget.slider);
        if widget.track != self.track {
            widget.track = self.track;
            dirty |= DirtyFlags::PAINT;
        }
        (dirty, response)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Swatch {
    pub(super) rgba: u32,
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) radius: f32,
    pub(super) checker: f64,
}

impl Swatch {
    #[track_caller]
    pub(super) fn show(self, ui: &mut Ui<'_>) {
        ui.widget(self);
    }
}

impl Widget for Swatch {
    fn taffy_style(&self) -> taffy::Style {
        BoxStyle {
            width: self.width.into(),
            height: self.height.into(),
            shrink: 0.,
            ..BoxStyle::default()
        }
        .to_taffy_flex(FlexDirection::Row)
    }

    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        constraints.constrain(Size::new(self.width, self.height))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        paint::swatch(cx, scene, self.rgba, self.radius, self.checker);
    }

    crate::impl_widget_any!();
}

impl WidgetSpec for Swatch {
    type Widget = Self;
    type Response = ();

    fn mount(self) -> (Self, ()) {
        (self, ())
    }

    fn update(self, widget: &mut Self) -> (DirtyFlags, ()) {
        let dirty = if widget.width != self.width || widget.height != self.height {
            DirtyFlags::LAYOUT | DirtyFlags::PAINT
        } else if *widget != self {
            DirtyFlags::PAINT
        } else {
            DirtyFlags::empty()
        };
        *widget = self;
        (dirty, ())
    }
}
