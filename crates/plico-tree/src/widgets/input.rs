//! Owned `text_input(...)` controlled single-line text field with IME & navigation support.

use std::borrow::Cow;
use std::hash::Hash;
use std::sync::Arc;

use kurbo::{Affine, Line, Stroke};
use plico_renderer::{
    ImeEvent, KeyPhase, PointerButton, PointerPhase, Scene, UiEvent,
    style::TextAlign,
    text::{brush_for_color, layout_text_styled, single_line_text_metrics},
};

pub use plico::InputNavigation;

use crate::{
    impl_box_style_methods,
    key::Key,
    style::{BoxStyle, Color, Edges, resolve_color},
    ui::Ui,
    widget::{
        BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Size, Widget,
        WidgetSpec,
    },
};

/// Outcome of declaring a [`TextInput`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextInputResponse {
    pub changed: bool,
    pub submitted: bool,
    pub navigation: Option<InputNavigation>,
    pub composing: bool,
    pub hovered: bool,
    pub focused: bool,
    pub enabled: bool,
}

impl TextInputResponse {
    #[inline]
    pub fn changed(&self) -> bool {
        self.changed
    }

    #[inline]
    pub fn submitted(&self) -> bool {
        self.submitted
    }

    #[inline]
    pub fn navigation(&self) -> Option<InputNavigation> {
        self.navigation
    }

    #[inline]
    pub fn composing(&self) -> bool {
        self.composing
    }
}

pub struct TextInputWidget {
    pub label: String,
    pub value: String,
    pub placeholder: String,
    pub style: BoxStyle,
    font_size: f32,
    navigation: bool,
    multiline: bool,
    preedit: Option<String>,
    pending_text: Option<String>,
    pending_submit: bool,
    pending_nav: Option<InputNavigation>,
    cached_arc: Arc<str>,
    needs_autofocus: bool,
}

impl TextInputWidget {
    pub fn font_size(&self) -> f32 {
        self.font_size
    }

    pub fn is_multiline(&self) -> bool {
        self.multiline
    }

    pub fn is_composing(&self) -> bool {
        self.preedit.is_some()
    }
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

