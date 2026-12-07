//! Source-list and path navigation following MyGO ui/sidebar.go and ui/feedback.go
//! at e577a4d7 (MIT, third_party/mygo-LICENSE).

mod sidebar;
pub use sidebar::{
    Sidebar, SidebarChoice, SidebarEntry, SidebarSection, sidebar, sidebar_choice, sidebar_entry,
    sidebar_section,
};

use plico::{Direction, Localizer, icons};
use plico_renderer::SemanticRole;
use std::{borrow::Cow, rc::Rc};

use super::{Button, Flex, button_base, icon, row, text};
use crate::{Align, Color, Length, Ui};

#[must_use = "call .show(ui) to render"]
pub struct Breadcrumbs<'a> {
    items: &'a [&'a str],
    label: Option<Cow<'a, str>>,
}

pub fn breadcrumbs<'a>(items: &'a [&'a str]) -> Breadcrumbs<'a> {
    Breadcrumbs { items, label: None }
}

impl<'a> Breadcrumbs<'a> {
    pub fn aria_label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Returns the ancestor the user activated, including repeated activations.
    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) -> Option<usize> {
        let direction = ui.env::<Direction>().copied().unwrap_or(Direction::Ltr);
        let locale = ui.env::<Rc<dyn Localizer>>().cloned();
        let label = self.label.unwrap_or_else(|| {
            let locale = locale.as_deref().unwrap_or_else(|| plico::english());
            locale
                .text("breadcrumbs", "Breadcrumbs")
                .into_owned()
                .into()
        });
        let metrics = ui.theme().metrics;
        let half = f32::from(metrics.spacing) * 0.5;
        let chevron = if direction == Direction::Rtl {
            &icons::CHEVRON_LEFT
        } else {
            &icons::CHEVRON_RIGHT
        };
        row()
            .max_width(Length::Percent(100.))
            .min_width(0.)
            .gap(half)
            .align(Align::Center)
            .direction(direction)
            .named_semantics(SemanticRole::Navigation, label.into_owned())
            .show(ui, |ui| {
                let mut choice = None;
                for (index, &item) in self.items.iter().enumerate() {
                    if index > 0 {
                        row()
                            .key(("separator", index))
                            .size(half * 6., half * 6.)
                            .shrink(0.)
                            .align(Align::Center)
                            .show(ui, |ui| {
                                icon(chevron)
                                    .size(half * 6., half * 6.)
                                    .color(Color::Muted)
                                    .show(ui);
                            });
                    }
                    if index + 1 == self.items.len() {
                        row()
                            .key(index)
                            .min_width(half * 12.)
                            .padding_x(half * 3.)
                            .padding_y(half)
                            .shrink(0.5)
                            .show(ui, |ui| {
                                text(item)
                                    .weight(500)
                                    .ellipsis(true)
                                    .current_page()
                                    .show(ui);
                            });
                    } else {
                        let response = button_base(item)
                            .key(index)
                            .choice(SemanticRole::Link, false)
                            .padding_x(half * 3.)
                            .padding_y(half)
                            .radius(f32::from(metrics.radius))
                            .min_width(half * 12.)
                            .shrink(1.)
                            .hover_background(Color::ControlHover)
                            .show_children(ui, |ui| {
                                text(item)
                                    .color(Color::Muted)
                                    .ellipsis(true)
                                    .semantic_hidden()
                                    .show(ui);
                            });
                        if response.clicked() {
                            choice = Some(index);
                        }
                    }
                }
                choice
            })
            .inner
    }
}

/// Base face for a navigation item. Add its label, icon and optional badge as children.
pub fn navigation_entry<'a>(label: impl Into<Cow<'a, str>>, selected: bool) -> Button<'a> {
    let item = button_base(label)
        .width_full()
        .min_width(0.)
        .shrink(0.)
        .selected(selected)
        .padding_x(8.)
        .padding_y(6.)
        .gap(8.)
        .radius(8.)
        .align(Align::Center);
    if selected {
        item.background(Color::ControlPressed)
            .hover_background(Color::ControlPressed)
    } else {
        item.hover_background(Color::ControlHover)
            .pressed_background(Color::ControlPressed)
    }
}

/// A wrapping toolbar for local actions. Use a growing spacer to align the trailing group.
pub fn toolbar() -> Flex {
    row()
        .width_full()
        .padding_x(8.)
        .padding_y(6.)
        .gap(8.)
        .radius(8.)
        .background(Color::Panel)
        .border(1., Color::Border)
        .align(Align::Center)
        .wrap(true)
        .named_semantics(SemanticRole::Toolbar, "Toolbar")
}
