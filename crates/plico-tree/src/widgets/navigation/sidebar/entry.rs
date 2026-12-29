//! Source-list rows and disclosures, composed from ordinary buttons and labels.

use crate::widget::prelude::*;
use std::rc::Rc;

use plico::SvgAsset;

use super::{Choice, Scope, sidebar_widget};
use crate::widgets::{
    BoundIcon, Button, ButtonWidget, branch_disclosure::Branch, button_base, column, text,
};

#[must_use = "call .show(ui) to render"]
#[derive(plico::Defaults)]
#[required(label, selected)]
pub struct SidebarEntry<'a> {
    label: Cow<'a, str>,
    selected: bool,
    disabled: bool,
    key: Option<Key>,
    icon: Option<BoundIcon>,
    #[initial(1.)]
    label_opacity: f32,
}

pub fn sidebar_entry<'a>(label: impl Into<Cow<'a, str>>, selected: bool) -> SidebarEntry<'a> {
    SidebarEntry::with_defaults(label.into(), selected)
}

impl<'a> SidebarEntry<'a> {
    plico::builder_setters! {
        key(key: impl Hash) => key = Some(Key::of(key));
        icon(icon: &'a SvgAsset) => icon = Some(BoundIcon::new(icon));
        /// Fade the visual label while retaining the item's accessible name.
        label_opacity(opacity: f32) => label_opacity = opacity.clamp(0., 1.);
        disabled(disabled: bool);
    }

    pub fn show(self, ui: &mut Ui<'_>) -> Response {
        self.show_with(ui, |_| {})
    }

    /// Add trailing content, such as an unread-count badge.
    #[rustfmt::skip]
    pub fn show_with(self, ui: &mut Ui<'_>, trailing: impl FnOnce(&mut Ui<'_>)) -> Response {
        let scope = ui.env::<Scope>().copied();
        let direction = ui.direction();
        let owner = scope.map(|scope| scope.owner);
        let focused = owner.is_some_and(|owner| ui.is_focused(owner)) && ui.tree.window_focused;
        let active = self.selected && focused;
        let metrics = ui.theme().metrics;
        let spacing = f32::from(metrics.spacing);
        let radius = f32::from(metrics.radius);
        let color = if active { Color::OnAccent } else { Color::Foreground };
        let selected_face = if active { Color::Accent } else { Color::Selection };
        let button = button_base(self.label.as_ref()).width_full().min_width(0.).shrink(0.).padding_x(spacing * 2.)
            .min_height(f32::from(metrics.collection_row_height)).padding_y(0.).gap(spacing * 2.).radius(radius)
            .align(Align::Center).direction(direction).disabled(self.disabled).selected(self.selected)
            .hover_background(if self.selected { selected_face } else { Color::ControlHover })
            .when(self.selected, |button| button.background(selected_face));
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
                if let Some(icon) = self.icon {
                    let color = if active { Color::OnAccent } else { Color::Accent };
                    icon.show(ui, 16., color);
                }
                text(self.label.as_ref()).ellipsis(true).grow(1.).color(color).opacity(self.label_opacity)
                    .semantic_hidden().show(ui);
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

leaf_component!(SidebarEntry<'_> => Response);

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
    plico::builder_setters! { via entry {
        icon(icon: &'a SvgAsset);
        disabled(disabled: bool);
    } }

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

leaf_component!(SidebarChoice<'_> => bool);

#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct SidebarSection<'a> {
    title: Cow<'a, str>,
    branch: Option<Branch<'a>>,
}

pub fn sidebar_section<'a>(title: impl Into<Cow<'a, str>>) -> SidebarSection<'a> {
    SidebarSection {
        title: title.into(),
        branch: None,
    }
}

impl<'a> SidebarSection<'a> {
    pub fn disclosure(mut self, open: &'a mut bool) -> Self {
        self.branch = Some(Branch::new(open));
        self
    }

    #[rustfmt::skip]
    pub fn show(self, ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>)) {
        let scope = ui.env::<Scope>().copied();
        let direction = ui.direction();
        let metrics = ui.theme().metrics;
        let spacing = f32::from(metrics.spacing);
        let mut expanded = self.branch.as_ref().map(|branch| *branch.open);
        let margin = if ui.has_declared_sibling() { spacing * 3. } else { 0. };
        column().margin_top(margin).width_full().shrink(0.).group(self.title.as_ref()).show(ui, |ui| {
            let button = button_base(self.title.as_ref()).width_full().min_width(0.).align(Align::Center)
                .direction(direction).padding_x(spacing * 2.).min_height(18.).padding_y(0.)
                .radius(f32::from(metrics.radius)).when(scope.is_some(), |button| button.keep_focus());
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
                    text(self.title.as_ref()).grow(1.).ellipsis(true).font_size(f32::from(metrics.label_size))
                        .weight(600).color(Color::Muted).semantic_hidden().show(ui);
                    if let Some(branch) = &self.branch {
                        branch.icon(direction).show(ui, spacing * 4., Color::Muted);
                    }
                },
            );
            if let Some(Branch { open, .. }) = self.branch {
                let next = request.unwrap_or(*open ^ response.clicked());
                if ui.set_if_changed(open, next) {
                    expanded = Some(next);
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
    owner: Option<NodeId>,
    level: usize,
    item: Item,
    label: &'a str,
}

struct Entry {
    button: ButtonWidget,
    owner: Option<NodeId>,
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

    crate::widget::delegate_widget!(button: taffy_style, paint);

    fn interactive(&self) -> bool {
        self.item != Item::Heading(None) && self.button.interactive()
    }

    fn focusable(&self) -> bool {
        self.owner.is_none() && self.interactive()
    }

    fn accessibility_focus_proxy(&self) -> Option<NodeId> {
        if self.item == Item::Choice && self.interactive() {
            self.owner
        } else {
            None
        }
    }

    fn focus_on_pointer(&self) -> bool {
        self.owner.is_none() && self.interactive()
    }

    fn pointer_cursor(&self) -> Option<CursorStyle> {
        self.interactive().then_some(CursorStyle::Pointer)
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
}

impl WidgetSpec for EntrySpec<'_> {
    crate::widget::keyed_spec!(Entry => (Response, Option<bool>, Rc<str>));

    fn mount(self) -> (Entry, Self::Response) {
        let (button, response) = self.button.mount();
        let label: Rc<str> = self.label.into();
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
            widget.label = self.label.into();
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
