//! Compare disk usage and battery charge, adjust the rating, and hover over a contributor.
//! @name Indicators
//! @tall

// MyGO examples/gallery/main.go, controls / Indicators (2b2ff53d, MIT).
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (35., 4),
        |(battery, stars), ui| {
            column().width_full().max_width(480.).gap(8.).show(ui, |ui| {
                row().gap(12.).align(Align::Center).show(ui, |ui| {
                    let size = f32::from(ui.theme().metrics.font_size) * 1.25;
                    spinner_with(ui, "Syncing", size, Color::Muted);
                    text("Syncing…").color(Color::Muted).grow(1.).show(ui);
                    rating(ui, "Rating", stars, 5);
                });
                text("Disk: 412 of 500 GB").font_size(12.).color(Color::Muted).show(ui);
                meter_with(
                    ui,
                    "Disk",
                    412.,
                    0. ..=500.,
                    MeterLevels {
                        warning: Some(400.),
                        critical: Some(475.),
                    },
                    MeterOptions::default(),
                );
                fmt!("Battery: {battery:.0}%").font_size(12.).color(Color::Muted).show(ui);
                row().gap(10.).align(Align::Center).show(ui, |ui| {
                    column().grow(1.).min_width(0.).show(ui, |ui| {
                        meter_with(
                            ui,
                            "Battery",
                            *battery,
                            0. ..=100.,
                            MeterLevels {
                                warning: Some(20.),
                                critical: Some(10.),
                            },
                            MeterOptions::default(),
                        );
                    });
                    stepper(ui, "Battery", battery, 0. ..=100., 5.);
                });
                row().gap(8.).show(ui, |ui| {
                    for name in [
                        "Ada Lovelace",
                        "Grace Hopper",
                        "Alan Turing",
                        "Margaret Hamilton",
                    ] {
                        avatar(name).key(name).tooltip(name).show(ui);
                    }
                });
            });
        },
    );
}
