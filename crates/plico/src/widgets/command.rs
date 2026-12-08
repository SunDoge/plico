//! Searchable modal command palette, ported from MyGO ui/command/command.go
//! (MIT, revision 2b2ff53d; see third_party/mygo-LICENSE).
mod search;
use crate::{AccessibilityMetadata, Entity, Shortcut, WidgetRole, prelude::*};
mod session;
#[doc(hidden)]
pub use session::CommandSearch;

#[derive(Default)]
struct Session {
    search: CommandSearch,
    shown: bool,
    modal: ModalState,
    scroll: crate::ScrollState,
    row_height: f32,
}

/// An app-defined action. IDs must be nonempty and unique in the palette.
/// Shortcuts are presented to the user. Applications own the bindings.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct CommandItem {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub keywords: String,
    pub shortcut: Option<Shortcut>,
    pub disabled: bool,
}

impl CommandItem {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            ..Default::default()
        }
    }
}

/// Application-owned palette options. Set `open` to show it. Closing clears the query.
#[derive(Default, Clone, PartialEq)]
pub struct CommandPalette {
    pub open: bool,
    pub query: String,
    pub label: String,
    pub placeholder: String,
    pub empty_text: String,
    /// Maximum panel width in DIPs, default 560.
    pub width: f32,
    /// Maximum results viewport height in DIPs, default 320.
    pub height: f32,
}

/// Declare every frame, including while closed. Returns the chosen ID once.
#[crate::component]
pub fn command_palette(
    cx: &mut UiContext,
    state: &mut CommandPalette,
    items: &[CommandItem],
) -> Option<String> {
    let session = cx.state(Session::default);
    let mut session = session.value.borrow_mut();
    if !state.open {
        if session.shown {
            state.query.clear();
            session.shown = false;
        }
        session.modal.close();
        return None;
    }
    let opening = !session.shown;
    session.shown = true;
    let search = cx.tr("search-placeholder", "Search");
    let no_results = cx.tr("command-no-results", "No results");
    let label = if state.label.is_empty() {
        search.as_ref()
    } else {
        &state.label
    };
    let placeholder = if state.placeholder.is_empty() {
        search.as_ref()
    } else {
        &state.placeholder
    };
    let empty = if state.empty_text.is_empty() {
        no_results.as_ref()
    } else {
        &state.empty_text
    };
    let [vw, vh] = cx.viewport_size();
    let width = if state.width > 0. { state.width } else { 560. };
    let height = if state.height > 0. {
        state.height
    } else {
        320.
    };
    let metrics = cx.theme().metrics;
    let height = height.min((vh - 58. - f32::from(metrics.control_height)).max(1.));
    let row_height = (f32::from(metrics.font_size) * 1.5 + 28.).max(48.);
    let row_height_changed = session.row_height != row_height;
    session.row_height = row_height;
    if opening {
        session.scroll.scroll_to(0., 0.);
    }
    let panel = crate::Style {
        width: Some(width.min((vw - 32.).max(1.))),
        gap: 8.,
        padding: 8.,
        radius: 12.,
        background: Some(Color::Surface),
        border_width: 1.,
        border_color: Color::Border,
        ..Default::default()
    };
    let mut modal = std::mem::take(&mut session.modal);
    modal.open();
    let mut picked = None;
    let response = dialog_base(cx, &mut modal)
        .title(label)
        .panel_style(panel)
        .backdrop_style(crate::Style {
            background: Some(Color::Literal(0)),
            opacity: 0.35,
            ..Default::default()
        })
        .children(|cx| {
            let buffer = cx.state(TextBuffer::new).get();
            if opening || state.query != session.search.last_query() {
                buffer.set(state.query.clone().into());
            }
            let (field, input) = cx.capture_control(|cx| {
                let anchor = cx.anchor_token(crate::Key::Static("command-query"));
                text_input(cx, label, &buffer)
                    .width_percent(100.)
                    .placeholder(placeholder)
                    .suggestion_anchor(anchor, true)
                    .cancel_on_escape()
                    .request_focus(opening)
                    .response()
            });
            if input.navigation() == Some(InputNavigation::Cancel) {
                cx.close_modal();
                return;
            }
            state.query = buffer.text().unwrap_or_default();
            let refresh = session.search.refresh(items, &state.query, opening);
            let moved = session.search.step(input.navigation());
            let selected = session.search.selected();
            if row_height_changed {
                session
                    .scroll
                    .scroll_to(0., selected.unwrap_or(0) as f32 * row_height);
            }
            if input.submitted()
                && let Some(i) = selected
            {
                picked = Some(items[session.search.matches()[i]].id.clone());
                cx.close_modal();
                return;
            }
            let mut active = None;
            let (list, _) = cx.capture_element(|cx| {
                column(cx)
                    .semantic_role(WidgetRole::ListBox)
                    .semantic_label(label)
                    .width_percent(100.)
                    .height(height)
                    .children(|cx| {
                        if session.search.matches().is_empty() {
                            column(cx)
                                .semantic_role(WidgetRole::Status)
                                .padding(12.)
                                .children(|cx| {
                                    text(cx, empty).color(Color::Muted);
                                });
                        } else {
                            virtual_list(cx, session.search.matches().len(), row_height)
                                .track_scroll(&session.scroll)
                                .height(height)
                                .width_percent(100.)
                                .reveal(selected.filter(|_| refresh || moved))
                                .rows(
                                    |i| {
                                        crate::macro_support::site_id(
                                            &items[session.search.matches()[i]].id,
                                            0,
                                        )
                                    },
                                    |cx, i| {
                                        let item = &items[session.search.matches()[i]];
                                        let (entity, response) = command_row(
                                            cx,
                                            item,
                                            selected == Some(i),
                                            i + 1,
                                            session.search.matches().len(),
                                        );
                                        if selected == Some(i) {
                                            active = entity;
                                        }
                                        if response.clicked() {
                                            picked = Some(item.id.clone());
                                        }
                                    },
                                );
                        }
                    });
            });
            if let Some(field) = field {
                cx.set_control_active_descendant(field, active);
                cx.engine.set_accessibility_metadata(
                    field,
                    AccessibilityMetadata {
                        controls: list,
                        ..Default::default()
                    },
                );
            }
            if picked.is_some() {
                cx.close_modal();
            }
        });
    session.modal = modal;
    if picked.is_some() || response.dismissed() || !session.modal.is_open() {
        state.open = false;
        state.query.clear();
        session.shown = false;
        cx.request_rebuild();
    }
    picked
}

