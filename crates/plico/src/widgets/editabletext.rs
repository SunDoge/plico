//! EditableText follows MyGO ui/editable.go at
//! 2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc (licenses/MyGo-MIT.txt).
use crate::{CollectionEvent, Entity, InputEdit, Key, Layout, WidgetRole, prelude::*};
use std::time::Duration;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum State {
    #[default]
    Reading,
    Waiting(Duration),
    Editing,
    RestoreFocus,
}

/// Display text that can be renamed in place with a double-click or Enter.
/// The application value changes only when the new text is accepted.
pub fn editable_text<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    value: &'t mut String,
) -> EditableText<'u, 'e, 't> {
    let collection = cx.engine.collection_edit_row(cx.parent);
    let layout = row(cx).align(Align::Center).min_width(0.);
    let layout = if collection.is_some() {
        layout.width_percent(100.)
    } else {
        layout
    };
    EditableText {
        collection,
        layout,
        value,
    }
}

#[must_use = "call response or changed to declare the editable text"]
pub struct EditableText<'u, 'e, 't> {
    layout: Layout<'u, 'e>,
    value: &'t mut String,
    collection: Option<(Entity, Entity)>,
}

impl ImplicitKey for EditableText<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.layout.key_of()
    }

    fn set_key(mut self, key: Key) -> Self {
        self.layout = self.layout.set_key(key);
        self
    }
}

