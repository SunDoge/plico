//! The thumb is the only drag origin. Visual motion stays inside the track.

use std::cell::RefCell;

use kurbo::{Affine, BezPath, Rect, Stroke};
use plico_renderer::{PointerButton, PointerPhase, Scene, SemanticNode, SemanticRole, UiEvent};

use super::ActionState;
use crate::{
    AccessCx, Align, BoxConstraints, Color, DirtyFlags, EventCx, EventResult, Justify, LayoutCx,
    Length, LiquidGlass, PaintCx, Size, Ui, Widget, WidgetSpec,
    style::{BoxStyle, FlexDirection, resolve_color},
    widgets::text,
};

const HEIGHT: f32 = 44.;
const LARGE_HEIGHT: f32 = 96.;
const THRESHOLD: f32 = 0.9;

struct SlideToConfirmWidget {
    label: String,
    width: f32,
    height: f32,
    disabled: bool,
    dragging: bool,
    drag_start_x: f64,
    progress: f32,
    confirmed: bool,
    success: bool,
    motion: RefCell<plico::ValueChannel>,
    taffy_layout: super::super::flex::TaffyLayout,
}

impl Widget for SlideToConfirmWidget {
    fn taffy_style(&self) -> taffy::Style {
        BoxStyle {
            width: Length::Px(self.width),
            height: Length::Px(self.height),
            radius: self.height * 0.5,
            align: Some(Align::Center),
            justify: Some(Justify::Center),
            material: Some(LiquidGlass::regular()),
            ..BoxStyle::default()
        }
        .to_taffy_flex(FlexDirection::Row)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let root_style = self.taffy_style();
        self.taffy_layout.run(root_style, cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let style = BoxStyle {
            width: Length::Px(self.width),
            height: Length::Px(self.height),
            radius: self.height * 0.5,
            background: Some(Color::Control),
            border_width: 1.,
            border_color: Some(Color::Border),
            material: Some(LiquidGlass::regular()),
            ..BoxStyle::default()
        };
        cx.paint_box(scene, &style);
        cx.paint_children(scene);
        let now = cx.now();
        let mut motion = self.motion.borrow_mut();
        let target = if self.success { 1. } else { self.progress };
        let (shown, moving) = motion.sample(
            now,
            target,
            plico::Animation::SNAPPY,
            self.dragging || cx.display_preferences().reduce_motion,
        );
        if moving {
            cx.repaint_next_frame();
        }
        let rect = cx.rect();
        let inset = if self.height == LARGE_HEIGHT { 4. } else { 2. };
        let diameter = (rect.height() - 2. * inset).max(0.);
        let travel = (rect.width() - rect.height()).max(0.);
        let left = rect.x0 + inset + f64::from(shown.clamp(0., 1.)) * travel;
        let thumb = Rect::new(left, rect.y0 + inset, left + diameter, rect.y1 - inset);
        let (fill, ink) = if self.success {
            (Color::Success, Color::OnAccent)
        } else {
            (Color::Surface, Color::Foreground)
        };
        scene.fill(
            peniko::Fill::NonZero,
            Affine::IDENTITY,
            resolve_color(cx.theme(), fill),
            None,
            &thumb.to_rounded_rect(diameter * 0.5),
        );
        let center = thumb.center();
        let mut arrow = BezPath::new();
        if self.success {
            arrow.move_to((center.x - 5., center.y));
            arrow.line_to((center.x - 1., center.y + 4.));
            arrow.line_to((center.x + 6., center.y - 4.));
        } else {
            arrow.move_to((center.x - 2., center.y - 5.));
            arrow.line_to((center.x + 3., center.y));
            arrow.line_to((center.x - 2., center.y + 5.));
        }
        scene.stroke(
            &Stroke::new(1.6).with_caps(kurbo::Cap::Round),
            Affine::IDENTITY,
            resolve_color(cx.theme(), ink),
            None,
            &arrow,
        );
    }

    fn focusable(&self) -> bool {
        !self.disabled
    }

    fn interactive(&self) -> bool {
        !self.disabled
    }

    fn activate(&mut self) -> EventResult {
        if self.disabled {
            return EventResult::IGNORED;
        }
        self.confirmed = true;
        EventResult::REBUILD
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if self.disabled {
            return EventResult::IGNORED;
        }
        match event {
            UiEvent::Pointer(ev) => match ev.phase {
                PointerPhase::Down
                    if ev.button == Some(PointerButton::Primary)
                        && ev.position.x <= cx.rect().x0 + cx.rect().height() =>
                {
                    cx.focus_self();
                    self.dragging = true;
                    self.drag_start_x = ev.position.x;
                    EventResult::HANDLED
                }
                PointerPhase::Move if self.dragging => {
                    let travel = (cx.rect().width() - cx.rect().height()).max(1.);
                    self.progress =
                        ((ev.position.x - self.drag_start_x) / travel).clamp(0., 1.) as f32;
                    EventResult {
                        handled: true,
                        request_paint: true,
                        ..EventResult::IGNORED
                    }
                }
                PointerPhase::Up | PointerPhase::Cancel if self.dragging => {
                    self.dragging = false;
                    if ev.phase == PointerPhase::Up && self.progress >= THRESHOLD {
                        self.confirmed = true;
                        self.progress = 0.;
                        EventResult::REBUILD
                    } else {
                        self.progress = 0.;
                        EventResult {
                            handled: true,
                            request_paint: true,
                            ..EventResult::IGNORED
                        }
                    }
                }
                _ => EventResult::IGNORED,
            },
            UiEvent::Key(ev)
                if cx.focused()
                    && ev.phase == plico_renderer::KeyPhase::Down
                    && matches!(ev.key.as_str(), "Enter" | " ") =>
            {
                self.activate()
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Button;
        node.label = Some(self.label.clone());
        node.disabled = self.disabled;
    }

    crate::impl_widget_any!();
}

struct SlideToConfirmSpec<'a> {
    label: &'a str,
    width: f32,
    height: f32,
    disabled: bool,
    success: bool,
    now: std::time::Duration,
}

impl WidgetSpec for SlideToConfirmSpec<'_> {
    type Widget = SlideToConfirmWidget;
    type Response = bool;

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            SlideToConfirmWidget {
                label: self.label.to_owned(),
                width: self.width,
                height: self.height,
                disabled: self.disabled,
                dragging: false,
                drag_start_x: 0.,
                progress: 0.,
                confirmed: false,
                success: self.success,
                motion: RefCell::new(plico::ValueChannel::new(f32::from(self.success), self.now)),
                taffy_layout: Default::default(),
            },
            false,
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.label != self.label || widget.disabled != self.disabled {
            self.label.clone_into(&mut widget.label);
            widget.disabled = self.disabled;
            dirty |= DirtyFlags::ACCESS;
        }
        if widget.width != self.width || widget.height != self.height {
            widget.width = self.width;
            widget.height = self.height;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.success != self.success {
            widget.success = self.success;
            dirty |= DirtyFlags::PAINT;
        }
        let confirmed = std::mem::take(&mut widget.confirmed);
        (dirty, confirmed)
    }
}

/// Drag-to-confirm glass pill control.
#[track_caller]
pub fn slide_to_confirm(ui: &mut Ui<'_>, label: &str, state: ActionState, width: f32) -> bool {
    slide(ui, label, state, width, HEIGHT)
}

/// Larger alarm-style pill sharing the same input and settle behavior.
#[track_caller]
pub fn slide_to_confirm_xl(ui: &mut Ui<'_>, label: &str, state: ActionState, width: f32) -> bool {
    slide(ui, label, state, width, LARGE_HEIGHT)
}

#[track_caller]
fn slide(ui: &mut Ui<'_>, label: &str, state: ActionState, width: f32, height: f32) -> bool {
    let now = ui.now();
    let (_, confirmed, ()) = ui.container(
        SlideToConfirmSpec {
            label,
            width: width.max(height + 36.),
            height,
            disabled: state != ActionState::Idle,
            success: state == ActionState::Success,
            now,
        },
        |ui| {
            text(label)
                .font_size(if height == LARGE_HEIGHT { 20. } else { 14. })
                .weight(600)
                .color(Color::Muted)
                .semantic_hidden()
                .show(ui);
        },
    );
    confirmed
}
