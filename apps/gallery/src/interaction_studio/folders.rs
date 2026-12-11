//! Breadcrumb navigation with retained outgoing rows and a fixed list viewport.
use std::time::Duration;

use plico_tree::{prelude::*, widgets::interaction::interaction_card};

use super::{action, beat, caption};

mod playback;

const PARENTS: &[&str] = &["Clients", "Maison Olive", "Campaigns"];
const SELECTS: &[(&str, &str, u32)] = &[
    ("OLV_H26_0142.jpg", "24.1 MB", 0x9ba178),
    ("OLV_H26_0157.jpg", "22.8 MB", 0xb78f66),
    ("OLV_H26_0203.jpg", "26.3 MB", 0xadb092),
];
const CLIENTS: &[(&str, &str, u32)] = &[
    ("Maison Olive", "9.1 GB", 0xb9b9b3),
    ("Halden Coffee", "14.3 GB", 0xb9b9b3),
    ("Northpoint", "6.8 GB", 0xb9b9b3),
];
const HOLIDAY: &[(&str, &str, u32)] = &[
    ("Final selects", "73.2 MB", 0xb9b9b3),
    ("Retouching", "51.8 MB", 0xb9b9b3),
    ("Moodboard", "17.6 MB", 0xb9b9b3),
];
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
enum Route {
    #[default]
    Selects,
    Holiday,
    Parent(usize),
}

impl Route {
    fn rows(self) -> &'static [(&'static str, &'static str, u32)] {
        match self {
            Self::Holiday => HOLIDAY,
            Self::Parent(0) => CLIENTS,
            _ => SELECTS,
        }
    }

    fn footer(self) -> (&'static str, &'static str) {
        match self {
            Self::Holiday => ("3 folders", "142.6 MB"),
            Self::Parent(0) => ("3 folders", "30.2 GB"),
            _ => ("3 files", "73.2 MB"),
        }
    }
}

#[derive(Default)]
pub(super) struct Folders {
    route: Route,
    open: bool,
}

