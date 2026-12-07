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

use super::{Button, button_base, icon, row, text};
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

/// Navigate back in router history, or open a context menu of earlier entries.
#[track_caller]
pub fn back_button<R: Copy + Eq>(
    ui: &mut Ui<'_>,
    router: &mut plico::Router<R>,
) -> crate::Response {
    history_button(ui, router, false)
}

/// Navigate forward in router history, or open a context menu of later entries.
#[track_caller]
pub fn forward_button<R: Copy + Eq>(
    ui: &mut Ui<'_>,
    router: &mut plico::Router<R>,
) -> crate::Response {
    history_button(ui, router, true)
}

#[track_caller]
fn history_button<R: Copy + Eq>(
    ui: &mut Ui<'_>,
    router: &mut plico::Router<R>,
    forward: bool,
) -> crate::Response {
    let metrics = ui.theme().metrics;
    let direction = ui.env::<Direction>().copied().unwrap_or(Direction::Ltr);
    let rtl = direction == Direction::Rtl;
    let (label, enabled) = if forward {
        ("Forward", router.can_forward())
    } else {
        ("Back", router.can_back())
    };
    let size = f32::from(metrics.space(4));
    let chevron = if forward != rtl {
        &icons::CHEVRON_RIGHT
    } else {
        &icons::CHEVRON_LEFT
    };
    let response = button_base(label)
        .aria_label(label)
        .disabled(!enabled)
        .padding_x(f32::from(metrics.space(2)))
        .padding_y(f32::from(metrics.spacing) * 1.5)
        .radius(f32::from(metrics.radius))
        .background(Color::Control)
        .hover_background(Color::ControlHover)
        .pressed_background(Color::ControlPressed)
        .border(1., Color::Border)
        .show_children(ui, |ui| {
            icon(chevron)
                .size(size, size)
                .color(if enabled {
                    Color::Foreground
                } else {
                    Color::Muted
                })
                .show(ui);
        });
    if response.response.clicked() {
        if forward {
            router.forward();
        } else {
            router.back();
        }
        ui.request_rebuild();
    }
    response.response
}

/// Render selectable navigation buttons for all routes registered in `router`.
#[track_caller]
pub fn nav_menu<R: plico::Route + Copy + Eq>(ui: &mut Ui<'_>, router: &mut plico::Router<R>) {
    let locale = ui.env::<Rc<dyn Localizer>>().cloned();
    let current = router.current();
    let mut next = current;
    for &route in router.targets() {
        let label = locale
            .as_deref()
            .unwrap_or_else(|| plico::english())
            .text(route.id(), route.label())
            .into_owned();
        let selected = current == route;
        let response = navigation_entry(label.as_str(), selected)
            .key(route.id())
            .width(Length::Auto)
            .show_children(ui, |ui| {
                if let Some(glyph) = route.icon() {
                    icon(glyph)
                        .size(16., 16.)
                        .color(if selected {
                            Color::Foreground
                        } else {
                            Color::Muted
                        })
                        .show(ui);
                }
                text(label.as_str())
                    .weight(if selected { 600 } else { 400 })
                    .semantic_hidden()
                    .show(ui);
            });
        if response.clicked() {
            next = route;
        }
    }
    if next != current {
        router.go(next);
        ui.request_rebuild();
    }
}
