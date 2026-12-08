//! Source-list rows and disclosures, composed from ordinary buttons and labels.

use std::{borrow::Cow, hash::Hash, rc::Rc};

use plico::{Direction, SvgAsset, icons};
use plico_renderer::{PointerButton, PointerPhase, SemanticNode, SemanticRole, UiEvent};

use super::{Choice, Scope, sidebar_widget};
use crate::{
    AccessCx, Align, BoxConstraints, Color, DirtyFlags, EventCx, EventResult, Key, LayoutCx,
    PaintCx, Response, Scene, Size, Ui, Widget, WidgetSpec,
    widgets::{Button, ButtonWidget, button_base, column, icon, text},
};

#[must_use = "call .show(ui) to render"]
pub struct SidebarEntry<'a> {
    label: Cow<'a, str>,
    selected: bool,
    disabled: bool,
    key: Option<Key>,
    icon: Option<&'a SvgAsset>,
    label_opacity: f32,
}

pub fn sidebar_entry<'a>(label: impl Into<Cow<'a, str>>, selected: bool) -> SidebarEntry<'a> {
    SidebarEntry {
        label: label.into(),
        selected,
        disabled: false,
        key: None,
        icon: None,
        label_opacity: 1.,
    }
}

impl<'a> SidebarEntry<'a> {
    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn icon(mut self, icon: &'a SvgAsset) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Fade the visual label while retaining the item's accessible name.
    pub fn label_opacity(mut self, opacity: f32) -> Self {
        self.label_opacity = opacity.clamp(0., 1.);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn show(self, ui: &mut Ui<'_>) -> Response {
        self.show_with(ui, |_| {})
    }

    /// Add trailing content, such as an unread-count badge.

    pub fn show_with(self, ui: &mut Ui<'_>, trailing: impl FnOnce(&mut Ui<'_>)) -> Response {
        let scope = ui.env::<Scope>().copied();
        let direction = ui.env::<Direction>().copied().unwrap_or(Direction::Ltr);
        let owner = scope.map(|scope| scope.owner);
        let focused = owner.is_some_and(|owner| ui.is_focused(owner)) && ui.tree.window_focused;
        let active = self.selected && focused;
        let spacing = f32::from(ui.theme().metrics.spacing);
        let radius = f32::from(ui.theme().metrics.radius);
        let color = if active {
            Color::OnAccent
        } else {
            Color::Foreground
        };
        let selected_face = if active {
            Color::Accent
        } else {
            Color::ControlPressed
        };
        let mut button = button_base(self.label.as_ref())
            .width_full()
            .min_width(0.)
            .shrink(0.)
            .padding_x(spacing * 2.)
            .padding_y(spacing * 1.5)
            .gap(spacing * 2.)
            .radius(radius)
            .align(Align::Center)
            .direction(direction)
            .disabled(self.disabled)
            .selected(self.selected)
            .hover_background(if self.selected {
                selected_face
            } else {
                Color::ControlHover
            });
        if self.selected {
            button = button.background(selected_face);
        }
        let (id, (mut response, _, label), _) = ui.container(
            EntrySpec {
                button,
                key: self.key,
                owner,
                level: scope.map_or(1, |scope| scope.level),
                item: Item::Choice,
                label: self.label.as_ref(),
            },
            |ui| {
                if let Some(asset) = self.icon {
                    icon(asset)
                        .size(16., 16.)
                        .color(if active {
                            Color::OnAccent
                        } else {
                            Color::Accent
                        })
                        .show(ui);
                }
                text(self.label.as_ref())
                    .ellipsis(true)
                    .grow(1.)
                    .color(color)
                    .opacity(self.label_opacity)
                    .semantic_hidden()
                    .show(ui);
                trailing(ui);
            },
        );
        if let Some(owner) = owner
            && let Some(sidebar) = sidebar_widget(ui, owner)
            && !self.disabled
        {
            sidebar.rows.push(Choice { id, label });
            if self.selected {
                sidebar.active = Some(id);
            }
            if sidebar.pending == Some(id) {
                response.clicked = true;
            }
        }
        response.focused = focused;
        response.hovered = ui.is_hovered(id);
        response
    }
}

/// Choose a row by its stable application identifier.
#[must_use = "call .show(ui) to render"]
pub struct SidebarChoice<'a> {
    id: &'a str,
    selected: &'a mut String,
    entry: SidebarEntry<'a>,
}

