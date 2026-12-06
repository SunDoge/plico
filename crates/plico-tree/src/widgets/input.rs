//! Owned `text_input(...)` controlled single-line text field.

use std::any::Any;
use std::borrow::Cow;
use std::hash::Hash;
use std::sync::Arc;

use kurbo::{Affine, Line, Stroke};
use plico_renderer::{
    KeyPhase, PointerButton, PointerPhase, Scene, UiEvent,
    style::TextAlign,
    text::{brush_for_color, layout_text_styled, single_line_text_metrics},
};

use crate::{
    impl_box_style_methods,
    key::Key,
    style::{BoxStyle, Color, Edges, resolve_color},
    ui::Ui,
    widget::{
        BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Response, Size,
        Widget, WidgetSpec,
    },
};

pub struct TextInputWidget {
    pub label: String,
    pub value: String,
    pub placeholder: String,
    pub style: BoxStyle,
    font_size: f32,
    pending_text: Option<String>,
    cached_arc: Arc<str>,
}

impl Widget for TextInputWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(crate::style::FlexDirection::Row)
    }

    fn focusable(&self) -> bool {
        !self.style.disabled
    }

    fn interactive(&self) -> bool {
        !self.style.disabled
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let min_h = match self.style.min_height {
            crate::Length::Px(v) => v,
            _ => f32::from(cx.theme().metrics.control_height),
        };
        let w = match self.style.width {
            crate::Length::Px(v) => v,
            crate::Length::Percent(p) if constraints.max.width.is_finite() => {
                constraints.max.width * (p / 100.)
            }
            _ => 220.,
        };
        constraints.constrain(Size::new(w, min_h))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let mut style = self.style;
        style.background.get_or_insert(Color::Panel);
        if style.border_width == 0. {
            style.border_width = 1.;
        }
        style.border_color = Some(if cx.focused() {
            Color::Accent
        } else {
            Color::Border
        });
        cx.paint_box(scene, &style);

        let (display, color) = if self.value.is_empty() {
            (self.placeholder.as_str(), Color::Muted)
        } else {
            (self.value.as_str(), Color::Foreground)
        };

        let rect = cx.rect();
        let x0 = rect.x0 + f64::from(style.padding.left);
        let mut caret_x = x0;

        if !display.is_empty() {
            let arc = if !self.value.is_empty() && self.cached_arc.as_ref() == display {
                self.cached_arc.clone()
            } else {
                Arc::from(display)
            };
            let rgba = brush_for_color(resolve_color(cx.theme(), color));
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
            let y_off = single_line_text_metrics(&layout, rect.height() as f32)
                .map_or(0., |m| f64::from(m.line_box[1]));
            scene.append_cached_scene(
                (*glyph_scene).clone(),
                Affine::translate((x0, rect.y0 + y_off)),
            );
            if !self.value.is_empty() {
                caret_x = x0 + f64::from(layout.width());
            }
        }

        if cx.focused() && !style.disabled {
            let caret = Line::new((caret_x, rect.y0 + 6.), (caret_x, rect.y1 - 6.));
            scene.stroke(
                &Stroke::new(1.5),
                Affine::IDENTITY,
                resolve_color(cx.theme(), Color::Accent),
                None,
                &caret,
            );
        }
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if self.style.disabled {
            return EventResult::IGNORED;
        }
        match event {
            UiEvent::Pointer(ev)
                if ev.phase == PointerPhase::Down && ev.button == Some(PointerButton::Primary) =>
            {
                cx.focus_self();
                EventResult {
                    handled: true,
                    request_paint: true,
                    ..EventResult::IGNORED
                }
            }
            UiEvent::Key(ev) if cx.focused() && ev.phase == KeyPhase::Down => {
                let mut buf = self
                    .pending_text
                    .take()
                    .unwrap_or_else(|| self.value.clone());
                if ev.key == "Backspace" {
                    if buf.pop().is_some() {
                        self.pending_text = Some(buf);
                        return EventResult::REBUILD;
                    }
                    return EventResult::HANDLED;
                }
                if !ev.modifiers.control()
                    && !ev.modifiers.meta()
                    && !ev.modifiers.alt()
                    && ev.key.chars().count() == 1
                {
                    buf.push_str(&ev.key);
                    self.pending_text = Some(buf);
                    return EventResult::REBUILD;
                }
                EventResult::IGNORED
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &crate::AccessCx<'_>, node: &mut plico_renderer::SemanticNode) {
        node.role = plico_renderer::SemanticRole::TextInput;
        node.label = Some(self.label.clone());
        node.value = Some(self.value.clone());
        node.disabled = self.style.disabled;
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Owned controlled text input builder.
#[must_use = "call .show(ui) to render"]
pub struct TextInput<'t> {
    key: Option<Key>,
    label: Cow<'t, str>,
    value: &'t mut String,
    placeholder: Cow<'t, str>,
    style: BoxStyle,
    font_size: Option<f32>,
}

impl<'t> TextInput<'t> {
    impl_box_style_methods!(style);

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn placeholder(mut self, text: impl Into<Cow<'t, str>>) -> Self {
        self.placeholder = text.into();
        self
    }

    #[track_caller]
    pub fn show(mut self, ui: &mut Ui<'_>) -> Response {
        let m = ui.theme().metrics;
        if self.font_size.is_none() {
            self.font_size = Some(f32::from(m.font_size));
        }
        if self.style.radius == 0. {
            self.style.radius = f32::from(m.radius);
        }
        if self.style.padding == Edges::all(0.) {
            self.style.padding = Edges::new(6., 10., 6., 10.);
        }
        let (id, mut resp) = ui.widget(self);
        resp.hovered = ui.is_hovered(id);
        resp.focused = ui.is_focused(id);
        resp
    }
}

impl WidgetSpec for TextInput<'_> {
    type Widget = TextInputWidget;
    type Response = Response;

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        let cached_arc = Arc::from(self.value.as_str());
        (
            TextInputWidget {
                label: self.label.into_owned(),
                value: self.value.clone(),
                placeholder: self.placeholder.into_owned(),
                style: self.style,
                font_size: self.font_size.unwrap_or(14.),
                pending_text: None,
                cached_arc,
            },
            Response {
                enabled: !self.style.disabled,
                ..Response::default()
            },
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        let mut changed = false;
        if let Some(next) = widget.pending_text.take()
            && !self.style.disabled
        {
            *self.value = next;
            changed = true;
        }
        if widget.value != *self.value {
            widget.value.clone_from(self.value);
            widget.cached_arc = Arc::from(widget.value.as_str());
            dirty |= DirtyFlags::PAINT;
        }
        if widget.placeholder.as_str() != self.placeholder.as_ref() {
            widget.placeholder.clear();
            widget.placeholder.push_str(&self.placeholder);
            dirty |= DirtyFlags::PAINT;
        }
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (
            dirty,
            Response {
                changed,
                enabled: !self.style.disabled,
                ..Response::default()
            },
        )
    }
}

/// Declare a controlled single-line text input.
#[inline]
pub fn text_input<'t>(label: impl Into<Cow<'t, str>>, value: &'t mut String) -> TextInput<'t> {
    TextInput {
        key: None,
        label: label.into(),
        value,
        placeholder: Cow::Borrowed(""),
        style: BoxStyle::default(),
        font_size: None,
    }
}
