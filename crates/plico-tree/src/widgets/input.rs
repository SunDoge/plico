//! Owned `text_input(...)` controlled single-line text field with IME & navigation support.

use std::hash::Hash;
use std::sync::Arc;
use std::{borrow::Cow, cell::RefCell, rc::Rc};

use plico::{InputEdit, Localizer, NumericTextRange, TextBuffer};
use plico_renderer::{
    KeyPhase, Scene, UiEvent, WidgetImePurpose, WidgetImeState,
    platform::accessibility::SemanticText,
};

pub use plico::InputNavigation;

pub(super) mod code;
mod editing;
mod menu;
mod rendering;

use crate::{
    impl_box_style_methods,
    key::Key,
    style::{BoxStyle, Edges},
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
    pub(super) pressed: bool,
    pub(super) code_completed: bool,
    pub(super) code_selection: (usize, usize),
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

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct SuggestionPopup {
    expanded: bool,
    active: Option<crate::NodeId>,
    controls: Option<crate::NodeId>,
}

pub struct TextInputWidget {
    code: Option<code::CodeOptions>,
    code_completed: bool,
    code_width: f32,
    pub label: String,
    pub value: String,
    pub placeholder: String,
    pub style: BoxStyle,
    font_size: f32,
    ring_width: f32,
    focus_motion: crate::widget::InteractionProgress,
    color: crate::Color,
    navigation: bool,
    search: bool,
    find_navigation: bool,
    suggestion_popup: Option<SuggestionPopup>,
    pending_press: bool,
    description: String,
    localizer: Option<Rc<dyn Localizer>>,
    numeric: Option<NumericTextRange>,
    validation_error: String,
    multiline: bool,
    buffer: TextBuffer,
    preedit_spans: Vec<plico_renderer::preedit::PreeditSpan>,
    password_visible: bool,
    ime_enabled: bool,
    password_caret: std::cell::Cell<Option<[f32; 4]>>,
    password_revision: Option<u64>,
    hit_layout: RefCell<Option<rendering::InputLayout>>,
    vertical_goal: Option<(u64, f32)>,
    drag_selection: Option<editing::DragSelection>,
    clicks: super::click_sequence::ClickSequence,
    pending_edit: bool,
    now: std::time::Duration,
    pending_submit: bool,
    pending_nav: Option<InputNavigation>,
    preferred_x: Option<f32>,
    cached_arc: Arc<str>,
    needs_autofocus: bool,
    rebuild_on_focus: bool,
}

impl TextInputWidget {
    fn caret_box(&self) -> Option<[f32; 4]> {
        if let Some(code) = self.code {
            let x = code.center(
                self.buffer.selection_bytes().0.min(code.length - 1),
                self.code_width,
            );
            return Some([x, 0., x + 1., 66.]);
        }
        self.buffer.caret_box().or(self.password_caret.get())
    }

    pub fn font_size(&self) -> f32 {
        self.font_size
    }

    pub fn is_multiline(&self) -> bool {
        self.multiline
    }

    pub(super) fn set_suggestion_popup(
        &mut self,
        expanded: bool,
        active: Option<crate::NodeId>,
        controls: Option<crate::NodeId>,
    ) -> DirtyFlags {
        let mut dirty = DirtyFlags::empty();
        let next = SuggestionPopup {
            expanded,
            active,
            controls,
        };
        if let Some(state) = &mut self.suggestion_popup
            && *state != next
        {
            *state = next;
            dirty |= DirtyFlags::ACCESS;
        }
        dirty
    }

    pub(super) fn select_all(&mut self) -> DirtyFlags {
        self.buffer.edit(InputEdit::SelectAll);
        DirtyFlags::PAINT
    }

    fn accepts_ime(&self) -> bool {
        self.ime_enabled && !self.style.disabled
    }

    fn cancel_composition(&mut self) {
        self.buffer.end_pointer_composition();
        self.preedit_spans.clear();
        if self.is_composing() {
            self.buffer.edit(InputEdit::ClearPreedit);
        }
    }

    pub fn is_composing(&self) -> bool {
        self.buffer.is_composing()
    }
}

impl Widget for TextInputWidget {
    crate::widget::capabilities!(focus_only_on_semantic_click = true);

    crate::widget::impl_taffy_box_style!(Row);

    fn focusable(&self) -> bool {
        !self.style.disabled
    }

    fn pointer_cursor(&self) -> Option<crate::CursorStyle> {
        (!self.style.disabled).then_some(crate::CursorStyle::Text)
    }

    fn interactive(&self) -> bool {
        !self.style.disabled
    }

    fn text_edit_client(&self) -> Option<&dyn crate::widget::TextEditClient> {
        Some(self)
    }

    fn text_edit_client_mut(&mut self) -> Option<&mut dyn crate::widget::TextEditClient> {
        Some(self)
    }

    fn ime_text(&self) -> Option<&str> {
        (self.accepts_ime() && !self.buffer.is_secret()).then_some(self.value.as_str())
    }

    fn accepts_text_input(&self) -> bool {
        !self.style.disabled
    }

    fn ime_composing(&self) -> bool {
        self.is_composing()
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
        let size = self.style.resolve_size(constraints, default_w, default_h);
        self.code_width = size.width;
        size
    }

    fn focus_ring_outset(&self) -> f64 {
        f64::from(self.ring_width)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        if self.code.is_none() {
            self.paint_input(cx, scene);
        }
    }

    fn selected_text(&self) -> Option<String> {
        if self.style.disabled {
            return None;
        }
        self.buffer.selected_text().filter(|text| !text.is_empty())
    }

    fn ime_state(&self) -> Option<WidgetImeState> {
        if !self.accepts_ime() {
            return None;
        }
        let secret = self.buffer.is_secret();
        let state = self.buffer.ime_snapshot().unwrap_or_default();
        Some(WidgetImeState {
            cursor_area: self.caret_box().unwrap_or([
                self.style.padding.left,
                0.,
                self.style.padding.left + 1.,
                self.font_size,
            ]),
            surrounding_text: state.surrounding,
            surrounding_cursor: state.surrounding_cursor,
            surrounding_anchor: state.surrounding_anchor,
            selection_utf16: state.selection,
            selection_reversed: state.selection_reversed,
            marked_range_utf16: state.marked_range,
            purpose: if secret {
                WidgetImePurpose::Password
            } else if let Some(code) = self.code {
                WidgetImePurpose::OneTimeCode {
                    numeric: !code.letters,
                }
            } else if self.numeric.is_some() {
                WidgetImePurpose::Number
            } else {
                WidgetImePurpose::Normal
            },
            multiline: self.multiline,
            completion: false,
            spellcheck: false,
        })
    }

    fn ime_query_text(
        &self,
        range: std::ops::Range<usize>,
    ) -> Option<plico::ImeRangeResult<String>> {
        if !self.accepts_ime() {
            return None;
        }
        self.buffer.ime_query_text(range)
    }

    fn ime_query_bounds(
        &self,
        range: std::ops::Range<usize>,
    ) -> Option<plico::ImeRangeResult<[f32; 4]>> {
        if !self.accepts_ime() || self.buffer.is_secret() {
            return None;
        }
        self.hit_layout.borrow().as_ref()?.bounds_for_range(range)
    }
    fn ime_character_index_for_point(&self, p: plico_renderer::Point) -> Option<usize> {
        if !self.accepts_ime() || self.buffer.is_secret() {
            return None;
        }
        self.hit_layout.borrow().as_ref()?.units_at(p)
    }
    fn set_text_selection(&mut self, revision: u64, selection: [usize; 2]) -> EventResult {
        if revision & SemanticText::INPUT_REVISION == 0
            || !self
                .buffer
                .select_accessible(revision & !SemanticText::INPUT_REVISION, selection)
        {
            return EventResult::IGNORED;
        }
        EventResult::REPAINT
    }

    fn replace_text(&mut self, range: plico::TextReplacement, text: &str) -> EventResult {
        let value = text.to_owned().into();
        let edit = match range {
            plico::TextReplacement::All => InputEdit::ReplaceAll(value),
            plico::TextReplacement::Selection => InputEdit::Insert(value),
        };
        self.apply_edit(edit)
    }

    fn semantic_text(&self, cx: &crate::AccessCx<'_>) -> Option<SemanticText> {
        self.accessible_document(cx)
    }

    fn focus_changed(&mut self, focused: bool) -> DirtyFlags {
        if !focused {
            self.drag_selection = None;
            self.clicks.clear();
            self.cancel_composition();
        }
        DirtyFlags::PAINT
    }

    fn rebuild_on_focus(&self) -> bool {
        self.rebuild_on_focus
    }

    fn replace_native_text(&mut self, text: &str) -> EventResult {
        if self.style.disabled || self.buffer.with_value(|value| value == text) {
            return EventResult::IGNORED;
        }
        self.apply_edit(InputEdit::ReplaceAll(text.to_owned().into()))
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
        self.now = cx.now();
        match event {
            UiEvent::Pointer(event) => self.pointer_edit(cx, event),
            UiEvent::Ime(ime) if self.ime_enabled && cx.focused() => self.ime_edit(ime),
            UiEvent::TextInput(text) if cx.focused() && !self.is_composing() => {
                self.apply_edit(InputEdit::Type(text.clone().into()))
            }
            UiEvent::Paste(text) if cx.focused() => {
                self.apply_edit(InputEdit::Insert(text.clone().into()))
            }
            UiEvent::Key(event) if cx.focused() && event.phase == KeyPhase::Down => {
                self.key_edit(event, cx.rect().height() as f32)
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &crate::AccessCx<'_>, node: &mut plico_renderer::SemanticNode) {
        node.role = plico_renderer::SemanticRole::TextInput;
        if let Some(SuggestionPopup {
            expanded,
            active,
            controls,
        }) = self.suggestion_popup
        {
            node.role = plico_renderer::SemanticRole::ComboBox;
            node.states.text_editable = true;
            node.states.expanded = Some(expanded);
            node.states.popup = Some(plico_renderer::SemanticPopup::ListBox);
            node.active_descendant = active.filter(|_| expanded).map(crate::NodeId::raw);
            node.controls
                .extend(controls.filter(|_| expanded).map(crate::NodeId::raw));
        }
        node.label = Some(self.label.clone());
        node.value = (!self.buffer.is_secret()).then(|| self.value.clone());
        node.disabled = self.style.disabled;
        node.states.search = self.search;
        if !self.description.is_empty() {
            node.relations
                .get_or_insert_with(Default::default)
                .description = Some(self.description.clone());
        }
        if !self.validation_error.is_empty() {
            node.states.invalid = true;
            node.relations
                .get_or_insert_with(Default::default)
                .description = Some(self.validation_error.clone());
        }
        if let Some(range) = self.numeric {
            node.min_numeric_value = range.min;
            node.max_numeric_value = range.max;
            node.numeric_value = range.value;
            node.numeric_value_step = range.step;
        }
    }
}

/// Owned controlled text input builder.
#[must_use = "call .show(ui) to render"]
pub struct TextInput<'t> {
    pub(super) code: Option<code::CodeOptions>,
    key: Option<Key>,
    label: Cow<'t, str>,
    value: InputValue<'t>,
    password_visible: bool,
    ime_enabled: bool,
    placeholder: Cow<'t, str>,
    style: BoxStyle,
    font_size: Option<f32>,
    ring_width: f32,
    color: crate::Color,
    autofocus: bool,
    request_focus: bool,
    rebuild_on_focus: bool,
    navigation: bool,
    search: bool,
    find_navigation: bool,
    suggestions: bool,
    description: Cow<'t, str>,
    localizer: Option<Rc<dyn Localizer>>,
    numeric: Option<NumericTextRange>,
    validation_error: Cow<'t, str>,
    multiline: bool,
    explicit_border: bool,
    explicit_padding: bool,
    now: std::time::Duration,
    initial_selection: Option<(usize, usize)>,
}

enum InputValue<'t> {
    String(&'t mut String),
    Secret(&'t TextBuffer),
}

impl<'t> TextInput<'t> {
    impl_box_style_methods!(style);

    plico::builder_setters! {
        key(key: impl Hash) => key = Some(Key::of(key));
        /// Reveal only the painted password. Clipboard, IME and accessibility stay protected.
        password_visible(visible: bool);
        /// Enable platform input method composition (on by default). Turning it off
        /// cancels pending composition but still accepts direct text and paste.
        /// This does not restrict the character set or change the system IME.
        ime_enabled(enabled: bool);
        placeholder(text: impl Into<Cow<'t, str>>) => placeholder = text.into();
        font_size(size: f32) => font_size = Some(size);
        /// Set the foreground of the entered and composing text.
        color(color: crate::Color);
        autofocus(autofocus: bool);
        request_focus(request: bool);
        /// Redeclare on focus changes so custom chrome can consume the response.
        rebuild_on_focus(enabled: bool);
        navigation(enabled: bool);
        /// Expose this input as a search field to the host.
        search(enabled: bool);
    }

    pub(super) fn find_navigation(mut self) -> Self {
        self.find_navigation = true;
        self
    }

    pub(super) fn suggestions(mut self, enabled: bool) -> Self {
        self.suggestions = enabled;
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

    /// Use the framing of a parent control.
    /// The outer field owns the chrome and handles navigation commands.
    pub(super) fn embedded_field(self, metrics: plico::Metrics) -> Self {
        self.borderless()
            .background(crate::Color::rgba(0, 0, 0, 0))
            .navigation(true)
            .min_width(0.)
            .height(metrics.control_interior(1.))
    }

    pub fn padding_zero(mut self) -> Self {
        self.explicit_padding = true;
        self.style.padding = Edges::all(0.);
        self
    }

    /// Mark invalid input and expose its message to accessibility adapters.
    pub fn validation_error(mut self, message: impl Into<Cow<'t, str>>) -> Self {
        self.validation_error = message.into();
        self
    }

    pub(super) fn numeric(mut self, range: NumericTextRange) -> Self {
        self.numeric = Some(range);
        self.navigation = true;
        self
    }

    pub(super) fn initial_selection(mut self, start: usize, end: usize) -> Self {
        self.initial_selection = Some((start, end));
        self
    }

    pub fn show(self, ui: &mut Ui<'_>) -> TextInputResponse {
        self.show_id(ui).1
    }

    pub fn show_id(mut self, ui: &mut Ui<'_>) -> (crate::NodeId, TextInputResponse) {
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
        if (m.desktop_chrome || m.field_focus_ms > 0)
            && self.style.border_width > 0.
            && self.style.border_color.is_none()
            && self.validation_error.is_empty()
            && !self.style.disabled
        {
            self.ring_width = m.resolved_focus_ring_width();
        }
        if !self.explicit_padding && self.style.padding == Edges::all(0.) {
            let y = if self.multiline {
                6.
            } else {
                m.control_inset(6.)
            };
            self.style.padding = Edges::new(y, 10., y, 10.);
        }
        if let Some(field) = ui.env::<super::form::FieldLabel>() {
            if self.label.is_empty() {
                self.label = Cow::Owned(field.name.clone());
            }
            if !field.description.is_empty() {
                self.description = Cow::Owned(field.description.clone());
            }
        }
        self.now = ui.now();
        self.localizer = ui.env::<Rc<dyn Localizer>>().cloned();
        let want_focus = self.request_focus;
        let (id, mut resp) = ui.widget(self);
        let needs_autofocus = ui
            .tree
            .pod_mut(id)
            .widget_mut::<TextInputWidget>()
            .is_some_and(|w| std::mem::take(&mut w.needs_autofocus));
        if !resp.enabled && ui.is_focused(id) {
            ui.tree.set_focus(None);
        } else if want_focus || needs_autofocus {
            ui.request_focus(id);
        }
        resp.hovered = ui.is_hovered(id);
        resp.focused = ui.is_focused(id);
        (id, resp)
    }
}

impl Ui<'_> {
    /// Last painted caret in the focused text input's local coordinates.
    /// Returns `None` while the current text revision awaits painting.
    pub fn text_input_caret(&self, id: crate::NodeId) -> Option<[f32; 4]> {
        if !self.tree.window_focused || !self.is_focused(id) {
            return None;
        }
        let widget = self.tree.mounted_widget(id)?;
        widget
            .as_any()
            .downcast_ref::<TextInputWidget>()?
            .caret_box()
    }
}

impl WidgetSpec for TextInput<'_> {
    crate::widget::keyed_spec!(TextInputWidget => TextInputResponse);

    fn mount(self) -> (Self::Widget, Self::Response) {
        let buffer = match self.value {
            InputValue::String(value) => editing::new_buffer(value, self.multiline),
            InputValue::Secret(buffer) => buffer.clone(),
        };
        if let Some((start, end)) = self.initial_selection {
            buffer.edit(InputEdit::SelectRange(start, end));
        }
        let value = buffer.text().unwrap_or_default();
        let password_revision = buffer.is_secret().then(|| buffer.value_revision());
        let cached_arc = Arc::from(value.as_str());
        (
            TextInputWidget {
                preedit_spans: Vec::new(),
                code: self.code,
                code_completed: false,
                code_width: 0.,
                label: self.label.into_owned(),
                value,
                placeholder: self.placeholder.into_owned(),
                style: self.style,
                font_size: self.font_size.unwrap_or(14.),
                ring_width: self.ring_width,
                focus_motion: Default::default(),
                color: self.color,
                navigation: self.navigation,
                search: self.search,
                find_navigation: self.find_navigation,
                suggestion_popup: self.suggestions.then(SuggestionPopup::default),
                pending_press: false,
                description: self.description.into_owned(),
                localizer: self.localizer,
                numeric: self.numeric,
                validation_error: self.validation_error.into_owned(),
                multiline: self.multiline,
                buffer,
                password_visible: self.password_visible,
                ime_enabled: self.ime_enabled,
                password_caret: Default::default(),
                password_revision,
                hit_layout: RefCell::new(None),
                vertical_goal: None,
                drag_selection: None,
                clicks: Default::default(),
                pending_edit: false,
                now: self.now,
                pending_submit: false,
                pending_nav: None,
                preferred_x: None,
                cached_arc,
                needs_autofocus: self.autofocus,
                rebuild_on_focus: self.rebuild_on_focus,
            },
            TextInputResponse {
                enabled: !self.style.disabled,
                code_selection: (usize::MAX, usize::MAX),
                ..TextInputResponse::default()
            },
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        dirty.update(&mut widget.color, self.color, DirtyFlags::PAINT);
        dirty.update(&mut widget.ring_width, self.ring_width, DirtyFlags::PAINT);
        widget.now = self.now;
        if widget.ime_enabled != self.ime_enabled {
            widget.ime_enabled = self.ime_enabled;
            if !self.ime_enabled {
                widget.cancel_composition();
            }
            dirty |= DirtyFlags::PAINT | DirtyFlags::ACCESS;
        }
        dirty.update(&mut widget.code, self.code, DirtyFlags::ALL);
        widget.rebuild_on_focus = self.rebuild_on_focus;
        widget.localizer = self.localizer;
        widget.numeric = self.numeric;
        if widget.validation_error != self.validation_error {
            self.validation_error
                .as_ref()
                .clone_into(&mut widget.validation_error);
            dirty |= DirtyFlags::PAINT;
        }
        let pending = std::mem::take(&mut widget.pending_edit);
        let changed = match self.value {
            InputValue::String(value) => {
                let changed = pending
                    && !self.style.disabled
                    && !widget.buffer.is_secret()
                    && widget.buffer.with_value(|current| {
                        if current == value.as_str() {
                            return false;
                        }
                        current.clone_into(value);
                        true
                    });
                if widget.multiline != self.multiline || widget.buffer.is_secret() {
                    widget.buffer = editing::new_buffer(value, self.multiline);
                } else if (!pending || self.style.disabled) && (widget.value != *value || pending) {
                    widget.buffer.set(value.clone().into());
                }
                changed
            }
            InputValue::Secret(buffer) => {
                if !widget.buffer.same_storage(buffer) {
                    widget.buffer = buffer.clone();
                    widget.hit_layout.get_mut().take();
                    widget.password_caret.set(None);
                    dirty |= DirtyFlags::ACCESS | DirtyFlags::PAINT;
                }
                pending && !self.style.disabled
            }
        };
        if widget.password_visible != self.password_visible {
            widget.password_visible = self.password_visible;
            widget.hit_layout.get_mut().take();
            widget.password_caret.set(None);
            dirty |= DirtyFlags::PAINT;
        }
        let submitted = std::mem::take(&mut widget.pending_submit) && !self.style.disabled;
        widget.find_navigation = self.find_navigation;
        let pressed = std::mem::take(&mut widget.pending_press);
        if self.suggestions != widget.suggestion_popup.is_some() {
            widget.suggestion_popup = self.suggestions.then(SuggestionPopup::default);
            dirty |= DirtyFlags::ACCESS;
        }
        let navigation = if self.style.disabled {
            widget.pending_nav = None;
            None
        } else {
            widget.pending_nav.take()
        };
        let password_revision = widget
            .buffer
            .is_secret()
            .then(|| widget.buffer.value_revision());
        if widget.password_revision != password_revision {
            widget.password_revision = password_revision;
            dirty |= DirtyFlags::ACCESS | DirtyFlags::PAINT;
        }
        if password_revision.is_some() {
            if !widget.value.is_empty() {
                widget.value.clear();
                widget.cached_arc = Arc::from("");
                dirty |= DirtyFlags::ACCESS | DirtyFlags::PAINT;
            }
        } else if widget
            .buffer
            .with_value(|value| value != widget.value.as_str())
        {
            widget
                .buffer
                .with_value(|value| value.clone_into(&mut widget.value));
            widget.cached_arc = Arc::from(widget.value.as_str());
            dirty |= DirtyFlags::PAINT;
        }
        if widget.label.as_str() != self.label.as_ref() {
            self.label.as_ref().clone_into(&mut widget.label);
            dirty |= DirtyFlags::ACCESS;
        }
        if widget.description != self.description || widget.search != self.search {
            widget.description = self.description.into_owned();
            widget.search = self.search;
            dirty |= DirtyFlags::ACCESS;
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
                code_completed: std::mem::take(&mut widget.code_completed),
                code_selection: if widget.code.is_some() {
                    widget.buffer.selection_bytes()
                } else {
                    (0, 0)
                },
                pressed,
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
    input(label.into(), InputValue::String(value))
}

/// Declare a password input backed by an application-owned secret buffer.
pub fn password_input<'t>(label: impl Into<Cow<'t, str>>, buffer: &'t TextBuffer) -> TextInput<'t> {
    assert!(
        buffer.is_secret(),
        "password_input requires a secret TextBuffer"
    );
    input(label.into(), InputValue::Secret(buffer))
}

fn input<'t>(label: Cow<'t, str>, value: InputValue<'t>) -> TextInput<'t> {
    TextInput {
        code: None,
        key: None,
        label,
        value,
        password_visible: false,
        ime_enabled: true,
        placeholder: Cow::Borrowed(""),
        style: BoxStyle::default(),
        font_size: None,
        ring_width: 0.,
        color: crate::Color::Foreground,
        autofocus: false,
        request_focus: false,
        rebuild_on_focus: false,
        navigation: false,
        search: false,
        find_navigation: false,
        suggestions: false,
        description: Cow::Borrowed(""),
        localizer: None,
        numeric: None,
        validation_error: Cow::Borrowed(""),
        multiline: false,
        explicit_border: false,
        explicit_padding: false,
        now: std::time::Duration::ZERO,
        initial_selection: None,
    }
}

/// Declare a controlled multiline text area.
#[inline]
pub fn text_area<'t>(label: impl Into<Cow<'t, str>>, value: &'t mut String) -> TextInput<'t> {
    text_input(label, value).multiline(true)
}