    fn ime_text(&self) -> Option<&str> {
        (!self.style.disabled).then_some(self.value.as_str())
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let default_h = if self.multiline {
            88.
        } else {
            match self.style.min_height {
                crate::Length::Px(v) => v,
                _ => f32::from(cx.theme().metrics.control_height),
            }
        };
        let default_w = if constraints.max.width.is_finite() {
            constraints.max.width.min(220.)
        } else {
            220.
        };
        self.style.resolve_size(constraints, default_w, default_h)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let mut style = self.style;
        style.background.get_or_insert(Color::Panel);
        if style.border_color.is_none() && style.border_width > 0. {
            style.border_color = Some(if cx.focused() {
                Color::Accent
            } else {
                Color::Border
            });
        }
        cx.paint_box(scene, &style);

        let composed;
        let (display, color) = if let Some(preedit) = &self.preedit {
            composed = format!("{}{}", self.value, preedit);
            (composed.as_str(), Color::Foreground)
        } else if self.value.is_empty() {
            (self.placeholder.as_str(), Color::Muted)
        } else {
            (self.value.as_str(), Color::Foreground)
        };

        let rect = cx.rect();
        let x0 = rect.x0 + f64::from(style.padding.left);
        let mut caret_x = x0;

        if !display.is_empty() {
            let arc = if self.preedit.is_none()
                && !self.value.is_empty()
                && self.cached_arc.as_ref() == display
            {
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
            if !self.value.is_empty() || self.preedit.is_some() {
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

    fn replace_native_text(&mut self, text: &str) -> EventResult {
        if self.style.disabled || self.pending_text.as_deref().unwrap_or(&self.value) == text {
            return EventResult::IGNORED;
        }
        self.preedit = None;
        self.pending_text = Some(text.into());
        EventResult::REBUILD
    }

    fn submit_native_text(&mut self) -> EventResult {
        if self.style.disabled {
            return EventResult::IGNORED;
        }
        self.pending_submit = true;
        EventResult::REBUILD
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
            UiEvent::Ime(ime) if cx.focused() => match ime {
                ImeEvent::Preedit { text, .. } => {
                    self.preedit = if text.is_empty() {
                        None
                    } else {
                        Some(text.clone())
                    };
                    EventResult {
                        handled: true,
                        request_rebuild: true,
                        request_paint: true,
                        ..EventResult::IGNORED
                    }
                }
                ImeEvent::Commit(text) => {
                    self.preedit = None;
                    let mut buf = self
                        .pending_text
                        .take()
                        .unwrap_or_else(|| self.value.clone());
                    buf.push_str(text);
                    self.pending_text = Some(buf);
                    EventResult::REBUILD
                }
                ImeEvent::Disabled => {
                    self.preedit = None;
                    EventResult {
                        handled: true,
                        request_rebuild: true,
                        request_paint: true,
                        ..EventResult::IGNORED
                    }
                }
                ImeEvent::Enabled | ImeEvent::DeleteSurrounding { .. } => EventResult::HANDLED,
            },
            UiEvent::TextInput(text) if cx.focused() => {
                if self.preedit.is_some() {
                    return EventResult::IGNORED;
                }
                let filtered: String = text.chars().filter(|c| !c.is_control()).collect();
                if filtered.is_empty() {
                    return EventResult::IGNORED;
                }
                let mut buf = self
                    .pending_text
                    .take()
                    .unwrap_or_else(|| self.value.clone());
                buf.push_str(&filtered);
                self.pending_text = Some(buf);
                EventResult::REBUILD
            }
            UiEvent::Key(ev) if cx.focused() && ev.phase == KeyPhase::Down => {
                // While IME preedit is active, IME owns arrows, Enter, and the first Escape.
                if self.preedit.is_some() {
                    if ev.key == "Escape" {
                        self.preedit = None;
                        return EventResult {
                            handled: true,
                            request_rebuild: true,
                            request_paint: true,
                            consume_key_text: true,
                            clipboard: None,
                            ..EventResult::IGNORED
                        };
                    }
                    if ev.key == "Enter" {
                        return EventResult {
                            handled: true,
                            request_paint: true,
                            consume_key_text: false,
                            clipboard: None,
                            ..EventResult::IGNORED
                        };
                    }
                    return EventResult::IGNORED;
                }

                if ev.key == "Enter" && ev.modifiers.is_empty() {
                    if self.multiline {
                        let mut buf = self
                            .pending_text
                            .take()
                            .unwrap_or_else(|| self.value.clone());
                        buf.push('\n');
                        self.pending_text = Some(buf);
                        return EventResult::REBUILD;
                    }
                    self.pending_submit = true;
                    return EventResult {
                        handled: true,
                        request_rebuild: true,
                        request_paint: true,
                        consume_key_text: true,
                        clipboard: None,
                        ..EventResult::IGNORED
                    };
                }

                if self.navigation && ev.modifiers.is_empty() {
                    let nav = match ev.key.as_str() {
                        "ArrowUp" => Some(InputNavigation::Previous),
                        "ArrowDown" => Some(InputNavigation::Next),
                        "PageUp" => Some(InputNavigation::PageUp),
                        "PageDown" => Some(InputNavigation::PageDown),
                        "Escape" => Some(InputNavigation::Cancel),
                        _ => None,
                    };
                    if let Some(action) = nav {
                        self.pending_nav = Some(action);
                        return EventResult {
                            handled: true,
                            request_rebuild: true,
                            request_paint: true,
                            consume_key_text: true,
                            clipboard: None,
                            ..EventResult::IGNORED
                        };
                    }
                }

                let mut buf = self
                    .pending_text
                    .take()
                    .unwrap_or_else(|| self.value.clone());
                if ev.key == "Backspace" {
                    if buf.pop().is_some() {
                        self.pending_text = Some(buf);
                        return EventResult::REBUILD;
                    }
                    if self.navigation {
                        self.pending_nav = Some(InputNavigation::EmptyBackspace);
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

    crate::impl_widget_any!();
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
    autofocus: bool,
    request_focus: bool,
    navigation: bool,
    multiline: bool,
    explicit_border: bool,
    explicit_padding: bool,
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

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    pub fn autofocus(mut self, autofocus: bool) -> Self {
        self.autofocus = autofocus;
        self
    }

    pub fn request_focus(mut self, request: bool) -> Self {
        self.request_focus = request;
        self
    }

    pub fn navigation(mut self, enabled: bool) -> Self {
        self.navigation = enabled;
        self
    }

    pub fn multiline(mut self, enabled: bool) -> Self {
        self.multiline = enabled;
        self
    }

    pub fn borderless(mut self) -> Self {
        self.explicit_border = true;
        self.style.border_width = 0.;
        self.style.border_color = None;
        self
    }

    pub fn padding_zero(mut self) -> Self {
        self.explicit_padding = true;
        self.style.padding = Edges::all(0.);
        self
    }

    #[track_caller]
    pub fn show(mut self, ui: &mut Ui<'_>) -> TextInputResponse {
        let m = ui.theme().metrics;
        if self.font_size.is_none() {
            self.font_size = Some(f32::from(m.font_size));
        }
        if self.style.radius == 0. && !self.explicit_border {
            self.style.radius = f32::from(m.radius);
        }
        if !self.explicit_border && self.style.border_width == 0. {
            self.style.border_width = 1.;
        }
        if !self.explicit_padding && self.style.padding == Edges::all(0.) {
            self.style.padding = Edges::new(6., 10., 6., 10.);
        }
        let want_focus = self.request_focus;
        let (id, mut resp) = ui.widget(self);
        let needs_autofocus = ui
            .tree
            .pod_mut(id)
            .widget
            .as_deref_mut()
            .and_then(|w| w.as_any_mut().downcast_mut::<TextInputWidget>())
            .is_some_and(|w| std::mem::take(&mut w.needs_autofocus));
        if (want_focus || needs_autofocus) && resp.enabled {
            ui.set_focus(id);
        }
        resp.hovered = ui.is_hovered(id);
        resp.focused = ui.is_focused(id);
        resp
    }
}

impl WidgetSpec for TextInput<'_> {
    type Widget = TextInputWidget;
    type Response = TextInputResponse;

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
                navigation: self.navigation,
                multiline: self.multiline,
                preedit: None,
                pending_text: None,
                pending_submit: false,
                pending_nav: None,
                cached_arc,
                needs_autofocus: self.autofocus,
            },
            TextInputResponse {
                enabled: !self.style.disabled,
                ..TextInputResponse::default()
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
        let submitted = !self.style.disabled && std::mem::take(&mut widget.pending_submit);
        let navigation = if self.style.disabled {
            widget.pending_nav = None;
            None
        } else {
            widget.pending_nav.take()
        };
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
        let font_size = self.font_size.unwrap_or(14.);
        if widget.style != self.style
            || widget.font_size != font_size
            || widget.navigation != self.navigation
            || widget.multiline != self.multiline
        {
            widget.style = self.style;
            widget.font_size = font_size;
            widget.navigation = self.navigation;
            widget.multiline = self.multiline;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (
            dirty,
            TextInputResponse {
                changed,
                submitted,
                navigation,
                composing: widget.is_composing(),
                enabled: !self.style.disabled,
                ..TextInputResponse::default()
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
        autofocus: false,
        request_focus: false,
        navigation: false,
        multiline: false,
        explicit_border: false,
        explicit_padding: false,
    }
}

/// Declare a controlled multiline text area.
#[inline]
pub fn text_area<'t>(label: impl Into<Cow<'t, str>>, value: &'t mut String) -> TextInput<'t> {
    text_input(label, value).multiline(true)
}
