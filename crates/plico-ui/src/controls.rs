use plico_tree::{
    prelude::*,
    widgets::{Button, Flex},
};
use std::borrow::Cow;

use crate::{ControlSize, SidebarSize, TextRole};

// Geometry follows MyGO 492277acc, ui/sidebar.go and ui/toolbar.go.
// The row pitch is public so virtualized and animated sections can reserve it.
pub const CONTROL_RADIUS: f32 = 6.;
pub const GROUP_RADIUS: f32 = 10.;
pub const ROW_GAP: f32 = 2.;
pub const SIDEBAR_HEIGHT: f32 = SidebarSize::Medium.row_height();
pub const SIDEBAR_ICON: f32 = SidebarSize::Medium.icon();

/// A tool with custom content. Call `.show_children` to supply the icon or label.
pub fn toolbar_button<'a>(name: impl Into<Cow<'a, str>>, size: ControlSize) -> Button<'a> {
    let h = size.height();
    button_base(name)
        .height(h)
        .min_height(h)
        .max_height(h)
        .padding_x(10.)
        .gap(4.)
        .shrink(0.)
        .center()
        .radius(size.radius())
        .border(0., Color::Border)
        .hover_background(Color::ControlHover)
}

pub fn icon_button<'a>(name: impl Into<Cow<'a, str>>, size: ControlSize) -> Button<'a> {
    let h = size.height();
    toolbar_button(name, size)
        .width(h)
        .min_width(h)
        .max_width(h)
        .padding(0.)
}

/// State comes from the owning pane. Moving focus preserves the selection
/// while changing the foreground and background as a pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionState {
    Idle,
    Inactive,
    Active,
}

impl SelectionState {
    pub fn new(selected: bool, focused: bool) -> Self {
        match (selected, focused) {
            (false, _) => Self::Idle,
            (true, false) => Self::Inactive,
            (true, true) => Self::Active,
        }
    }
    pub fn fill(self) -> Color {
        match self {
            Self::Idle => Color::Rgba(0),
            Self::Inactive => Color::Selection,
            Self::Active => Color::Accent,
        }
    }
    pub fn foreground(self, normal: Color) -> Color {
        if self == Self::Active {
            Color::OnAccent
        } else {
            normal
        }
    }
}

pub fn list_item<'a>(label: impl Into<Cow<'a, str>>, state: SelectionState) -> Button<'a> {
    button(label)
        .width_full()
        .align(Align::Center)
        .justify(Justify::Start)
        .selected(state != SelectionState::Idle)
        .focus_ring_offset(-2.)
        .gap(10.)
        .padding_x(10.)
        .padding_y(6.)
        .radius(CONTROL_RADIUS)
        .border(0., Color::Border)
        .background(state.fill())
        .hover_background(if state == SelectionState::Idle {
            Color::ControlHover
        } else {
            state.fill()
        })
        .text_color(state.foreground(Color::Foreground))
}

pub fn sidebar_item<'a>(
    label: impl Into<Cow<'a, str>>,
    state: SelectionState,
    depth: usize,
) -> Button<'a> {
    SidebarSize::Medium.item(label, state, depth)
}

impl SidebarSize {
    pub fn item<'a>(
        self,
        label: impl Into<Cow<'a, str>>,
        state: SelectionState,
        depth: usize,
    ) -> Button<'a> {
        list_item(label, state)
            .height(self.row_height())
            .min_height(self.row_height())
            .max_height(self.row_height())
            .padding_y(0.)
            .padding_left(8. + depth as f32 * 14.)
            .padding_right(8.)
            .gap(8.)
    }

    pub fn header<'a>(self, label: impl Into<Cow<'a, str>>) -> Button<'a> {
        button_base(label)
            .width_full()
            .height(self.header_height())
            .shrink(0.)
            .padding_x(8.)
            .padding_y(0.)
            .gap(6.)
            .radius(CONTROL_RADIUS)
            .align(Align::Center)
            .justify(Justify::Start)
            .border(0., Color::Border)
            .hover_background(Color::ControlHover)
    }
}

pub fn sidebar_header<'a>(label: impl Into<Cow<'a, str>>) -> Button<'a> {
    SidebarSize::Medium.header(label)
}

/// A raised section on a window background.
pub fn group() -> Flex {
    column()
        .width_full()
        .shrink(0.)
        .radius(GROUP_RADIUS)
        .border(1., Color::Border)
        .background(Color::Panel)
}

/// Inset section on a panel. Its children can be rows or multiline fields.
pub fn settings_group() -> Flex {
    group().background(Color::Control).padding(14.).gap(10.)
}

/// Wrap long localized choices instead of clipping the last action.
pub fn settings_row() -> Flex {
    row().width_full().wrap(true).align(Align::Center).gap(6.)
}

/// A localized preference with caller-owned state. Stable values identify
/// options across language changes. Values must be unique within this row.
pub fn choice_row<'a, T: Copy + Eq + std::hash::Hash + 'a>(
    label: &'a str,
    selected: &'a mut T,
    options: &'a [(&'a str, T)],
) -> impl Component<Response = bool> + 'a {
    component_view(move |ui| {
        let mut changed = false;
        settings_row().show(ui, |ui| {
            TextRole::Label.text(label).show(ui);
            spacer().show(ui);
            let size = ControlSize::Regular;
            row()
                .wrap(true)
                .min_width(0.)
                .radius(size.radius())
                .padding(2.)
                .background(Color::Selection)
                .show(ui, |ui| {
                    let current = *selected;
                    for &(name, value) in options {
                        let active = current == value;
                        let face = if active { Color::Panel } else { Color::Rgba(0) };
                        let clicked = ui.keyed(value, |ui| {
                            button_base(name)
                                .selected(active)
                                .height(size.height() - 4.)
                                .radius(size.radius() - 2.)
                                .padding_x(10.)
                                .padding_y(0.)
                                .background(face)
                                .hover_background(if active { face } else { Color::ControlHover })
                                .center()
                                .show_children(ui, |ui| {
                                    TextRole::Callout.text(name).semantic_hidden().show(ui);
                                })
                                .clicked()
                        });
                        if clicked && !active {
                            *selected = value;
                            changed = true;
                            ui.request_rebuild();
                        }
                    }
                });
        });
        changed
    })
}