impl Folders {
    #[component]
    #[rustfmt::skip]
    pub(super) fn show(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        let reduce_motion = ui.display_preferences().reduce_motion;
        let playback = phase.map(|phase| playback::PathFrame::sample(phase, reduce_motion));
        let route = playback.map_or(self.route, |frame| frame.route());
        let opened = self.open;
        let mut next_route = None;
        let animation = Animation::tween(Duration::from_millis(220), Easing::EaseInOut);
        interaction_card(496.).height(311.).padding(22.).show(ui, |ui| {
            column().size_full().position(Position::Relative).gap(10.).justify(Justify::SpaceBetween)
                .show(ui, |ui| {
                    if playback.is_some() {
                        spacer().height(28.).show(ui);
                    } else {
                        row().width_full().height(28.).align(Align::Center).gap(8.).show(ui, |ui| {
                            column().size(22., 22.).radius(6.).background(Color::Foreground)
                                .align(Align::Center).justify(Justify::Center).show(ui, |ui| {
                                    text("F").font_size(12.).weight(700).color(Color::Panel).show(ui);
                                });
                            if action("Fieldwork").height(28.).padding_x(2.).show(ui).clicked() {
                                next_route = Some(Route::Selects);
                            }
                            caption("›").show(ui);
                            let mut open = opened;
                            let title = if let Route::Parent(index) = route { PARENTS[index] } else { "···" };
                            let width = if matches!(route, Route::Parent(_)) { 106. } else { 32. };
                            let choice = anchored_popover("Parent folders", &mut open).trigger(
                                action(title).aria_label("Parent folders").height(26.).width(width)
                                    .padding_x(0.).justify(Justify::Start),
                            ).width(185.).gap(3.).attached_origin().show(ui, |ui| {
                                let mut chosen = None;
                                for (index, name) in PARENTS.iter().enumerate() {
                                    if action(name).key(index).icon(&crate::icons::FOLDER).width_full()
                                        .height(30.).justify(Justify::Start).show(ui).clicked()
                                    {
                                        chosen = Some(index);
                                    }
                                }
                                chosen
                            }).flatten();
                            if phase.is_none() {
                                self.open = open && choice.is_none();
                                if let Some(index) = choice {
                                    next_route = Some(Route::Parent(index));
                                }
                            }
                            if !matches!(route, Route::Parent(_)) {
                                caption("›").show(ui);
                                if route == Route::Selects
                                    && action("Holiday 2026").height(26.).font_size(12.).padding_x(2.).show(ui)
                                        .clicked()
                                {
                                    next_route = Some(Route::Holiday);
                                } else if route == Route::Holiday {
                                    text("Holiday 2026").font_size(15.).weight(650).show(ui);
                                }
                                if route == Route::Selects {
                                    caption("›").show(ui);
                                    text("Final selects").font_size(15.).weight(650).show(ui);
                                }
                            }
                        });
                    }
                    column().width_full().height(180.).position(Position::Relative).clip(true).show(ui, |ui| {
                        for page in [
                            Route::Holiday,
                            Route::Selects,
                            Route::Parent(0),
                            Route::Parent(1),
                            Route::Parent(2),
                        ] {
                            let active = page == route;
                            let opacity = if phase.is_none() && !reduce_motion {
                                let fade = ui.animate_to_keyed(("folder page", page), f32::from(active),
                                    animation);
                                ((fade - 0.5) * 2.).max(0.)
                            } else {
                                f32::from(active)
                            };
                            for (index, &(name, bytes, tint)) in
                                page.rows().iter().enumerate()
                            {
                                let presence = playback.map_or(opacity, |frame| {
                                    frame.row_opacity(page, index)
                                });
                                if presence < 0.005 && !active {
                                    continue;
                                }
                                let (step, tile, gap, radius) = if playback.is_some() {
                                    (58., 38., 17., 9.)
                                } else {
                                    (60., 45., 10., 11.)
                                };
                                row().key((page, index)).absolute(0., index as f32 * step).width_full()
                                    .height(56.).translate(
                                    0.,
                                    if playback.is_none() { 7. * (1. - presence) } else { 0. },
                                ).opacity(presence).blur(if playback.is_some() && presence > 0.005 {
                                    4. * (1. - presence)
                                } else {
                                    0.
                                }).align(Align::Center).gap(gap).show(ui, |ui| {
                                    column().size(tile, tile).radius(radius).align(Align::Center)
                                        .justify(Justify::Center).background(Color::Literal(tint))
                                        .show(ui, |ui| {
                                            if matches!(
                                        page,
                                        Route::Holiday | Route::Parent(0)
                                    ) {
                                                icon(&crate::icons::FOLDER).size(19., 19.)
                                                    .color(Color::Panel).show(ui);
                                            }
                                        });
                                    if playback.is_some()
                                        && index == 0
                                        && matches!(
                                        page,
                                        Route::Holiday | Route::Parent(0)
                                    )
                                    {
                                        spacer().grow(1.).show(ui);
                                    } else if active
                                        && page == Route::Holiday
                                        && index == 0
                                    {
                                        if action(name).height(30.).grow(1.).justify(Justify::Start)
                                            .show(ui).clicked()
                                        {
                                            next_route = Some(Route::Selects);
                                        }
                                    } else {
                                        let label = text(name).font_size(15.).grow(1.).ellipsis(true);
                                        if active {
                                            label.show(ui);
                                        } else {
                                            label.semantic_hidden().show(ui);
                                        }
                                    }
                                    let measure = caption(bytes);
                                    if active {
                                        measure.show(ui);
                                    } else {
                                        measure.semantic_hidden().show(ui);
                                    }
                                });
                            }
                        }
                    });
                    row().width_full().align(Align::Center).show(ui, |ui| {
                        let (label, total) = route.footer();
                        let opacity = playback.map_or(1., |frame| frame.footer_opacity());
                        caption(label).grow(1.).opacity(opacity).show(ui);
                        caption(total).opacity(opacity).show(ui);
                    });
                    if let Some(frame) = playback {
                        playback::overlay(ui, frame);
                    }
                });
        });
        if phase.is_none()
            && let Some(next) = next_route
        {
            self.route = next;
            self.open = false;
            ui.request_rebuild();
        }
    }
}
