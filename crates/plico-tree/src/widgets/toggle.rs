//! Owned `switch(...)` and `checkbox(...)` controlled toggle builders.

use plico_renderer::BoxContour;
use std::cell::Cell;

use crate::widget::prelude::*;
use kurbo::Vec2;
use plico::CheckState;
use plico_renderer::TextContext;

use super::control_label::{ControlLabel, Fit};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ToggleKind {
    Switch,
    Checkbox,
}

pub struct ToggleWidget {
    kind: ToggleKind,
    pub label: String,
    state: CheckState,
    pub disabled: bool,
    read_only: bool,
    font_size: f32,
    gap: f32,
    direction: plico::Direction,
    pending_toggle: bool,
    checkbox_press: bool,
    feedback: Feedback,
    indicator_only: bool,
    paragraph: ControlLabel,
    size: [Length; 2],
    label_width: Option<f32>,
}

#[derive(Clone, Copy)]
struct Transition {
    from: [f32; 2],
    start: Duration,
    sampled_until: Duration,
}

#[derive(Default)]
struct Feedback(Cell<Option<Transition>>);

fn marks(state: CheckState) -> [f32; 2] {
    [
        f32::from(state == CheckState::On),
        f32::from(state == CheckState::Mixed),
    ]
}

impl Transition {
    fn sample(self, state: CheckState, now: Duration) -> ([f32; 2], bool) {
        let t = (now.saturating_sub(self.start).as_secs_f64() / 0.14).min(1.);
        let target = marks(state);
        if t >= 1. {
            return (target, false);
        }
        let amount = plico::Easing::EaseOut.sample(t) as f32;
        (
            std::array::from_fn(|i| self.from[i] + (target[i] - self.from[i]) * amount),
            true,
        )
    }
}

impl Feedback {
    fn retarget(&mut self, old: CheckState, now: Duration) {
        // An input can reverse the toggle before the projected frame time.
        let (from, start) = match self.0.get() {
            Some(motion) => {
                let at = now.max(motion.sampled_until);
                (motion.sample(old, at).0, at)
            }
            None => (marks(old), now),
        };
        self.0.set(Some(Transition {
            from,
            start,
            sampled_until: start,
        }));
    }

    fn sample(&self, state: CheckState, cx: &mut PaintCx<'_>) -> [f32; 2] {
        if !cx.display_preferences().reduce_motion
            && let Some(mut motion) = self.0.get()
        {
            motion.sampled_until = motion.sampled_until.max(cx.presentation_time());
            let (values, active) = motion.sample(state, motion.sampled_until);
            if active {
                self.0.set(Some(motion));
                cx.repaint_next_frame();
                return values;
            }
        }
        self.0.set(None);
        marks(state)
    }
}

impl ToggleWidget {
    pub(super) fn is_checked(&self) -> bool {
        self.state == CheckState::On
    }

    fn indicator_dimensions(&self, theme: &Theme) -> (f32, f32) {
        let unit = f32::from(theme.metrics.space(1));
        match self.kind {
            ToggleKind::Switch if theme.metrics.desktop_chrome => (unit * 9.5, unit * 5.5),
            ToggleKind::Checkbox if theme.metrics.desktop_chrome => (unit * 3.5, unit * 3.5),
            ToggleKind::Switch => (unit * 9., unit * 5.),
            ToggleKind::Checkbox => (unit * 4., unit * 4.),
        }
    }
    fn label_layout(
        &self,
        text: &mut TextContext,
        color: [u8; 4],
    ) -> plico_renderer::text::ShapedParagraph {
        self.paragraph.resolve(
            text,
            &self.label,
            self.font_size,
            400,
            color,
            self.label_width.map_or(Fit::Natural, Fit::Wrap),
        )
    }
}

impl Widget for ToggleWidget {
    fn activate(&mut self) -> EventResult {
        if self.disabled || self.read_only {
            return EventResult::IGNORED;
        }
        self.pending_toggle = true;
        EventResult::REBUILD
    }

    fn focusable(&self) -> bool {
        !self.disabled && !self.read_only
    }

    fn pointer_cursor(&self) -> Option<CursorStyle> {
        (!self.disabled && !self.read_only).then_some(CursorStyle::Pointer)
    }

    fn interactive(&self) -> bool {
        !self.disabled && !self.read_only
    }