fn command_row(
    cx: &mut UiContext,
    item: &CommandItem,
    selected: bool,
    position: usize,
    size: usize,
) -> (Option<Entity>, crate::Response) {
    cx.capture_element(|cx| {
        let button = button_base(cx, &item.title)
            .semantic_role(WidgetRole::Option)
            .checked(selected)
            .selected(selected)
            .keep_pointer_focus()
            .tab_stop(false)
            .disabled(item.disabled)
            .height(percent(100.))
            .width_percent(100.)
            .min_height(0.)
            .padding_x(10.)
            .padding_y(5.)
            .align(Align::Center)
            .gap(12.)
            .radius(6.);
        let button = if selected {
            button
                .background(Color::Accent)
                .hover_background(Color::Accent)
        } else {
            button.hover_background(Color::ControlHover)
        };
        button
            .children(|cx| {
                let shortcut = item.shortcut.map(Shortcut::label);
                let color = if selected {
                    Color::OnAccent
                } else {
                    Color::Foreground
                };
                column(cx).grow(1.).min_width(0.).children(|cx| {
                    text(cx, &item.title)
                        .weight(500)
                        .color(color)
                        .ellipsis(true);
                    if !item.detail.is_empty() {
                        text(cx, &item.detail)
                            .font_size(12)
                            .color(if selected { color } else { Color::Muted })
                            .ellipsis(true);
                    }
                });
                if let Some(label) = &shortcut {
                    text(cx, label).font_size(12).color(color);
                }
                cx.engine.set_accessibility_metadata(
                    cx.parent,
                    AccessibilityMetadata {
                        description: (!item.detail.is_empty()).then(|| item.detail.clone()),
                        keyboard_shortcut: shortcut,
                        set_membership: Some((position, size)),
                        ..Default::default()
                    },
                );
            })
            .response
    })
}
