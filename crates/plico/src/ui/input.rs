//! Native editor builders and controlled string bindings.
use super::*;

pub(super) struct StringBinding {
    pub(super) buffer: crate::TextBuffer,
    pub(super) synced: String,
    pub(super) external_sync: bool,
}
impl StringBinding {
    pub(super) fn new(value: &str, multiline: bool) -> Self {
        let buffer = if multiline {
            crate::TextBuffer::multiline()
        } else {
            crate::TextBuffer::new()
        };
        buffer.set(value.to_owned().into());
        Self {
            buffer,
            synced: value.to_owned(),
            external_sync: false,
        }
    }
}

/// A declared string editor that a sibling control can update in the same frame.
pub(crate) struct BoundEditor<'t> {
    pub(crate) entity: crate::Entity,
    state: crate::LocalState<StringBinding>,
    pub(crate) value: &'t mut String,
}

impl BoundEditor<'_> {
    pub(crate) fn clear(&mut self, cx: &mut UiContext<'_>) {
        self.value.clear();
        let mut binding = self.state.value.borrow_mut();
        binding.synced.clear();
        binding.buffer.set(String::new().into());
        let engine = &mut cx.engine;
        engine
            .inputs
            .get_mut(&self.entity)
            .expect("declared editor")
            .2 = binding.buffer.counters();
        let node = engine.nodes.get_mut(self.entity).expect("declared editor");
        node.style.input_revision = binding.buffer.revision();
        node.pending_changes |= Changes::PAINT | Changes::SEMANTICS;
    }
}

