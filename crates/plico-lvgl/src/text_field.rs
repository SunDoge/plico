//! Native editable text with app-owned storage, including masked secrets.
use std::hash::Hash;

use plico::TextBuffer;
use plico_tree::{
    BoxConstraints, BoxStyle, DirtyFlags, EventResult, Key, LayoutCx, PaintCx, Size, Ui, Widget,
    WidgetSpec,
};

#[must_use = "call .show(ui) to render"]
pub struct TextField {
    key: Option<Key>,
    field: NativeTextField,
}

pub struct NativeTextField {
    pub(crate) buffer: TextBuffer,
    pub(crate) style: BoxStyle,
    pub(crate) font_size: u16,
    pub(crate) placeholder: String,
    pub(crate) revealed: bool,
}

impl Widget for NativeTextField {
    fn interactive(&self) -> bool {
        !self.style.disabled
    }

    fn focusable(&self) -> bool {
        !self.style.disabled
    }

    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.style.resolve_size(constraints, 220., 34.)
    }

    fn paint(&self, _: &mut PaintCx<'_>, _: &mut plico_tree::Scene) {}

    fn replace_native_text(&mut self, text: &str) -> EventResult {
        if self.style.disabled || self.buffer.with_value(|previous| previous == text) {
            return EventResult::IGNORED;
        }
        self.buffer.set(text.to_owned().into());
        EventResult::REBUILD
    }

    fn submit_native_text(&mut self) -> EventResult {
        if self.style.disabled {
            return EventResult::IGNORED;
        }
        self.buffer.edit(plico::InputEdit::Submit);
        EventResult::REBUILD
    }

    plico_tree::impl_widget_any!();
}

impl TextField {
    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn height(mut self, value: impl Into<plico::Length>) -> Self {
        self.field.style.height = value.into();
        self
    }

    pub fn width(mut self, value: impl Into<plico::Length>) -> Self {
        self.field.style.width = value.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.field.style.disabled = disabled;
        self
    }

    pub fn font_size(mut self, size: u16) -> Self {
        self.field.font_size = size;
        self
    }

    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.field.placeholder = text.into();
        self
    }

    pub fn password_visible(mut self, visible: bool) -> Self {
        self.field.revealed = visible;
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) {
        ui.widget(self);
    }
}

impl WidgetSpec for TextField {
    type Widget = NativeTextField;
    type Response = ();

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (NativeTextField, ()) {
        (self.field, ())
    }

    fn update(self, widget: &mut NativeTextField) -> (DirtyFlags, ()) {
        let dirty = if widget.style != self.field.style || widget.font_size != self.field.font_size
        {
            DirtyFlags::LAYOUT | DirtyFlags::PAINT
        } else {
            DirtyFlags::empty()
        };
        *widget = self.field;
        (dirty, ())
    }
}

/// Declare a native LVGL text control backed by a shared app buffer.
pub fn text_field(buffer: &TextBuffer) -> TextField {
    TextField {
        key: None,
        field: NativeTextField {
            buffer: buffer.clone(),
            style: BoxStyle::default(),
            font_size: 16,
            placeholder: String::new(),
            revealed: false,
        },
    }
}
