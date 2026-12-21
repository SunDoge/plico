use crate::{ButtonVariant, Palette, Type::*};
use plico::{CalendarDate, CalendarState, SvgAsset};
pub use plico_tree::widgets::MenuItem;
use plico_tree::{
    prelude::*,
    widgets::{self, mobile},
};
use std::{hash::Hash, time::Duration};

/// An anchored menu with an icon trigger, including keyboard and submenu handling.
pub fn menu<'a, A: Copy + Hash + 'a>(
    label: &'a str,
    asset: &'a SvgAsset,
    open: &'a mut bool,
    items: &'a [MenuItem<'a, A>],
) -> impl Component<Response = Option<A>> + 'a {
    component_view(move |ui| {
        let p = Palette::of(ui);
        widgets::menu(label, open)
            .width(216.)
            .row_height(48.)
            .trigger(button_base(label).circle(44.).clip(true).center())
            .show_with_trigger(ui, items, |ui| {
                crate::ripple(ui);
                icon(asset)
                    .size(24., 24.)
                    .color(p.on_surface_variant)
                    .show(ui);
            })
    })
}

/// Dismiss with the scrim, Back, a swipe, or `close_panel(ui)` in the body.
pub fn drawer<'a>(
    title: &'a str,
    open: &'a mut bool,
    body: impl FnOnce(&mut Ui) + 'a,
) -> impl Component<Response = ()> + 'a {
    component_view(move |ui| {
        let p = Palette::of(ui);
        let width = (ui.viewport_width() - 56.).clamp(1., 360.);
        mobile::drawer(
            ui,
            open,
            title,
            mobile::DrawerOptions { width, end: false },
            |ui| {
                column()
                    .size_full()
                    .background(p.surface_low)
                    .padding(16.)
                    .gap(12.)
                    .show(ui, |ui| {
                        TitleLarge.text(title).color(p.on_surface).show(ui);
                        body(ui);
                    });
            },
        );
    })
}

pub use mobile::close_modal as close_panel;

/// Draggable modal sheet. Detents are fractions of the viewport height.
pub fn bottom_sheet<'a>(
    title: &'a str,
    open: &'a mut bool,
    detents: &'a [f32],
    body: impl FnOnce(&mut Ui) + 'a,
) -> impl Component<Response = ()> + 'a {
    component_view(move |ui| {
        let p = Palette::of(ui);
        mobile::sheet(
            ui,
            open,
            title,
            mobile::SheetOptions {
                look: mobile::Look::Material,
                background: Some(p.surface_low),
                detents,
                ..Default::default()
            },
            |ui| {
                column()
                    .width_full()
                    .padding_x(24.)
                    .gap(16.)
                    .show(ui, |ui| {
                        HeadlineSmall.text(title).color(p.on_surface).show(ui);
                        body(ui);
                    });
            },
        );
    })
}

/// A confirmation dialog. The body may render inputs. Returns true only on confirmation.
pub fn dialog<'a>(
    title: &'a str,
    open: &'a mut bool,
    confirm: &'a str,
    body: impl FnOnce(&mut Ui) + 'a,
) -> impl Component<Response = bool> + 'a {
    component_view(move |ui| {
        let p = Palette::of(ui);
        let width = (ui.viewport_width() - 48.).clamp(1., 560.);
        let response = modal(title, *open)
            .width(width)
            .background(p.surface_high)
            .padding(24.)
            .gap(16.)
            .radius(28.)
            .backdrop_alpha(82)
            .show(ui, |ui| {
                HeadlineSmall.text(title).color(p.on_surface).show(ui);
                body(ui);
                row()
                    .width_full()
                    .justify(Justify::End)
                    .gap(8.)
                    .show(ui, |ui| {
                        let cancel = crate::button("Cancel")
                            .variant(ButtonVariant::Text)
                            .show(ui)
                            .clicked();
                        let accept = crate::button(confirm)
                            .variant(ButtonVariant::Text)
                            .show(ui)
                            .clicked();
                        (cancel, accept)
                    })
                    .inner
            });
        let (cancel, accept) = response.inner.unwrap_or_default();
        let committed = *open && accept;
        if *open && (response.dismissed() || cancel || accept) {
            *open = false;
            ui.request_rebuild();
        }
        committed
    })
}

