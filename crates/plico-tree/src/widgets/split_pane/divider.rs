//! Divider input uses the position from the most recent layout, in leading DIPs.

use kurbo::{Affine, Rect, Stroke};
use peniko::Fill;
use plico::{SplitAxis, widgets::SplitGeometry};
use plico_renderer::{
    KeyPhase, PointerButton, PointerEvent, PointerPhase, SemanticNode, SemanticRole, UiEvent,
    platform::event::PointerId,
};

use crate::{
    AccessCx, BoxConstraints, Color, CursorStyle, DirtyFlags, EventCx, EventResult, LayoutCx,
    PaintCx, Scene, Size, Widget, WidgetSpec, style::resolve_color,
};

use super::Options;
use crate::widgets::click_sequence::ClickSequence;

#[derive(Clone, Copy)]
struct Drag {
    pointer: PointerId,
    offset: f32,
    double_click: bool,
    moved: bool,
}

pub(super) struct Divider {
    options: Options,
    label: String,
    value: f32,
    position: f32,
    room: f32,
    step: f32,
    geometry: Option<SplitGeometry>,
    pending: Option<f32>,
    drag: Option<Drag>,
    clicks: ClickSequence,
}

impl Divider {
    pub(super) fn measure(&mut self, geometry: SplitGeometry, leading: f32, room: f32, step: f32) {
        self.position = leading;
        self.geometry = Some(geometry);
        self.room = room;
        self.step = step;
    }

    fn cursor(&self) -> CursorStyle {
        match self.options.axis {
            SplitAxis::Horizontal => CursorStyle::EwResize,
            SplitAxis::Vertical => CursorStyle::NsResize,
        }
    }

    fn limits(&self) -> [f32; 2] {
        self.geometry.map_or([0., 0.], |g| {
            [
                g.minimum.min(self.position).min(self.room),
                g.maximum.max(self.position).min(self.room),
            ]
        })
    }

    fn position_value(&mut self, value: f32) -> EventResult {
        let [min, max] = self.limits();
        let displayed = value.clamp(min, max);
        if (displayed - self.position).abs() <= 1e-4 {
            return EventResult::HANDLED;
        }
        self.geometry
            .and_then(|geometry| geometry.binding(displayed))
            .map_or(EventResult::HANDLED, |value| self.queue(value))
    }

    fn queue(&mut self, value: f32) -> EventResult {
        if (value - self.value).abs() > 1e-4 {
            self.pending = Some(value);
            EventResult::REBUILD
        } else {
            EventResult::HANDLED
        }
    }

    fn offset(&self, cx: &EventCx<'_>, ev: &PointerEvent) -> f32 {
        let center = cx.rect().center();
        let delta = match self.options.axis {
            SplitAxis::Horizontal => ev.position.x - center.x,
            SplitAxis::Vertical => ev.position.y - center.y,
        } as f32;
        if self.options.reversed() {
            -delta
        } else {
            delta
        }
    }

    fn drag_to(&mut self, cx: &EventCx<'_>, ev: &PointerEvent, drag: &mut Drag) -> EventResult {
        let delta = self.offset(cx, ev) - drag.offset;
        if delta.abs() > 1e-4 {
            drag.moved = true;
            self.clicks.clear();
        }
        self.position_value(self.position + delta)
    }
}

