//! Owned `text_input(...)` controlled single-line text field with IME & navigation support.

use std::{cell::RefCell, rc::Rc, sync::Arc};

use crate::widget::prelude::*;
use plico::{InputEdit, Localizer, NumericTextRange, TextBuffer};
use plico_renderer::{WidgetImePurpose, WidgetImeState, platform::accessibility::SemanticText};

pub use plico::InputNavigation;

pub(super) mod code;
mod editing;
mod menu;
mod rendering;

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
    plico::field_getters! {
        (&self);
        changed: bool,
        submitted: bool,
        navigation: Option<InputNavigation>,
        composing: bool,
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct SuggestionPopup {
    expanded: bool,
    active: Option<NodeId>,
    controls: Option<NodeId>,
}

#[derive(Default)]
struct PendingInput {
    code_completed: bool,
    pressed: bool,
    edited: bool,
    navigation: Option<InputNavigation>,
    submitted: bool,
}

pub struct TextInputWidget {
    pending: PendingInput,
    code: Option<code::CodeOptions>,
    code_width: f32,
    pub label: String,
    pub value: String,
    pub placeholder: String,
    pub style: BoxStyle,
    font_size: f32,
    ring_width: f32,
    focus_motion: crate::widget::InteractionProgress,
    color: Color,
    navigation: bool,
    search: bool,
    find_navigation: bool,
    suggestion_popup: Option<SuggestionPopup>,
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
    now: Duration,
    preferred_x: Option<f32>,
    cached_arc: Arc<str>,
    needs_autofocus: bool,
    rebuild_on_focus: bool,
}

impl TextInputWidget {
    fn clear_caret_layout(&mut self) {
        self.hit_layout.get_mut().take();
        self.password_caret.set(None);
    }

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

    plico::field_getters! {
        (&self);
        font_size: f32,
        is_multiline: bool => self.multiline,
    }

    pub(super) fn set_suggestion_popup(
        &mut self,
        expanded: bool,
        active: Option<NodeId>,
        controls: Option<NodeId>,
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

    fn pointer_cursor(&self) -> Option<CursorStyle> {
        (!self.style.disabled).then_some(CursorStyle::Text)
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
                Length::Px(v) => v,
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
            input: plico::TextInputSnapshot {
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
                ..state
            },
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

    fn semantic_text(&self, cx: &AccessCx<'_>) -> Option<SemanticText> {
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
        self.pending.submitted = true;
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

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::TextInput;
        if let Some(SuggestionPopup {
            expanded,
            active,
            controls,
        }) = self.suggestion_popup
        {
            node.role = SemanticRole::ComboBox;
            node.states.text_editable = true;
            node.states.expanded = Some(expanded);
            node.states.popup = Some(plico_renderer::SemanticPopup::ListBox);
            node.active_descendant = active.filter(|_| expanded).map(NodeId::raw);
            node.controls
                .extend(controls.filter(|_| expanded).map(NodeId::raw));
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
#[derive(plico::Defaults)]
#[required(label, value)]
pub struct TextInput<'t> {
    pub(super) code: Option<code::CodeOptions>,
    key: Option<Key>,
    options: InputOptions<'t>,
    label: Cow<'t, str>,
    value: InputValue<'t>,
    password_visible: bool,
    #[initial(true)]
    ime_enabled: bool,
    explicit: crate::style::ExplicitStyle,
    #[initial(BoxStyle { border_width: 1., ..BoxStyle::default() })]
    style: BoxStyle,
    ring_width: f32,
    #[initial(Color::Foreground)]
    color: Color,
    rebuild_on_focus: bool,
    navigation: bool,
    search: bool,
    find_navigation: bool,
    localizer: Option<Rc<dyn Localizer>>,
    numeric: Option<NumericTextRange>,
    multiline: bool,
    now: Duration,
}

// Declaration-only options. A mounted field owns its resolved text and focus state.
#[derive(Default)]
struct InputOptions<'t> {
    placeholder: Cow<'t, str>,
    font_size: Option<f32>,
    autofocus: bool,
    request_focus: bool,
    suggestions: bool,
    description: Cow<'t, str>,
    validation_error: Cow<'t, str>,
    initial_selection: Option<(usize, usize)>,
}

enum InputValue<'t> {
    String(&'t mut String),
    Secret(&'t TextBuffer),
}

impl<'t> TextInput<'t> {
    impl_box_style_methods!(style; explicit);

    plico::builder_setters! {
        key(key: impl Hash) => key = Some(Key::of(key));
        /// Reveal only the painted password. Clipboard, IME and accessibility stay protected.
        password_visible(visible: bool);
        /// Enable platform input method composition (on by default). Turning it off
        /// cancels pending composition but still accepts direct text and paste.
        /// This does not restrict the character set or change the system IME.
        ime_enabled(enabled: bool);
        placeholder(text: impl Into<Cow<'t, str>>) => options.placeholder = text.into();
        font_size(size: f32) => options.font_size = Some(size);
        /// Set the foreground of the entered and composing text.
        color(color: Color);
        autofocus(autofocus: bool) => options.autofocus = autofocus;
        request_focus(request: bool) => options.request_focus = request;
        /// Redeclare on focus changes so custom chrome can consume the response.
        rebuild_on_focus(enabled: bool);
        navigation(enabled: bool);
        /// Expose this input as a search field to the host.
        search(enabled: bool);
        multiline(enabled: bool);
        /// Mark invalid input and expose its message to accessibility adapters.
        validation_error(message: impl Into<Cow<'t, str>>) => options.validation_error = message.into();
    }

    plico::builder_setters! {
        pub(super) {
            find_navigation() => find_navigation = true;
            suggestions(enabled: bool) => options.suggestions = enabled;
            initial_selection(start: usize, end: usize) => options.initial_selection = Some((start, end));
        }
    }

    pub fn borderless(mut self) -> Self {
        self.explicit.radius = true;
        self.style.border_width = 0.;
        self.style.border_color = None;
        self
    }

    /// Use the framing of a parent control.
    /// The outer field owns the chrome and handles navigation commands.
    pub(super) fn embedded_field(self, metrics: plico::Metrics) -> Self {
        self.borderless()
            .background(Color::rgba(0, 0, 0, 0))
            .navigation(true)
            .min_width(0.)
            .height(metrics.control_interior(1.))
    }

    pub(super) fn numeric(mut self, range: NumericTextRange) -> Self {
        self.numeric = Some(range);
        self.navigation = true;
        self
    }

    pub fn show(self, ui: &mut Ui<'_>) -> TextInputResponse {
        self.show_id(ui).1
    }

    pub fn show_id(mut self, ui: &mut Ui<'_>) -> (NodeId, TextInputResponse) {
        let m = ui.theme().metrics;
        self.options.font_size.get_or_insert(f32::from(m.font_size));
        let y = if self.multiline {
            6.
        } else {
            m.control_inset(6.)
        };
        self.explicit
            .resolve(&mut self.style, f32::from(m.radius), Edges::from([y, 10.]));
        if (m.desktop_chrome || m.field_focus_ms > 0)
            && self.style.border_width > 0.
            && self.style.border_color.is_none()
            && self.options.validation_error.is_empty()
            && !self.style.disabled
        {
            self.ring_width = m.resolved_focus_ring_width();
        }
        if let Some(field) = ui.env::<super::form::FieldLabel>() {
            if self.label.is_empty() {
                self.label = Cow::Owned(field.name.clone());
            }
            if !field.description.is_empty() {
                self.options.description = Cow::Owned(field.description.clone());
            }
        }
        self.now = ui.now();
        self.localizer = ui.inherited_localizer();
        let want_focus = self.options.request_focus;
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

leaf_component!(TextInput<'_> => TextInputResponse);

impl Ui<'_> {
    /// Last painted caret in the focused text input's local coordinates.
    /// Returns `None` while the current text revision awaits painting.
    pub fn text_input_caret(&self, id: NodeId) -> Option<[f32; 4]> {
        if !self.tree.window_focused || !self.is_focused(id) {
            return None;
        }
        self.tree.get_widget::<TextInputWidget>(id)?.caret_box()
    }
}

impl WidgetSpec for TextInput<'_> {
    crate::widget::keyed_spec!(TextInputWidget => TextInputResponse);

    fn mount(self) -> (Self::Widget, Self::Response) {
        let buffer = match self.value {
            InputValue::String(value) => editing::new_buffer(value, self.multiline),
            InputValue::Secret(buffer) => buffer.clone(),
        };
        if let Some((start, end)) = self.options.initial_selection {
            buffer.edit(InputEdit::SelectRange(start, end));
        }
        let value = buffer.text().unwrap_or_default();
        let password_revision = buffer.is_secret().then(|| buffer.value_revision());
        let cached_arc = Arc::from(value.as_str());
        (
            TextInputWidget {
                pending: PendingInput::default(),
                preedit_spans: Vec::new(),
                code: self.code,
                code_width: 0.,
                label: self.label.into_owned(),
                value,
                placeholder: self.options.placeholder.into_owned(),
                style: self.style,
                font_size: self.options.font_size.unwrap_or(14.),
                ring_width: self.ring_width,
                focus_motion: Default::default(),
                color: self.color,
                navigation: self.navigation,
                search: self.search,
                find_navigation: self.find_navigation,
                suggestion_popup: self.options.suggestions.then(SuggestionPopup::default),
                description: self.options.description.into_owned(),
                localizer: self.localizer,
                numeric: self.numeric,
                validation_error: self.options.validation_error.into_owned(),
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
                now: self.now,
                preferred_x: None,
                cached_arc,
                needs_autofocus: self.options.autofocus,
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
        let mut dirty = update_fields!(widget, self, PAINT => color, ring_width);
        widget.now = self.now;
        if update_fields!(widget, self, ime_enabled) {
            if !self.ime_enabled {
                widget.cancel_composition();
            }
            dirty |= DirtyFlags::PAINT_ACCESS;
        }
        dirty |= update_fields!(widget, self, ALL => code);
        widget.rebuild_on_focus = self.rebuild_on_focus;
        widget.localizer = self.localizer;
        widget.numeric = self.numeric;
        dirty.update_text(
            &mut widget.validation_error,
            self.options.validation_error,
            DirtyFlags::PAINT,
        );
        let pending = std::mem::take(&mut widget.pending);
        let changed = match self.value {
            InputValue::String(value) => {
                let changed = pending.edited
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
                } else if (!pending.edited || self.style.disabled)
                    && (widget.value != *value || pending.edited)
                {
                    widget.buffer.set(value.clone().into());
                }
                changed
            }
            InputValue::Secret(buffer) => {
                if !widget.buffer.same_storage(buffer) {
                    widget.buffer = buffer.clone();
                    widget.clear_caret_layout();
                    dirty |= DirtyFlags::PAINT_ACCESS;
                }
                pending.edited && !self.style.disabled
            }
        };
        if update_fields!(widget, self, password_visible) {
            widget.clear_caret_layout();
            dirty |= DirtyFlags::PAINT;
        }
        widget.find_navigation = self.find_navigation;
        if self.options.suggestions != widget.suggestion_popup.is_some() {
            widget.suggestion_popup = self.options.suggestions.then(SuggestionPopup::default);
            dirty |= DirtyFlags::ACCESS;
        }
        let password_revision = widget
            .buffer
            .is_secret()
            .then(|| widget.buffer.value_revision());
        dirty.update(
            &mut widget.password_revision,
            password_revision,
            DirtyFlags::PAINT_ACCESS,
        );
        if password_revision.is_some() {
            if !widget.value.is_empty() {
                widget.value.clear();
                widget.cached_arc = Arc::from("");
                dirty |= DirtyFlags::PAINT_ACCESS;
            }
        } else {
            widget.buffer.with_value(|value| {
                if dirty.update_text(&mut widget.value, Cow::Borrowed(value), DirtyFlags::PAINT) {
                    widget.cached_arc = Arc::from(value);
                }
            });
        }
        dirty.update_text(&mut widget.label, self.label, DirtyFlags::ACCESS);
        dirty.update_text(
            &mut widget.description,
            self.options.description,
            DirtyFlags::ACCESS,
        );
        dirty |= update_fields!(widget, self, ACCESS => search);
        dirty.update_text(
            &mut widget.placeholder,
            self.options.placeholder,
            DirtyFlags::PAINT,
        );
        let font_size = self.options.font_size.unwrap_or(14.);
        dirty |= widget.style.update(self.style);
        dirty.update(&mut widget.font_size, font_size, DirtyFlags::LAYOUT_PAINT);
        dirty |= update_fields!(widget, self, LAYOUT_PAINT => navigation, multiline);
        (
            dirty,
            TextInputResponse {
                changed,
                code_completed: pending.code_completed,
                code_selection: if widget.code.is_some() {
                    widget.buffer.selection_bytes()
                } else {
                    (0, 0)
                },
                pressed: pending.pressed,
                submitted: pending.submitted && !self.style.disabled,
                navigation: pending.navigation.filter(|_| !self.style.disabled),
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
    TextInput::with_defaults(label.into(), InputValue::String(value))
}

/// Declare a password input backed by an application-owned secret buffer.
pub fn password_input<'t>(label: impl Into<Cow<'t, str>>, buffer: &'t TextBuffer) -> TextInput<'t> {
    assert!(
        buffer.is_secret(),
        "password_input requires a secret TextBuffer"
    );
    TextInput::with_defaults(label.into(), InputValue::Secret(buffer))
}

/// Declare a controlled multiline text area.
#[inline]
pub fn text_area<'t>(label: impl Into<Cow<'t, str>>, value: &'t mut String) -> TextInput<'t> {
    text_input(label, value).multiline(true)
}
