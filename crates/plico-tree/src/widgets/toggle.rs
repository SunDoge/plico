//! Owned `switch(...)` and `checkbox(...)` controlled toggle builders.

use std::borrow::Cow;
use std::hash::Hash;
use std::sync::Arc;

use kurbo::{Affine, Circle, Rect};
use peniko::Fill;
use plico::CheckState;
use plico_renderer::{
    KeyPhase, PointerButton, PointerPhase, Scene, UiEvent,
    corner_shape::corner_shape,
    style::{CornerRadii, TextAlign},
    text::{brush_for_color, layout_text_styled, single_line_text_metrics},
};

use crate::{
    key::Key,
    style::{Color, resolve_color},
    ui::Ui,
    widget::{
        BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Response, Size,
        Widget, WidgetSpec,
    },
};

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
    font_size: f32,
    direction: plico::Direction,
    pending_toggle: bool,
    checkbox_press: bool,
    indicator_only: bool,
    cached_arc: Arc<str>,
}

impl ToggleWidget {
    pub(super) fn is_checked(&self) -> bool {
        self.state == CheckState::On
    }

    fn indicator_dimensions(&self, theme: &crate::Theme) -> (f32, f32, f32) {
        match self.kind {
            ToggleKind::Switch => (36., 20., 8.),
            ToggleKind::Checkbox => {
                let size = f32::from(theme.metrics.space(4));
                (size, size, f32::from(theme.metrics.space(2)))
            }
        }
    }
}

impl Widget for ToggleWidget {
    fn activate(&mut self) -> EventResult {
        if self.disabled {
            return EventResult::IGNORED;
        }
        self.pending_toggle = true;
        EventResult::REBUILD
    }

    fn focusable(&self) -> bool {
        !self.disabled
    }

    fn pointer_cursor(&self) -> Option<crate::CursorStyle> {
        (!self.disabled).then_some(crate::CursorStyle::Pointer)
    }

    fn interactive(&self) -> bool {
        !self.disabled
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let (ind_w, ind_h, gap) = self.indicator_dimensions(cx.theme());
        if self.indicator_only {
            return constraints.constrain(Size::new(ind_w, ind_h.max(24.)));
        }
        if self.cached_arc.as_ref() != self.label.as_str() {
            self.cached_arc = Arc::from(self.label.as_str());
        }
        let rgba = brush_for_color(resolve_color(cx.theme(), Color::Foreground));
        let layout = layout_text_styled(
            cx.text(),
            self.cached_arc.clone(),
            self.font_size,
            400.,
            false,
            None,
            TextAlign::Start,
            rgba,
            Arc::from([]),
            None,
            None,
        );
        let w = ind_w
            + if self.label.is_empty() {
                0.
            } else {
                gap + layout.width().ceil()
            };
        let h = ind_h.max(layout.height().ceil()).max(24.);
        constraints.constrain(Size::new(w, h))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let rect = cx.rect();
        let rtl = self.direction == plico::Direction::Rtl;
        let (ind_w, _, gap) = self.indicator_dimensions(cx.theme());
        let indicator_x = if rtl {
            rect.x1 - f64::from(ind_w)
        } else {
            rect.x0
        };
        match self.kind {
            ToggleKind::Switch => {
                let checked = self.state == CheckState::On;
                let track_color = resolve_color(
                    cx.theme(),
                    if checked {
                        Color::Accent
                    } else {
                        Color::Border
                    },
                );
                let y = rect.y0 + (rect.height() - 20.) * 0.5;
                let track = Rect::new(indicator_x, y, indicator_x + 36., y + 20.);
                let shape = corner_shape(track, CornerRadii::uniform(10.), 0.);
                scene.fill(Fill::NonZero, Affine::IDENTITY, track_color, None, &shape);
                let knob_x = indicator_x + if checked ^ rtl { 26. } else { 10. };
                let knob = Circle::new((knob_x, y + 10.), 8.);
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    peniko::Color::WHITE,
                    None,
                    &knob,
                );
            }
            ToggleKind::Checkbox => {
                super::checkbox_face::paint(cx, scene, indicator_x, self.state, self.disabled)
            }
        }