/// Browsing and selecting days affect a draft until OK is pressed.
pub fn date_picker<'a>(
    title: &'a str,
    open: &'a mut bool,
    date: &'a mut CalendarDate,
) -> impl Component<Response = bool> + 'a {
    component_view(move |ui| {
        let initial = *date;
        ui.local(
            || (false, CalendarState::new(initial)),
            |(was_open, draft), ui| {
                if *open && !*was_open {
                    *draft = CalendarState::new(*date).with_selected(*date);
                }
                let ok = dialog(title, open, "OK", |ui| {
                    column().width_full().align(Align::Center).show(ui, |ui| {
                        let size = ((ui.viewport_width() - 96.) / 7.).clamp(28., 44.);
                        calendar(draft).day_size(size).browse(true).show(ui);
                    });
                })
                .show(ui);
                *was_open = *open;
                if ok
                    && let Some(day) = draft.selected()
                    && day != *date
                {
                    *date = day;
                    ui.request_rebuild();
                    return true;
                }
                false
            },
        )
    })
}

/// Transient feedback. Mount inside a positioned root after the page content.
#[derive(Default)]
pub struct Snackbar {
    pending: Option<(String, Duration)>,
}

impl Snackbar {
    pub fn is_visible(&self, now: Duration) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|(_, deadline)| now < *deadline)
    }

    pub fn post(&mut self, ui: &mut Ui, message: impl Into<String>) {
        self.pending = Some((message.into(), ui.now() + Duration::from_secs(5)));
        ui.request_rebuild();
    }

    /// Reserve one floating slot above the bottom bar. While a message is
    /// visible the FAB is unmounted so it cannot intercept input behind it.
    pub fn show_with_fab(
        &mut self,
        ui: &mut Ui,
        bottom: f32,
        action: Option<&str>,
        fab: impl FnOnce(&mut Ui),
    ) -> bool {
        if !self.is_visible(ui.now()) {
            row().absolute_bottom_right(20., bottom + 16.).show(ui, fab);
        }
        self.show(ui, bottom + 12., action)
    }

    /// Bottom inset leaves room for navigation. Returns true on action.
    pub fn show(&mut self, ui: &mut Ui, bottom: f32, action: Option<&str>) -> bool {
        let Some((message, deadline)) = &self.pending else {
            return false;
        };
        if ui.now() >= *deadline {
            self.pending = None;
            return false;
        }
        ui.request_rebuild_at(*deadline);
        let p = Palette::of(ui);
        let clicked = row()
            .absolute_bottom_right(0., bottom)
            .width_full()
            .padding_x(16.)
            .center()
            .show(ui, |ui| {
                row()
                    .width_full()
                    .max_width(568.)
                    .min_height(48.)
                    .padding_x(16.)
                    .padding_y(4.)
                    .gap(8.)
                    .align(Align::Center)
                    .aria_alert(message.as_str())
                    .background(p.on_surface)
                    .radius(4.)
                    .show(ui, |ui| {
                        BodyMedium
                            .text(message.as_str())
                            .grow(1.)
                            .color(p.surface)
                            .show(ui);
                        if let Some(label) = action {
                            return button_base(label)
                                .height(44.)
                                .center()
                                .show_children(ui, |ui| {
                                    LabelLarge.control_label(label, p.surface).show(ui);
                                })
                                .clicked();
                        }
                        false
                    })
                    .inner
            })
            .inner;
        if clicked {
            self.pending = None;
            ui.request_rebuild();
        }
        clicked
    }
}