/// A native editor binding; only its accessible label enters the display tree.
pub struct Input<'u, 'e, 't> {
    pub(super) inner: Leaf<'u, 'e, 't>,
    pub(super) buffer: crate::TextBuffer,
    pub(super) string: Option<(crate::LocalState<StringBinding>, &'t mut String)>,
    pub(super) placeholder: Cow<'t, str>,
    paste_handler: Option<crate::engine::PasteHandler>,
    validation_error: Option<Cow<'t, str>>,
    pub(super) autofocus: bool,
    pub(super) select_all_on_autofocus: bool,
    pub(super) focus: bool,
    pub(super) scroll: Option<crate::ScrollState>,
}
impl<'u, 'e, 't> Input<'u, 'e, 't> {
    pub(super) fn from_leaf(inner: Leaf<'u, 'e, 't>, buffer: &crate::TextBuffer) -> Self {
        Self {
            inner,
            buffer: buffer.clone(),
            string: None,
            placeholder: Cow::Borrowed(""),
            paste_handler: None,
            validation_error: None,
            autofocus: false,
            select_all_on_autofocus: false,
            focus: false,
            scroll: None,
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct InputResponse {
    changed: bool,
    submitted: bool,
    navigation: Option<crate::InputNavigation>,
    pub(crate) clicked: bool,
    /// Whether the backend focused this field when it was declared.
    focused: bool,
}
impl InputResponse {
    pub const fn changed(self) -> bool {
        self.changed
    }
    pub const fn submitted(self) -> bool {
        self.submitted
    }
    pub const fn navigation(self) -> Option<crate::InputNavigation> {
        self.navigation
    }
    pub const fn focused(self) -> bool {
        self.focused
    }
}
impl<'t> crate::ImplicitKey for Input<'_, '_, 't> {
    fn key_of(&self) -> Key {
        self.inner.key
    }
    #[inline(always)]
    fn set_key(mut self, key: Key) -> Self {
        self.inner.key = key;
        self
    }
}
impl<'t> Input<'_, '_, 't> {
    /// Expose this editable input to assistive technology as a search box.
    pub fn search(mut self, enabled: bool) -> Self {
        self.inner.style.input_search = enabled;
        self
    }

    pub(crate) fn numeric_editor(mut self, range: crate::NumericTextRange) -> Self {
        self.inner.style.input_numeric_range = Some(range);
        self
    }

    /// Mark this editor invalid, independently of any error message.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.inner.style.input_invalid = invalid;
        self
    }

    /// Mark the value invalid and describe why. An enclosing field displays
    /// the message below its controls. An empty message clears this error.
    pub fn validation_error(mut self, message: impl Into<Cow<'t, str>>) -> Self {
        let message = message.into();
        self.validation_error = (!message.is_empty()).then_some(message);
        self
    }

    pub(crate) fn clear_search_on_escape(mut self, enabled: bool) -> Self {
        self.inner.style.input_clear_on_escape = enabled;
        self
    }

    pub(crate) fn cancel_on_escape(mut self) -> Self {
        self.inner.style.input_cancel_on_escape = true;
        self
    }

    pub(crate) fn suggestion_anchor(mut self, anchor: u64, expanded: bool) -> Self {
        self.inner.style.anchor_id = Some(anchor);
        self.inner.style.role = Some(crate::WidgetRole::ComboBox);
        self.inner.style.expanded = Some(expanded);
        self.navigation(true)
    }

    pub(crate) fn suggestions_in(mut self, anchor: u64, expanded: bool) -> Self {
        self.inner.style.input_suggestion_anchor = Some(anchor);
        self.inner.style.role = Some(crate::WidgetRole::ComboBox);
        self.inner.style.expanded = Some(expanded);
        self.navigation(true)
    }

    pub(crate) fn empty_backspace(mut self) -> Self {
        self.inner.style.input_empty_backspace = true;
        self
    }

    /// Keep native input, caret and semantics, with visuals supplied by a parent.
    /// The parent must provide an appropriate focus indication.
    #[inline(always)]
    pub fn unstyled(mut self) -> Self {
        self.inner.style.control_chrome = false;
        self.inner.style.background = None;
        self.inner.style.border_width = 0.;
        self.inner.style.padding = 0.;
        self.inner.style.padding_x = None;
        self.inner.style.padding_y = None;
        // Even an empty editor needs one line for caret, IME and semantics.
        // Remove the shared frame's vertical insets from its control minimum.
        let m = self
            .inner
            .ui
            .as_ref()
            .expect("input context")
            .theme()
            .metrics;
        self.inner.style.min_height = Some(
            (m.control_height as f32 - m.control_padding_y() * 2. - 2.)
                .max(f32::from(self.inner.style.font_size) * 1.4),
        );
        self.inner.style.radius = 0.;
        self
    }

    /// Explicitly reveal a secret in a supporting native editor.
    #[inline(always)]
    pub fn password_visible(mut self, visible: bool) -> Self {
        self.inner.style.input_password_visible = visible;
        self
    }
    /// Enable or disable IME composition for this field. Direct typing and paste still work.
    pub fn ime_enabled(mut self, enabled: bool) -> Self {
        self.inner.style.input_ime_disabled = !enabled;
        self
    }

    /// Keep the field focusable and selectable while preventing user edits.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.inner.style.input_read_only = read_only;
        self
    }
    /// Grow a multiline editor with its wrapped content up to `maximum` visible lines.
    /// Excess content scrolls. Zero maximum sizes from hard lines without a limit.
    pub fn lines(mut self, minimum: u16, maximum: u16) -> Self {
        if self.buffer.is_multiline() {
            let minimum = minimum.max(1);
            let maximum = if maximum == 0 {
                0
            } else {
                maximum.max(minimum)
            };
            self.inner.style.layout.input_line_limits =
                Some(crate::InputLineLimits::new(minimum, maximum));
        }
        self
    }

    /// Maximum user-entered length in UTF-16 code units. Zero is unlimited.
    /// Programmatic updates and undo are unchanged.
    pub fn max_length(mut self, units: usize) -> Self {
        self.inner.style.layout.input_max_length = units;
        self
    }

    /// Handle pasted text before the editor inserts it. Returning true takes
    /// the paste and leaves the editor's value, selection and history intact.
    /// The text is empty if the clipboard has no textual representation.
    /// The owned handler runs only while this declaration is mounted.
    pub fn on_paste(mut self, handler: impl Fn(&str) -> bool + 'static) -> Self {
        self.paste_handler = Some(std::rc::Rc::new(handler));
        self
    }

    /// Set the placeholder's ink without changing the entered value's color.
    pub fn placeholder_color(mut self, color: Color) -> Self {
        self.inner.style.layout.input_placeholder_color = Some(color);
        self
    }

    /// Set the painted caret width. Zero hides it and retains IME placement.
    pub fn caret_width(mut self, pixels: f32) -> Self {
        self.inner.style.layout.input_caret_width = Some(if pixels < 0. { 0. } else { pixels });
        self
    }

    /// Set the editor's painted and measured line height in logical pixels.
    pub fn fixed_line_height(mut self, pixels: f32) -> Self {
        self.inner.style.layout.input_line_height = Some(pixels);
        if self.inner.style.layout.input_line_limits.is_none() {
            let minimum = if self.buffer.is_multiline() { 3 } else { 1 };
            self.inner.style.layout.input_line_limits =
                Some(crate::InputLineLimits::new(minimum, 0));
        }
        self
    }

    /// Keep a multiline buffer's hard lines intact and enable sideways scrolling.
    pub fn no_wrap(mut self) -> Self {
        self.inner.style.input_no_wrap = true;
        self
    }
    /// Bind a multiline input's scroll position and limits to view state.
    pub fn track_scroll(mut self, state: &crate::ScrollState) -> Self {
        self.scroll = Some(state.clone());
        self
    }
    /// Focus once when mounted; subsequent frames never steal focus.
    #[inline(always)]
    pub fn autofocus(mut self, enabled: bool) -> Self {
        self.autofocus = enabled;
        self
    }
    /// Select the existing value when autofocus first mounts this field.
    /// Find bars use this so reopening is immediately ready for replacement.
    #[inline(always)]
    pub(crate) fn select_all_on_autofocus(mut self, enabled: bool) -> Self {
        self.select_all_on_autofocus = enabled;
        self
    }
    /// Explicit one-shot focus request. Applications pass true only on an action.
    #[inline(always)]
    pub fn request_focus(mut self, requested: bool) -> Self {
        self.focus = requested;
        self
    }
    /// Route unmodified Up/Down/PageUp/PageDown/Escape into this input's response.
    /// IME composition and ordinary editor shortcuts retain priority.
    #[inline(always)]
    pub fn navigation(mut self, enabled: bool) -> Self {
        self.inner.style.input_navigation = enabled;
        self
    }
    /// Route find traversal/dismissal keys without exposing host events to the
    /// composed search field.
    #[inline(always)]
    pub(crate) fn find_navigation(mut self, enabled: bool) -> Self {
        self.inner.style.input_find_navigation = enabled;
        self
    }
    #[inline(always)]
    pub fn placeholder(mut self, hint: impl Into<Cow<'t, str>>) -> Self {
        self.placeholder = hint.into();
        self
    }
    #[inline(always)]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.inner.style.disabled |= disabled;
        self
    }
    #[inline(always)]
    fn finish(&mut self) -> (Option<crate::Entity>, InputResponse) {
        let Some(ui) = self.inner.ui.take() else {
            return (None, InputResponse::default());
        };
        if (self.inner.style.input_read_only || self.inner.style.input_ime_disabled)
            && self.buffer.is_composing()
        {
            self.buffer.edit(crate::InputEdit::ClearPreedit);
        }
        self.inner.style.input_revision = self.buffer.revision();
        if let Some(limits) = &mut self.inner.style.layout.input_line_limits {
            limits.no_wrap = self.inner.style.input_no_wrap;
            if self.buffer.is_multiline()
                && self.inner.style.height.is_none()
                && self.inner.style.height_percent.is_none()
            {
                limits.content_revision = self.buffer.layout_revision();
            }
        }
        self.inner.style.disabled |= ui.inherited.disabled;
        self.inner.style.input_invalid |= self.validation_error.is_some();
        let entity = ui.engine.declare(
            ui.parent,
            self.inner.key,
            ui.scope,
            Kind::TextInput,
            self.inner.style,
            std::mem::take(&mut self.inner.text),
        );
        ui.engine.set_validation_error(
            entity,
            self.validation_error
                .take()
                .map(|message| crate::engine::ValidationError {
                    field: ui.validation_field,
                    message: message.into_owned(),
                }),
        );
        if self.focus && !self.inner.style.disabled {
            ui.engine.request_focus(entity);
        }
        ui.engine.bind_scroll(entity, self.scroll.take());
        if let Some(handler) = self.paste_handler.take() {
            ui.engine.input_paste_handlers.insert(entity, handler);
        } else {
            ui.engine.input_paste_handlers.remove(&entity);
        }
        let counters = self.buffer.counters();
        ui.engine
            .text_edit_menu_labels
            .entry(entity)
            .or_default()
            .translate(ui.localizer);
        let focused = ui.engine.focused() == Some(entity);
        let mut response = ui.engine.inputs.get(&entity).map_or(
            InputResponse::default(),
            |(buffer, _, previous)| InputResponse {
                changed: buffer.same_storage(&self.buffer) && previous.0 != counters.0,
                submitted: buffer.same_storage(&self.buffer) && previous.1 != counters.1,
                navigation: None,
                clicked: false,
                focused,
            },
        );
        response.focused = focused;
        response.clicked =
            self.inner.style.role == Some(crate::WidgetRole::ComboBox) && ui.engine.clicked(entity);
        match ui.engine.inputs.entry(entity) {
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                let binding = entry.get_mut();
                binding.0 = self.buffer.clone();
                if binding.1 != self.placeholder {
                    self.buffer.invalidate();
                    let node = ui.engine.nodes.get_mut(entity).unwrap();
                    node.style.input_revision = self.buffer.revision();
                    node.pending_changes |= Changes::PAINT | Changes::SEMANTICS;
                    binding.1.clear();
                    binding.1.push_str(&self.placeholder);
                }
                binding.2 = counters;
            }
            std::collections::hash_map::Entry::Vacant(entry) => {
                if self.autofocus && !self.inner.style.disabled {
                    ui.engine.autofocus_request = Some(entity);
                    if self.select_all_on_autofocus {
                        self.buffer.edit(crate::InputEdit::SelectAll);
                        let node = ui.engine.nodes.get_mut(entity).unwrap();
                        node.style.input_revision = self.buffer.revision();
                        node.pending_changes |= Changes::PAINT | Changes::SEMANTICS;
                    }
                }
                entry.insert((
                    self.buffer.clone(),
                    self.placeholder.to_string(),
                    self.buffer.counters(),
                ));
            }
        }
        if let Some((state, target)) = &mut self.string {
            let mut binding = state.value.borrow_mut();
            if binding.external_sync {
                response.changed = false;
                binding.external_sync = false;
            } else if response.changed {
                if self.inner.style.disabled {
                    self.buffer.set((**target).clone().into());
                    binding.external_sync = true;
                } else {
                    let text = self.buffer.text().unwrap_or_default();
                    **target = text.clone();
                    binding.synced = text;
                }
            }
        }
        let response = if self.inner.style.disabled {
            InputResponse::default()
        } else {
            response.navigation = self.buffer.take_navigation();
            if response.changed || response.submitted || response.navigation.is_some() {
                ui.engine.changes.insert(Changes::VIEW);
            }
            response
        };
        (Some(entity), response)
    }
    pub fn response(mut self) -> InputResponse {
        self.finish().1
    }
    pub(crate) fn bound_response(mut self) -> (BoundEditor<'t>, InputResponse) {
        let (entity, response) = self.finish();
        let (state, value) = self.string.take().expect("string-bound editor");
        (
            BoundEditor {
                entity: entity.expect("declared editor"),
                state,
                value,
            },
            response,
        )
    }
    /// Consume the input and report whether its bound text changed.
    pub fn changed(self) -> bool {
        self.response().changed()
    }
    /// Consume the input and report whether it was submitted.
    pub fn submitted(self) -> bool {
        self.response().submitted()
    }
}
impl Drop for Input<'_, '_, '_> {
    fn drop(&mut self) {
        self.finish();
    }
}
