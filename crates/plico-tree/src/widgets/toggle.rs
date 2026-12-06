//! Owned `switch(...)` and `checkbox(...)` controlled toggle builders.

use std::any::Any;
use std::borrow::Cow;
use std::hash::Hash;
use std::sync::Arc;

use kurbo::{Affine, Circle, Rect};
use peniko::Fill;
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
    pub checked: bool,
    pub disabled: bool,
    font_size: f32,
    pending_toggle: bool,
    cached_arc: Arc<str>,
}

impl Widget for ToggleWidget {
    fn focusable(&self) -> bool {
        !self.disabled
    }

    fn interactive(&self) -> bool {
        !self.disabled
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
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
        let (ind_w, ind_h): (f32, f32) = match self.kind {
            ToggleKind::Switch => (36., 20.),
            ToggleKind::Checkbox => (16., 16.),
        };
        let w = ind_w + 8. + layout.width().ceil();
        let h = ind_h.max(layout.height().ceil()).max(24.);
        constraints.constrain(Size::new(w, h))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let rect = cx.rect();
        let track_color = if self.checked {
            resolve_color(cx.theme(), Color::Accent)
        } else {
            resolve_color(cx.theme(), Color::Border)
        };
        match self.kind {
            ToggleKind::Switch => {
                let y = rect.y0 + (rect.height() - 20.) * 0.5;
                let track = Rect::new(rect.x0, y, rect.x0 + 36., y + 20.);
                let shape = corner_shape(track, CornerRadii::uniform(10.), 0.);
                scene.fill(Fill::NonZero, Affine::IDENTITY, track_color, None, &shape);
                let knob_x = if self.checked {
                    rect.x0 + 26.
                } else {
                    rect.x0 + 10.
                };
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
                let y = rect.y0 + (rect.height() - 16.) * 0.5;
                let box_rect = Rect::new(rect.x0, y, rect.x0 + 16., y + 16.);
                let shape = corner_shape(box_rect, CornerRadii::uniform(4.), 1.0);
                scene.fill(Fill::NonZero, Affine::IDENTITY, track_color, None, &shape);
            }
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
        let ind_w = match self.kind {
            ToggleKind::Switch => 36.,
            ToggleKind::Checkbox => 16.,
        };
        let y_off = single_line_text_metrics(&layout, rect.height() as f32)
            .map_or(0., |m| f64::from(m.line_box[1]));
        scene.append_cached_scene(
            (*glyph_scene).clone(),
            Affine::translate((rect.x0 + ind_w + 8., rect.y0 + y_off)),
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
                self.pending_toggle = true;
                EventResult::REBUILD
            }
            UiEvent::Key(ev)
                if cx.focused()
                    && ev.phase == KeyPhase::Down
                    && matches!(ev.key.as_str(), " " | "Enter") =>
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
        node.states.checked = Some(if self.checked {
            plico_renderer::SemanticToggleState::On
        } else {
            plico_renderer::SemanticToggleState::Off
        });
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Owned builder for controlled `switch` / `checkbox` controls.
#[must_use = "call .show(ui) to render"]
pub struct Toggle<'t> {
    kind: ToggleKind,
    key: Option<Key>,
    label: Cow<'t, str>,
    value: &'t mut bool,
    disabled: bool,
    font_size: Option<f32>,
}

impl<'t> Toggle<'t> {
    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[track_caller]
    pub fn show(mut self, ui: &mut Ui<'_>) -> Response {
        if self.font_size.is_none() {
            self.font_size = Some(f32::from(ui.theme().metrics.font_size));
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
                checked: *self.value,
                disabled: self.disabled,
                font_size: self.font_size.unwrap_or(14.),
                pending_toggle: false,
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
        let toggled = !self.disabled && std::mem::take(&mut widget.pending_toggle);
        if toggled {
            *self.value = !*self.value;
        }
        if widget.checked != *self.value || widget.disabled != self.disabled {
            widget.checked = *self.value;
            widget.disabled = self.disabled;
            dirty |= DirtyFlags::PAINT;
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
        value,
        disabled: false,
        font_size: None,
    }
}

/// Declare a controlled checkbox.
#[inline]
pub fn checkbox<'t>(label: impl Into<Cow<'t, str>>, value: &'t mut bool) -> Toggle<'t> {
    Toggle {
        kind: ToggleKind::Checkbox,
        key: None,
        label: label.into(),
        value,
        disabled: false,
        font_size: None,
    }
}