    fn taffy_style(&self) -> taffy::Style {
        let dimension = |length| match length {
            Length::Auto => taffy::Dimension::auto(),
            Length::Px(px) => taffy::Dimension::length(px),
            Length::Percent(percent) => taffy::Dimension::percent(percent / 100.),
        };
        taffy::Style {
            size: crate::style::taffy_size(dimension(self.size[0]), dimension(self.size[1])),
            ..taffy::Style::DEFAULT
        }
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let (ind_w, ind_h) = self.indicator_dimensions(cx.theme());
        let [width, height] = self.size;
        let mut natural = Size::new(ind_w, ind_h.max(24.));
        if !self.indicator_only && !self.label.is_empty() {
            let available =
                BoxStyle::resolve_axis(width, constraints.max.width, constraints.max.width)
                    .clamp(constraints.min.width, constraints.max.width);
            self.label_width = available
                .is_finite()
                .then_some((available - ind_w - self.gap).max(0.));
            let rgba = cx.theme().resolve_rgba(Color::Foreground).to_be_bytes();
            let layout = self.label_layout(cx.text(), rgba);
            natural.width += self.gap + layout.width().ceil();
            natural.height = natural.height.max(layout.height().ceil());
        }
        constraints.constrain(Size::new(
            BoxStyle::resolve_axis(width, constraints.max.width, natural.width),
            BoxStyle::resolve_axis(height, constraints.max.height, natural.height),
        ))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let rect = cx.rect();
        let rtl = self.direction.is_rtl();
        let (ind_w, ind_h) = self.indicator_dimensions(cx.theme());
        let indicator_x = if rtl {
            rect.x1 - f64::from(ind_w)
        } else {
            rect.x0
        };
        let label_layout = (!self.indicator_only && !self.label.is_empty()).then(|| {
            let rgba = cx.theme().resolve_rgba(Color::Foreground).to_be_bytes();
            self.label_layout(cx.text(), rgba)
        });
        let label_top = rect.y0
            + label_layout
                .as_ref()
                .map_or(0., |l| l.center_offset(rect.height() as f32));
        let marker_center = label_layout.as_ref().map_or(rect.center().y, |l| {
            label_top + f64::from(l.first_line_height()) * 0.5
        });
        let y = marker_center - f64::from(ind_h) * 0.5;
        let indicator = Rect::new(
            indicator_x,
            y,
            indicator_x + f64::from(ind_w),
            y + f64::from(ind_h),
        );
        match self.kind {
            ToggleKind::Switch => {
                // MyGO ui/widgets.go coreSwitch at e577a4d (third_party/mygo-LICENSE).
                let position = self.feedback.sample(self.state, cx)[0];
                let border = cx.color(Color::Border).components;
                let text = cx.color(Color::Foreground).components;
                let accent = cx.color(Color::Accent).components;
                let track_color = peniko::Color::new(std::array::from_fn(|i| {
                    let off = border[i] * 0.85 + text[i] * 0.15;
                    off + (accent[i] - off) * position
                }));
                let (width, height) = (f64::from(ind_w), f64::from(ind_h));
                let radius = (height * 0.5) as f32;
                scene.draw_box_fill(
                    Affine::IDENTITY,
                    BoxContour::new(indicator, radius).smoothing(0.),
                    track_color,
                );
                let position = f64::from(if rtl { 1. - position } else { position });
                let knob_x = indicator_x + height * 0.5 + position * (width - height);
                let knob_radius = if cx.theme().metrics.desktop_chrome {
                    (height * 0.5 - 1.).max(0.)
                } else {
                    height * 0.4
                };
                let knob = Rect::from_center_size(
                    (knob_x, y + height * 0.5),
                    (2. * knob_radius, 2. * knob_radius),
                );
                scene.draw_box_shadow(
                    Affine::IDENTITY,
                    knob + Vec2::new(0., 1.),
                    peniko::Color::BLACK.multiply_alpha(0.25),
                    plico_renderer::ShadowProfile::new(knob_radius, 1.5),
                );
                scene.fill_fractional_rounded_rect(
                    Affine::IDENTITY,
                    knob.to_rounded_rect(knob_radius),
                    peniko::Color::WHITE,
                );
            }
            ToggleKind::Checkbox => {
                let marks = self.feedback.sample(self.state, cx);
                super::checkbox_face::paint(cx, scene, indicator, marks, self.disabled);
            }
        }

        let Some(layout) = label_layout else {
            return;
        };
        let gap = f64::from(self.gap);
        let label_bounds = if rtl {
            Rect::new(rect.x0, rect.y0, (indicator_x - gap).max(rect.x0), rect.y1)
        } else {
            Rect::new((indicator.x1 + gap).min(rect.x1), rect.y0, rect.x1, rect.y1)
        };
        let x = if rtl {
            label_bounds.x1 - f64::from(layout.width())
        } else {
            label_bounds.x0
        };
        let needs_clip = f64::from(layout.width()) > label_bounds.width()
            || f64::from(layout.height()) > label_bounds.height();
        if needs_clip {
            scene.push_clip(&label_bounds);
        }
        layout.draw(cx.text(), scene, Affine::translate((x, label_top)));
        if needs_clip {
            scene.pop_layer();
        }
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if self.disabled || self.read_only {
            return EventResult::IGNORED;
        }
        match event {
            UiEvent::Pointer(ev)
                if ev.phase == PointerPhase::Down && ev.button == Some(PointerButton::Primary) =>
            {
                cx.focus_self();
                if self.kind == ToggleKind::Checkbox {
                    self.checkbox_press = true;
                    return EventResult::HANDLED;
                }
                self.pending_toggle = true;
                EventResult::REBUILD
            }
            UiEvent::Pointer(ev) if ev.phase == PointerPhase::Up && self.checkbox_press => {
                self.checkbox_press = false;
                if cx
                    .rect()
                    .contains(kurbo::Point::new(ev.position.x, ev.position.y))
                {
                    self.pending_toggle = true;
                    EventResult::REBUILD
                } else {
                    EventResult::HANDLED
                }
            }
            UiEvent::Pointer(ev) if ev.phase == PointerPhase::Cancel && self.checkbox_press => {
                self.checkbox_press = false;
                EventResult::HANDLED
            }
            UiEvent::Key(ev)
                if cx.focused()
                    && ev.phase == KeyPhase::Down
                    && matches!(ev.key.as_str(), " " | "Space" | "Enter") =>
            {
                self.pending_toggle = true;
                EventResult::REBUILD
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = match self.kind {
            ToggleKind::Switch => SemanticRole::Switch,
            ToggleKind::Checkbox => SemanticRole::CheckBox,
        };
        node.label = Some(self.label.clone());
        node.disabled = self.disabled;
        node.states.read_only = self.read_only;
        use plico_renderer::SemanticToggleState;
        node.states.checked = Some(match self.state {
            CheckState::Off => SemanticToggleState::Off,
            CheckState::On => SemanticToggleState::On,
            CheckState::Mixed => SemanticToggleState::Mixed,
        });
    }
}

/// Controlled checkbox value. Switches use the Boolean variant.
pub enum CheckboxValue<'a> {
    Boolean(&'a mut bool),
    State(&'a mut CheckState),
}

impl CheckboxValue<'_> {
    fn state(&self) -> CheckState {
        match self {
            Self::Boolean(checked) => {
                if **checked {
                    CheckState::On
                } else {
                    CheckState::Off
                }
            }
            Self::State(state) => **state,
        }
    }

    fn flip(self) -> CheckState {
        let state = if self.state() == CheckState::On {
            CheckState::Off
        } else {
            CheckState::On
        };
        match self {
            Self::Boolean(checked) => *checked = state == CheckState::On,
            Self::State(value) => *value = state,
        }
        state
    }
}

impl<'a> From<&'a mut bool> for CheckboxValue<'a> {
    fn from(value: &'a mut bool) -> Self {
        Self::Boolean(value)
    }
}

impl<'a> From<&'a mut CheckState> for CheckboxValue<'a> {
    fn from(value: &'a mut CheckState) -> Self {
        Self::State(value)
    }
}