impl Widget for Divider {
    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        constraints.min
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let rect = cx.rect();
        let active = cx.hovered() || cx.pressed();
        if active || self.options.gap.is_none() {
            let center = rect.center();
            let line = match self.options.axis {
                SplitAxis::Horizontal => {
                    Rect::new(center.x - 0.5, rect.y0, center.x + 0.5, rect.y1)
                }
                SplitAxis::Vertical => Rect::new(rect.x0, center.y - 0.5, rect.x1, center.y + 0.5),
            };
            let color = if active { Color::Accent } else { Color::Border };
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                resolve_color(cx.theme(), color),
                None,
                &line,
            );
        }
        if cx.focus_visible() {
            scene.stroke(
                &Stroke::new(1.5),
                Affine::IDENTITY,
                resolve_color(cx.theme(), Color::Focus),
                None,
                &rect.inset(-1.),
            );
        }
    }

    fn is_inert(&self) -> bool {
        self.options.moving
    }

    fn focusable(&self) -> bool {
        true
    }

    fn interactive(&self) -> bool {
        true
    }

    fn pointer_cursor(&self) -> Option<CursorStyle> {
        Some(self.cursor())
    }

    fn captured_cursor(&self) -> Option<CursorStyle> {
        self.drag.map(|_| self.cursor())
    }

    fn set_numeric_value(&mut self, value: f64) -> EventResult {
        if value.is_finite() {
            self.position_value(value as f32)
        } else {
            EventResult::IGNORED
        }
    }

    fn step_numeric_value(&mut self, increase: bool) -> EventResult {
        self.position_value(self.position + if increase { self.step } else { -self.step })
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        match event {
            UiEvent::Pointer(ev)
                if ev.phase == PointerPhase::Down && ev.button == Some(PointerButton::Primary) =>
            {
                if self.drag.is_some() {
                    return EventResult::HANDLED;
                }
                cx.focus_self();
                let double_click = self.clicks.press(ev, cx.now(), cx.multi_click_settings) == 2;
                self.drag = Some(Drag {
                    pointer: ev.properties.id,
                    offset: self.offset(cx, ev),
                    double_click,
                    moved: false,
                });
                EventResult::HANDLED
            }
            UiEvent::Pointer(ev) => {
                let Some(mut drag) = self.drag.filter(|drag| drag.pointer == ev.properties.id)
                else {
                    return EventResult::IGNORED;
                };
                match ev.phase {
                    PointerPhase::Move => {
                        let result = self.drag_to(cx, ev, &mut drag);
                        self.drag = Some(drag);
                        result
                    }
                    PointerPhase::Up => {
                        self.drag = None;
                        if drag.double_click
                            && !drag.moved
                            && (self.offset(cx, ev) - drag.offset).abs() <= 1e-4
                            && let (Some(reset), Some(geometry)) =
                                (self.options.reset, self.geometry)
                        {
                            self.clicks.clear();
                            return self.queue(geometry.reset(reset));
                        }
                        self.drag_to(cx, ev, &mut drag)
                    }
                    PointerPhase::Cancel => {
                        self.drag = None;
                        self.clicks.clear();
                        EventResult::HANDLED
                    }
                    _ => EventResult::IGNORED,
                }
            }
            UiEvent::Key(ev)
                if cx.focused() && ev.phase == KeyPhase::Down && ev.modifiers.is_empty() =>
            {
                match (self.options.axis, ev.key.as_str()) {
                    (_, "Home") => self.position_value(self.limits()[0]),
                    (_, "End") => self.position_value(self.limits()[1]),
                    (SplitAxis::Horizontal, "ArrowRight") => {
                        self.step_numeric_value(!self.options.reversed())
                    }
                    (SplitAxis::Horizontal, "ArrowLeft") => {
                        self.step_numeric_value(self.options.reversed())
                    }
                    (SplitAxis::Vertical, "ArrowUp") => self.step_numeric_value(false),
                    (SplitAxis::Vertical, "ArrowDown") => self.step_numeric_value(true),
                    _ => EventResult::IGNORED,
                }
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Separator;
        node.label = Some(self.label.clone());
        let [min, max] = self.limits();
        node.numeric_value = Some(f64::from(self.position));
        node.min_numeric_value = Some(f64::from(min));
        node.max_numeric_value = Some(f64::from(max));
        node.numeric_value_step = Some(f64::from(self.step));
        node.states.slider_vertical = Some(self.options.axis == SplitAxis::Vertical);
    }

    crate::impl_widget_any!();
}

pub(super) struct DividerSpec<'a> {
    pub(super) options: Options,
    pub(super) label: &'a str,
    pub(super) value: f32,
}

impl WidgetSpec for DividerSpec<'_> {
    type Widget = Divider;
    type Response = Option<f32>;

    fn mount(self) -> (Divider, Self::Response) {
        (
            Divider {
                options: self.options,
                label: self.label.to_owned(),
                value: self.value,
                position: 0.,
                room: 0.,
                step: 0.,
                geometry: None,
                pending: None,
                drag: None,
                clicks: ClickSequence::default(),
            },
            None,
        )
    }

    fn update(self, divider: &mut Divider) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if divider.options != self.options {
            divider.options = self.options;
            dirty |= DirtyFlags::PAINT | DirtyFlags::ACCESS;
        }
        if divider.label != self.label {
            self.label.clone_into(&mut divider.label);
            dirty |= DirtyFlags::ACCESS;
        }
        divider.value = self.value;
        (dirty, divider.pending.take())
    }
}