pub fn sidebar_choice<'a>(
    id: &'a str,
    selected: &'a mut String,
    label: impl Into<Cow<'a, str>>,
) -> SidebarChoice<'a> {
    let entry = sidebar_entry(label, selected == id).key(id);
    SidebarChoice {
        id,
        selected,
        entry,
    }
}

impl<'a> SidebarChoice<'a> {
    pub fn icon(mut self, icon: &'a SvgAsset) -> Self {
        self.entry = self.entry.icon(icon);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.entry = self.entry.disabled(disabled);
        self
    }

    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        self.show_with(ui, |_| {})
    }

    pub fn show_with(self, ui: &mut Ui<'_>, trailing: impl FnOnce(&mut Ui<'_>)) -> bool {
        if self.entry.show_with(ui, trailing).clicked() && self.selected != self.id {
            self.id.clone_into(self.selected);
            ui.request_rebuild();
            true
        } else {
            false
        }
    }
}

#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct SidebarSection<'a> {
    title: Cow<'a, str>,
    open: Option<&'a mut bool>,
}

pub fn sidebar_section<'a>(title: impl Into<Cow<'a, str>>) -> SidebarSection<'a> {
    SidebarSection {
        title: title.into(),
        open: None,
    }
}

impl<'a> SidebarSection<'a> {
    pub fn disclosure(mut self, open: &'a mut bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn show(self, ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>)) {
        let scope = ui.env::<Scope>().copied();
        let direction = ui.env::<Direction>().copied().unwrap_or(Direction::Ltr);
        let metrics = ui.theme().metrics;
        let spacing = f32::from(metrics.spacing);
        let mut expanded = self.open.as_deref().copied();
        let margin = if ui.has_declared_sibling() {
            spacing * 3.
        } else {
            0.
        };
        column()
            .margin_top(margin)
            .width_full()
            .gap(spacing * 0.5)
            .shrink(0.)
            .group(self.title.as_ref())
            .show(ui, |ui| {
                let button = button_base(self.title.as_ref())
                    .width_full()
                    .min_width(0.)
                    .align(Align::Center)
                    .direction(direction)
                    .padding_x(spacing * 2.)
                    .padding_y(spacing)
                    .radius(f32::from(metrics.radius));
                let button = if scope.is_some() {
                    button.keep_focus()
                } else {
                    button
                };
                let (_, (response, request, _), _) = ui.container(
                    EntrySpec {
                        button,
                        key: None,
                        owner: scope.map(|scope| scope.owner),
                        level: scope.map_or(1, |scope| scope.level),
                        item: Item::Heading(expanded),
                        label: self.title.as_ref(),
                    },
                    |ui| {
                        text(self.title.as_ref())
                            .grow(1.)
                            .ellipsis(true)
                            .font_size(f32::from(metrics.font_size.saturating_sub(1)))
                            .weight(600)
                            .color(Color::Muted)
                            .semantic_hidden()
                            .show(ui);
                        if let Some(shown) = expanded {
                            let arrow = if shown {
                                &icons::CHEVRON_DOWN
                            } else if direction == Direction::Rtl {
                                &icons::CHEVRON_LEFT
                            } else {
                                &icons::CHEVRON_RIGHT
                            };
                            icon(arrow)
                                .size(spacing * 4., spacing * 4.)
                                .color(Color::Muted)
                                .show(ui);
                        }
                    },
                );
                if let Some(open) = self.open {
                    let next = request.unwrap_or(*open ^ response.clicked());
                    if next != *open {
                        *open = next;
                        expanded = Some(next);
                        ui.request_rebuild();
                    }
                }
                if expanded.unwrap_or(true) {
                    if let Some(scope) = scope {
                        ui.provide(
                            Scope {
                                level: scope.level + 1,
                                ..scope
                            },
                            body,
                        );
                    } else {
                        body(ui);
                    }
                }
            });
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Item {
    Choice,
    Heading(Option<bool>),
}

struct EntrySpec<'a> {
    button: Button<'a>,
    key: Option<Key>,
    owner: Option<crate::NodeId>,
    level: usize,
    item: Item,
    label: &'a str,
}

struct Entry {
    button: ButtonWidget,
    owner: Option<crate::NodeId>,
    level: usize,
    item: Item,
    label: Rc<str>,
    expansion: Option<bool>,
}

impl Widget for Entry {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        // Button's layout uses the same style to place glyphs and hosted children.
        self.button.layout(cx, constraints)
    }