/// Owned builder for controlled `switch` / `checkbox` controls.
#[must_use = "call .show(ui) to render"]
#[derive(plico::Defaults)]
#[required(kind, label, value)]
pub struct Toggle<'t> {
    kind: ToggleKind,
    key: Option<Key>,
    label: Cow<'t, str>,
    value: CheckboxValue<'t>,
    disabled: bool,
    read_only: bool,
    font_size: Option<f32>,
    gap: Option<f32>,
    direction: Option<plico::Direction>,
    indicator_only: bool,
    now: Duration,
    #[initial([Length::Auto; 2])]
    size: [Length; 2],
}

impl<'t> Toggle<'t> {
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.size[0] = width.into();
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.size[1] = height.into();
        self
    }

    plico::builder_setters! {
        font_size(size: f32) => font_size = Some(size);
        key(key: impl Hash) => key = Some(Key::of(key));
        direction(direction: plico::Direction) => direction = Some(direction);
        /// Space between the indicator and its label in logical pixels.
        gap(gap: f32) => gap = Some(gap.max(0.));
        disabled(disabled: bool);
        /// Present a value without allowing activation or taking keyboard focus.
        read_only(read_only: bool);
        /// Paint only the control indicator and retain the accessible name.
        indicator_only() => indicator_only = true;
    }

    pub fn show(self, ui: &mut Ui<'_>) -> Response {
        self.show_id(ui).1
    }

    pub fn show_id(mut self, ui: &mut Ui<'_>) -> (NodeId, Response) {
        self.font_size
            .get_or_insert_with(|| f32::from(ui.theme().metrics.font_size));
        self.gap
            .get_or_insert_with(|| f32::from(ui.theme().metrics.space(2)));
        self.direction.get_or_insert_with(|| ui.direction());
        self.now = ui.now();
        let (id, mut resp) = ui.widget(self);
        if !resp.enabled && ui.is_focused(id) {
            ui.tree.set_focus(None);
        }
        resp.sync_interaction(ui, id);
        (id, resp)
    }
}