        if self.indicator_only || self.label.is_empty() {
            return;
        }
        let arc = if self.cached_arc.as_ref() == self.label.as_str() {
            self.cached_arc.clone()
        } else {
            Arc::from(self.label.as_str())
        };
        let rgba = brush_for_color(resolve_color(cx.theme(), Color::Foreground));
        let layout = layout_text_styled(
            cx.text(),
            arc,
            self.font_size,
            400.,
            false,
            None,
            TextAlign::Start,
            rgba,
            Arc::from([]),
            None,
            None,
        );
        let glyph_scene = cx.text().glyph_scene(&layout);
        let x = if rtl {
            indicator_x - f64::from(gap + layout.width())
        } else {
            indicator_x + f64::from(ind_w + gap)
        };
        let y_off = single_line_text_metrics(&layout, rect.height() as f32)
            .map_or(0., |m| f64::from(m.line_box[1]));
        scene.append_cached_scene(
            (*glyph_scene).clone(),
            Affine::translate((x, rect.y0 + y_off)),
        );
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if self.disabled {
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

    fn accessibility(&self, _cx: &crate::AccessCx<'_>, node: &mut plico_renderer::SemanticNode) {
        node.role = match self.kind {
            ToggleKind::Switch => plico_renderer::SemanticRole::Switch,
            ToggleKind::Checkbox => plico_renderer::SemanticRole::CheckBox,
        };
        node.label = Some(self.label.clone());
        node.disabled = self.disabled;
        use plico_renderer::SemanticToggleState;
        node.states.checked = Some(match self.state {
            CheckState::Off => SemanticToggleState::Off,
            CheckState::On => SemanticToggleState::On,
            CheckState::Mixed => SemanticToggleState::Mixed,
        });
    }

    crate::impl_widget_any!();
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
pub struct Toggle<'t> {
    kind: ToggleKind,
    key: Option<Key>,
    label: Cow<'t, str>,
    value: CheckboxValue<'t>,
    disabled: bool,
    font_size: Option<f32>,
    direction: Option<plico::Direction>,
    indicator_only: bool,
}

impl<'t> Toggle<'t> {
    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn direction(mut self, direction: plico::Direction) -> Self {
        self.direction = Some(direction);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Paint only the control indicator and retain the accessible name.
    pub fn indicator_only(mut self) -> Self {
        self.indicator_only = true;
        self
    }

    #[track_caller]
    pub fn show(mut self, ui: &mut Ui<'_>) -> Response {
        if self.font_size.is_none() {
            self.font_size = Some(f32::from(ui.theme().metrics.font_size));
        }
        if self.direction.is_none() {
            self.direction = ui.env::<plico::Direction>().copied();
        }
        let (id, mut resp) = ui.widget(self);
        resp.hovered = ui.is_hovered(id);
        resp.focused = ui.is_focused(id);
        resp
    }
}

impl WidgetSpec for Toggle<'_> {
    type Widget = ToggleWidget;
    type Response = Response;

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        let s = self.label.into_owned();
        let cached_arc = Arc::from(s.as_str());
        (
            ToggleWidget {
                kind: self.kind,
                label: s,
                state: self.value.state(),
                disabled: self.disabled,
                font_size: self.font_size.unwrap_or(14.),
                direction: self.direction.unwrap_or(plico::Direction::Ltr),
                pending_toggle: false,
                checkbox_press: false,
                indicator_only: self.indicator_only,
                cached_arc,
            },
            Response {
                enabled: !self.disabled,
                ..Response::default()
            },
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        let direction = self.direction.unwrap_or(plico::Direction::Ltr);
        if widget.direction != direction {
            widget.direction = direction;
            dirty |= DirtyFlags::PAINT;
        }
        let toggled = std::mem::take(&mut widget.pending_toggle) && !self.disabled;
        let state = if toggled {
            self.value.flip()
        } else {
            self.value.state()
        };
        if self.disabled {
            widget.checkbox_press = false;
        }
        if widget.state != state || widget.disabled != self.disabled {
            widget.state = state;
            widget.disabled = self.disabled;
            dirty |= DirtyFlags::PAINT;
        }
        if widget.indicator_only != self.indicator_only {
            widget.indicator_only = self.indicator_only;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.label.as_str() != self.label.as_ref() {
            widget.label.clear();
            widget.label.push_str(&self.label);
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (
            dirty,
            Response {
                changed: toggled,
                clicked: toggled,
                enabled: !self.disabled,
                ..Response::default()
            },
        )
    }
}

/// Declare a controlled switch.
#[inline]
pub fn switch<'t>(label: impl Into<Cow<'t, str>>, value: &'t mut bool) -> Toggle<'t> {
    Toggle {
        kind: ToggleKind::Switch,
        key: None,
        label: label.into(),
        value: value.into(),
        disabled: false,
        font_size: None,
        direction: None,
        indicator_only: false,
    }
}

/// Declare a controlled checkbox.
#[inline]
pub fn checkbox<'t>(
    label: impl Into<Cow<'t, str>>,
    value: impl Into<CheckboxValue<'t>>,
) -> Toggle<'t> {
    Toggle {
        kind: ToggleKind::Checkbox,
        key: None,
        label: label.into(),
        value: value.into(),
        disabled: false,
        font_size: None,
        direction: None,
        indicator_only: false,
    }
}