    fn taffy_style(&self) -> taffy::Style {
        self.button.taffy_style()
    }
    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        self.button.paint(cx, scene);
    }

    fn interactive(&self) -> bool {
        self.item != Item::Heading(None) && self.button.interactive()
    }

    fn focusable(&self) -> bool {
        self.owner.is_none() && self.interactive()
    }

    fn accessibility_focus_proxy(&self) -> Option<crate::NodeId> {
        if self.item == Item::Choice && self.interactive() {
            self.owner
        } else {
            None
        }
    }

    fn focus_on_pointer(&self) -> bool {
        self.owner.is_none() && self.interactive()
    }

    fn pointer_cursor(&self) -> Option<crate::CursorStyle> {
        self.interactive().then_some(crate::CursorStyle::Pointer)
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if !self.interactive() {
            return EventResult::IGNORED;
        }
        let result = self.button.on_event(cx, event);
        if let Some(owner) = self.owner
            && self.item == Item::Choice
            && let UiEvent::Pointer(pointer) = event
            && pointer.phase == PointerPhase::Down
            && pointer.button == Some(PointerButton::Primary)
        {
            cx.focus_node(owner);
        }
        result
    }

    fn set_expanded(&mut self, expanded: bool) -> EventResult {
        let Item::Heading(Some(open)) = self.item else {
            return EventResult::IGNORED;
        };
        if expanded == open {
            return EventResult::HANDLED;
        }
        self.expansion = Some(expanded);
        EventResult::REBUILD
    }

    fn accessibility(&self, cx: &AccessCx<'_>, node: &mut SemanticNode) {
        self.button.accessibility(cx, node);
        node.role = SemanticRole::TreeItem;
        node.states.tree_level = Some(self.level);
        if let Item::Heading(expanded) = self.item {
            node.states.expanded = expanded;
        } else {
            node.states.selected = Some(self.button.style.selected);
        }
    }

    crate::impl_widget_any!();
}

impl WidgetSpec for EntrySpec<'_> {
    type Widget = Entry;
    type Response = (Response, Option<bool>, Rc<str>);

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Entry, Self::Response) {
        let (button, response) = self.button.mount();
        let label: Rc<str> = self.label.to_lowercase().into();
        (
            Entry {
                button,
                owner: self.owner,
                level: self.level,
                item: self.item,
                label: label.clone(),
                expansion: None,
            },
            (response, None, label),
        )
    }

    fn update(self, widget: &mut Entry) -> (DirtyFlags, Self::Response) {
        let label_changed = widget.button.label != self.label;
        let (mut dirty, response) = self.button.update(&mut widget.button);
        if label_changed {
            widget.label = self.label.to_lowercase().into();
        }
        if (widget.owner, widget.level, widget.item) != (self.owner, self.level, self.item) {
            widget.owner = self.owner;
            widget.level = self.level;
            widget.item = self.item;
            dirty |= DirtyFlags::ACCESS;
        }
        (
            dirty,
            (response, widget.expansion.take(), widget.label.clone()),
        )
    }
}