leaf_component!(Toggle<'_> => Response);

impl WidgetSpec for Toggle<'_> {
    crate::widget::keyed_spec!(ToggleWidget => Response);

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            ToggleWidget {
                kind: self.kind,
                label: self.label.into_owned(),
                state: self.value.state(),
                disabled: self.disabled,
                read_only: self.read_only,
                font_size: self.font_size.unwrap_or(14.),
                gap: self.gap.unwrap_or(8.),
                direction: self.direction.unwrap_or(plico::Direction::Ltr),
                pending_toggle: false,
                checkbox_press: false,
                feedback: Feedback::default(),
                indicator_only: self.indicator_only,
                paragraph: ControlLabel::default(),
                size: self.size,
                label_width: None,
            },
            Response::idle(!self.disabled && !self.read_only),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        let direction = self.direction.unwrap_or(plico::Direction::Ltr);
        dirty.update(&mut widget.direction, direction, DirtyFlags::PAINT);
        let enabled = !self.disabled && !self.read_only;
        let toggled = std::mem::take(&mut widget.pending_toggle) && enabled;
        let state = if toggled {
            self.value.flip()
        } else {
            self.value.state()
        };
        if !enabled {
            widget.checkbox_press = false;
        }
        dirty |= update_fields!(widget, self, PAINT_ACCESS => read_only);
        if dirty.update(&mut widget.kind, self.kind, DirtyFlags::ALL) {
            widget.feedback = Feedback::default();
        } else if widget.state != state {
            widget.feedback.retarget(widget.state, self.now);
        }
        let font_size = self.font_size.unwrap_or(14.);
        let gap = self.gap.unwrap_or(8.);
        dirty.update(&mut widget.font_size, font_size, DirtyFlags::LAYOUT_PAINT);
        dirty.update(&mut widget.gap, gap, DirtyFlags::LAYOUT_PAINT);
        dirty.update(&mut widget.state, state, DirtyFlags::PAINT);
        dirty |= update_fields!(widget, self, PAINT => disabled);
        dirty |= update_fields!(widget, self, LAYOUT_PAINT => size);
        if update_fields!(widget, self, indicator_only) {
            widget.paragraph = ControlLabel::default();
            dirty |= DirtyFlags::LAYOUT_PAINT;
        }
        if dirty.update_text(&mut widget.label, self.label, DirtyFlags::LAYOUT_PAINT) {
            widget.paragraph = ControlLabel::default();
        }
        (
            dirty,
            Response {
                changed: toggled,
                clicked: toggled,
                enabled,
                ..Response::default()
            },
        )
    }
}

/// Declare a controlled switch.
#[inline]
pub fn switch<'t>(label: impl Into<Cow<'t, str>>, value: &'t mut bool) -> Toggle<'t> {
    new_toggle(ToggleKind::Switch, label.into(), value.into())
}

/// Declare a controlled checkbox.
#[inline]
pub fn checkbox<'t>(
    label: impl Into<Cow<'t, str>>,
    value: impl Into<CheckboxValue<'t>>,
) -> Toggle<'t> {
    new_toggle(ToggleKind::Checkbox, label.into(), value.into())
}

#[inline]
fn new_toggle<'t>(kind: ToggleKind, label: Cow<'t, str>, value: CheckboxValue<'t>) -> Toggle<'t> {
    Toggle::with_defaults(kind, label, value)
}
