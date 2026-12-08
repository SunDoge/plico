//! Component kit and continuous-corner studies on the retained API.

use plico::{BackdropBlur, ScrollEdgeSide};
use plico_tree::prelude::*;

use super::ComponentKit;

impl ComponentKit {
    #[rustfmt::skip]
    #[plico_tree::component]
    pub(crate) fn show_retained(&mut self, ui: &mut Ui<'_>) {
        text("Component kit").font_size(28.).weight(700).show(ui);
        text("Feedback, navigation and loading states, built from reusable components.").color(Color::Muted).show(ui);
        tabs(&mut self.section, &["Surfaces & feedback", "Corners"]).show(ui);
        if self.section == 1 {
            corners(ui, &mut self.smoothing);
            return;
        }
        scroll().width_full().height(0.).min_height(0.).grow(1.).show(ui, |ui| {
            column().width_full().padding_right(24.).gap(16.).show(ui, |ui| {
                row().gap(12.).align(Align::Center).show(ui, |ui| {
                    if button("Reset examples").ghost().show(ui).clicked() {
                        *self = Self::default();
                        ui.request_rebuild();
                    }
                    switch("Animate placeholders", &mut self.animated).show(ui);
                });
                row().width_full().gap(16.).wrap(true).align(Align::Start).show(ui, |ui| {
                    column().width(0.).grow(1.).min_width(320.).gap(16.).show(ui, |ui| self.feedback(ui));
                    column().width(0.).grow(1.).min_width(320.).gap(16.).show(
                        ui,
                        |ui| {
                            panel(Some("Empty state"), None, |ui| {
                                if self.cleared {
                                    text("Filters cleared").color(Color::Success).show(ui);
                                } else if empty_state("No matching items",
                                    "Change the search or clear the current filters.",
                                    Some("Clear filters")).show(ui)
                                {
                                    self.cleared = true;
                                    ui.request_rebuild();
                                }
                            }).show(ui);
                            scroll_example(ui);
                        },
                    );
                });
            });
        });
    }

    #[rustfmt::skip]
    #[plico_tree::component]
    fn feedback(&mut self, ui: &mut Ui<'_>) {
        panel(
            Some("Feedback"),
            Some("State and recovery actions stay with the application."),
            |ui| {
                alert(ui, Tone::Info, "Ready to work", "Vector icons and semantic tones follow the active theme.");
                if notification(ui, "Your changes were saved.", &mut self.notice, Tone::Success) {
                    ui.request_rebuild();
                }
                row().gap(8.).align(Align::Center).show(ui, |ui| {
                    badge("Synced", Tone::Success).show(ui);
                    if chip("Pinned", self.pinned).show(ui) {
                        self.pinned = !self.pinned;
                        ui.request_rebuild();
                    }
                    if self.tag && tag("Rust").removable().show(ui) {
                        self.tag = false;
                        ui.request_rebuild();
                    }
                });
                skeleton(ui, 180., 16., self.animated);
            },
        ).show(ui);
        panel(
            Some("Pagination"),
            Some("At most five numeric pages, even with a billion pages."),
            |ui| {
                if pagination(ui, &mut self.page, 1_000_000_000) {
                    ui.request_rebuild();
                }
                text_fmt(format_args!("Page {} of 1,000,000,000", self.page)).color(Color::Muted).show(ui);
            },
        ).show(ui);
    }
}

#[rustfmt::skip]
fn scroll_example(ui: &mut Ui<'_>) {
    column().position(Position::Relative).width_full().height(260.).clip(true).radius(18.).background(Color::Panel)
        .show(ui, |ui| {
            scroll().size_full().show(ui, |ui| {
                column().width_full().padding(12.).padding_top(64.).gap(8.).show(ui, |ui| {
                    for item in 0..12 {
                        column().key(item).width_full().height(48.).padding(12.).radius(10.)
                            .background(Color::Literal(if item % 2 == 0 { 0xc4def0 } else { 0xf3d9bd }))
                            .show(ui, |ui| {
                                text_fmt(format_args!("Scroll item {}", item + 1)).color(Color::Literal(0x243443))
                                    .show(ui);
                            });
                    }
                });
            });
            scroll_edge(
                ScrollEdgeSide::Top,
                BackdropBlur {
                    radius: 8.,
                    tint: Color::Panel,
                    tint_opacity: 0.8,
                },
            ).absolute(0., 0.).width_full().height(80.).show(ui).expect("valid scroll edge shader");
            row().absolute(16., 16.).show(ui, |ui| {
                text("Progressive scroll edge").font_size(18.).weight(650).show(ui);
            });
        });
}

#[rustfmt::skip]
#[plico_tree::component]
fn corners(ui: &mut Ui<'_>, smoothing: &mut f64) {
    scroll().width_full().height(0.).min_height(0.).grow(1.).show(ui, |ui| {
        column().width_full().padding_right(24.).show(ui, |ui| {
            panel(
                Some("Continuous corners"),
                Some("The same radius, with a gentler transition into straight edges."),
                |ui| {
                    slider("Corner smoothing", smoothing, 0.0..=1.0).width(260.).show(ui);
                    text_fmt(format_args!("Smoothing: {:.2}", *smoothing)).color(Color::Muted).show(ui);
                    for example in ["Filled surface", "Border outline", "Clipped artwork"] {
                        ui.keyed(example, |ui| {
                            text(example).weight(650).show(ui);
                            row().width_full().gap(24.).wrap(true).show(ui, |ui| {
                                for (name, amount) in
                                    [("Circular", 0.), ("Continuous", *smoothing as f32)]
                                {
                                    column().key(name).gap(10.).shrink(0.).show(ui, |ui| {
                                        corner_sample(ui, example, amount);
                                        text_fmt(format_args!("{name} · radius 28")).color(Color::Muted).show(ui);
                                    });
                                }
                            });
                        });
                    }
                },
            ).show(ui);
        });
    });
}

#[rustfmt::skip]
fn corner_sample(ui: &mut Ui<'_>, example: &str, smoothing: f32) {
    let surface = column().position(Position::Relative).size(300., 160.).radius(28.).corner_smoothing(smoothing);
    let surface = match example {
        "Filled surface" => surface.background(Color::Accent),
        "Border outline" => surface.border(2., Color::Accent),
        _ => surface.clip(true).background(Color::Literal(0xc4def0)),
    };
    surface.show(ui, |ui| {
        if example == "Clipped artwork" {
            box_().absolute(-30., -60.).size(200., 200.).radius(100.).background(Color::Literal(0xf3b693)).show(ui);
            box_().absolute(130., 40.).size(220., 220.).radius(110.).background(Color::Literal(0x74b9d9)).show(ui);
        }
    });
}
