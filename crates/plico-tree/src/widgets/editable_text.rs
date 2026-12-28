//! Inline renaming follows MyGO ui/editable.go at 2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc.
//! See licenses/MyGo-MIT.txt.

use crate::widget::prelude::*;

use super::{
    InputNavigation,
    click_sequence::ClickSequence,
    text,
    text::{Text, TextWidget},
    text_input,
};

#[derive(Default)]
struct Edit {
    draft: Option<String>,
    restore_focus: bool,
}

#[must_use = "call .show(ui) to render"]
#[derive(plico::Defaults)]
#[required(value)]
pub struct EditableText<'a> {
    value: &'a mut String,
    placeholder: &'a str,
    key: Option<Key>,
    disabled: bool,
}

#[derive(Default)]
pub struct EditableTextResponse {
    pub editing: bool,
    pub changed: bool,
    pub clicked: bool,
}

/// Display text that enters inline editing on a double click, Enter, or F2.
pub fn editable_text(value: &mut String) -> EditableText<'_> {
    EditableText::with_defaults(value)
}

impl<'a> EditableText<'a> {
    plico::builder_setters! {
        key(key: impl Hash) => key = Some(Key::of(key));
        placeholder(placeholder: &'a str);
        disabled(value: bool);
    }

    pub fn show(self, ui: &mut Ui<'_>) -> EditableTextResponse {
        let key = self.key;
        if let Some(key) = key {
            ui.keyed(key, |ui| self.show_local(ui))
        } else {
            self.show_local(ui)
        }
    }

    #[rustfmt::skip]
    fn show_local(self, ui: &mut Ui<'_>) -> EditableTextResponse {
        ui.local(Edit::default, |state, ui| {
            if self.disabled {
                state.draft = None;
                state.restore_focus = false;
            }
            if let Some(draft) = &mut state.draft {
                let end = self.value.rfind('.').filter(|dot| *dot != 0).unwrap_or(self.value.len());
                let response = text_input("Edit text", draft).width(220.).autofocus(true).navigation(true)
                    .initial_selection(0, end).show(ui);
                let cancelled = response.navigation() == Some(InputNavigation::Cancel);
                if !cancelled && !response.submitted() && response.focused {
                    return EditableTextResponse {
                        editing: true,
                        ..Default::default()
                    };
                }
                let changed = !cancelled && *self.value != *draft;
                if changed {
                    self.value.clone_from(draft);
                }
                state.draft = None;
                state.restore_focus = cancelled || response.submitted();
                ui.request_rebuild();
                return EditableTextResponse {
                    changed,
                    ..Default::default()
                };
            }
            let (id, response) = ui.widget(RenameSpec {
                label: text(if self.value.is_empty() { self.placeholder } else { self.value.as_str() })
                    .font_size(f32::from(ui.theme().metrics.font_size))
                    .color(if self.value.is_empty() { Color::Muted } else { Color::Foreground }),
                disabled: self.disabled,
            });
            if std::mem::take(&mut state.restore_focus) {
                ui.set_focus(id);
            }
            if response.editing {
                state.draft = Some(self.value.clone());
                ui.request_rebuild();
            }
            response
        })
    }
}

leaf_component!(EditableText<'_> => EditableTextResponse);

struct RenameSpec<'a> {
    label: Text<'a>,
    disabled: bool,
}

#[derive(plico::Defaults)]
#[required(label, disabled)]
struct RenameLabel {
    label: TextWidget,
    disabled: bool,
    held: bool,
    clicks: ClickSequence,
    pending: EditableTextResponse,
}

impl WidgetSpec for RenameSpec<'_> {
    type Widget = RenameLabel;
    type Response = EditableTextResponse;

    fn mount(self) -> (RenameLabel, EditableTextResponse) {
        (
            RenameLabel::with_defaults(self.label.mount().0, self.disabled),
            Default::default(),
        )
    }

    fn update(self, widget: &mut RenameLabel) -> (DirtyFlags, EditableTextResponse) {
        let mut dirty = self.label.update(&mut widget.label).0;
        if widget.disabled != self.disabled {
            widget.disabled = self.disabled;
            widget.held = false;
            widget.clicks.clear();
            dirty |= DirtyFlags::PAINT;
        }
        (dirty, std::mem::take(&mut widget.pending))
    }
}

impl Widget for RenameLabel {
    fn focusable(&self) -> bool {
        !self.disabled
    }

    fn interactive(&self) -> bool {
        !self.disabled
    }

    crate::widget::delegate_widget!(label: layout, paint);

    fn accessibility(&self, cx: &AccessCx<'_>, node: &mut SemanticNode) {
        self.label.accessibility(cx, node);
        node.disabled = self.disabled;
    }

    fn focus_changed(&mut self, focused: bool) -> DirtyFlags {
        if !focused {
            self.clicks.clear();
            self.held = false;
        }
        DirtyFlags::PAINT
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if self.disabled {
            return EventResult::IGNORED;
        }
        match event {
            UiEvent::Key(event)
                if event.phase == KeyPhase::Down
                    && matches!(event.key.as_str(), "Enter" | "F2") =>
            {
                self.pending.editing = true;
                EventResult::REBUILD
            }
            UiEvent::Pointer(event) => match event.phase {
                PointerPhase::Down if event.button == Some(PointerButton::Primary) => {
                    cx.focus_self();
                    self.held = true;
                    EventResult::HANDLED
                }
                PointerPhase::Up
                    if std::mem::take(&mut self.held)
                        && cx
                            .rect()
                            .contains(kurbo::Point::new(event.position.x, event.position.y)) =>
                {
                    let count = self.clicks.press(event, cx.now(), cx.multi_click_settings);
                    self.pending.editing = count == 2;
                    self.pending.clicked = count == 1;
                    EventResult::REBUILD
                }
                PointerPhase::Cancel => {
                    self.held = false;
                    self.clicks.clear();
                    EventResult::HANDLED
                }
                _ => EventResult::IGNORED,
            },
            _ => EventResult::IGNORED,
        }
    }
}