impl EditableText<'_, '_, '_> {
    /// Position the resting label inside its available width.
    pub fn justify(mut self, justify: Justify) -> Self {
        self.layout = self.layout.justify(justify);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.layout = self.layout.disabled(disabled);
        self
    }

    pub fn changed(self) -> bool {
        self.response().changed()
    }

    pub fn response(self) -> EditableTextResponse {
        let Self {
            layout,
            value,
            collection,
        } = self;
        layout
            .collection_editor(collection.is_some())
            .children(|cx| {
                let state = cx.state(State::default);
                let mut current = if cx.inherited.disabled {
                    State::Reading
                } else {
                    state.get()
                };
                let label_key = Key::Static("editable-text-label");
                let mut start = collection.is_none()
                    && current == State::Reading
                    && !cx.inherited.disabled
                    && cx
                        .engine
                        .find(cx.parent, label_key)
                        .is_some_and(|entity| cx.engine.clicked(entity));
                if let Some((row, owner)) = collection {
                    let mut after = match current {
                        State::Waiting(after) => Some(after),
                        _ => None,
                    };
                    for event in cx.engine.take_collection_events(cx.parent) {
                        if let CollectionEvent::RenameClick { after: deadline } = event {
                            after = deadline;
                        }
                    }
                    if current != State::Editing && !cx.inherited.disabled {
                        let requested = cx
                            .engine
                            .node(row)
                            .and_then(|row| row.style.collection_item)
                            .is_some_and(|(position, _, _)| {
                                cx.engine.collection_rename.get(&owner)
                                    == Some(&position.saturating_sub(1))
                            });
                        if requested {
                            cx.engine.collection_rename.remove(&owner);
                        }
                        start = requested || cx.engine.clicked(cx.parent);
                        current = State::Reading;
                        if !start
                            && cx
                                .engine
                                .node(row)
                                .is_some_and(|row| row.style.selected == Some(true))
                            && let Some(after) = after
                        {
                            if cx.now() >= after {
                                start = true;
                            } else {
                                current = State::Waiting(after);
                                cx.request_rebuild_at(after);
                            }
                        }
                    }
                }
                if !start && current != State::Editing {
                    if collection.is_some() {
                        if let Some((_, owner)) = collection
                            && cx
                                .engine
                                .collection_edits
                                .get(&owner)
                                .is_some_and(|&(_, editor)| editor == cx.parent)
                        {
                            cx.engine.collection_edits.remove(&owner);
                        }
                        text(cx, value.as_str()).ellipsis(true);
                        state.commit(current);
                        return EditableTextResponse::default();
                    }
                    button_base(cx, value.as_str())
                        .key(label_key)
                        .double_click_activation()
                        .semantic_role(WidgetRole::Label)
                        .align(Align::Center)
                        .min_width(0.)
                        .children(|cx| {
                            if current == State::RestoreFocus {
                                cx.request_focus();
                            }
                            text(cx, value.as_str()).ellipsis(true).semantic_hidden();
                        });
                    state.commit(State::Reading);
                    return EditableTextResponse {
                        clicked: !cx.inherited.disabled && cx.engine.clicked(cx.parent),
                        ..Default::default()
                    };
                }

                let buffer = cx.state(TextBuffer::new).get();
                if start {
                    buffer.set(value.clone().into());
                    let end = value
                        .rfind('.')
                        .filter(|&dot| dot != 0)
                        .unwrap_or(value.len());
                    buffer.edit(InputEdit::SelectRange(0, end));
                    state.commit(State::Editing);
                }

                let metrics = cx.theme().metrics;
                let pad = f32::from(metrics.spacing) * 0.5;
                let inline = -(pad * 2. + 1.);
                let block = -(pad + 1.);
                let editor_key = Key::Static("editable-text-input");
                let input = text_input(cx, "Edit text", &buffer)
                    .key(editor_key)
                    .unstyled()
                    .grow(1.)
                    .min_width(metrics.space(10))
                    .min_height((f32::from(metrics.font_size) * 1.4).ceil() + pad * 2. + 2.)
                    .padding_x(pad * 2.)
                    .padding_y(pad)
                    .margin_edges(Edges::new(
                        block.into(),
                        inline.into(),
                        block.into(),
                        inline.into(),
                    ))
                    .radius(f32::from(metrics.space(1)))
                    .background(Color::Surface)
                    .color(Color::Foreground)
                    .border(1., Color::Accent)
                    .request_focus(start)
                    .cancel_on_escape();
                let input = if collection.is_some() {
                    input.width(0.).min_width(0.)
                } else {
                    input
                }
                .response();
                let cancelled = input.navigation() == Some(InputNavigation::Cancel);
                // A settle pass can run again before the host applies the focus
                // request. That is still entry into editing, not a blur.
                let focus_pending = cx.engine.focus_request.as_ref().is_some_and(|request| {
                    cx.engine.find(cx.parent, editor_key) == Some(request.target)
                });
                if (start || focus_pending || input.focused()) && !input.submitted() && !cancelled {
                    if let Some((row, owner)) = collection {
                        cx.engine.collection_edits.insert(owner, (row, cx.parent));
                    }
                    return EditableTextResponse {
                        editing: true,
                        ..Default::default()
                    };
                }
                let draft = buffer.text().unwrap_or_default();
                let changed = !cancelled && *value != draft;
                if changed {
                    *value = draft;
                }
                let restore = input.submitted() || cancelled;
                if let Some((_, owner)) = collection {
                    if cx
                        .engine
                        .collection_edits
                        .get(&owner)
                        .is_some_and(|&(_, editor)| editor == cx.parent)
                    {
                        cx.engine.collection_edits.remove(&owner);
                    }
                    if restore {
                        cx.engine.request_focus(owner);
                    }
                }
                state.set(if restore && collection.is_none() {
                    State::RestoreFocus
                } else {
                    State::Reading
                });
                EditableTextResponse {
                    changed,
                    ..Default::default()
                }
            })
            .inner
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditableTextResponse {
    clicked: bool,
    editing: bool,
    changed: bool,
}

impl EditableTextResponse {
    /// A single click on the resting label when no enclosing control takes it.
    pub const fn clicked(self) -> bool {
        self.clicked
    }

    pub const fn editing(self) -> bool {
        self.editing
    }

    pub const fn changed(self) -> bool {
        self.changed
    }
}
