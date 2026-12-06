//! Compare disk usage and battery charge, adjust the rating, and hover over a contributor.
//! @name Indicators
//! @tall

// MyGO examples/gallery/main.go, controls / Indicators (2b2ff53d, MIT).
use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let charge = cx.state(|| 35.);
    let stars = cx.state(|| 4);
    let (mut battery, mut rating_value) = (charge.get(), stars.get());
    column(cx).width_percent(100.).max_width(px(480.)).gap(8.) + |cx| {
        row(cx).gap(12.).align(Align::Center) + |cx| {
            spinner_with(cx, "Syncing", f32::from(cx.theme().metrics.font_size) * 1.25, Color::Muted);
            text(cx, "Syncing…").color(Color::Muted).grow(1.);
            rating_labeled(cx, "Rating", &mut rating_value, 5);
        };
        text(cx, "Disk: 412 of 500 GB").font_size(12).color(Color::Muted);
        meter_with(
            cx,
            "Disk",
            412.,
            0.0..=500.,
            MeterLevels {
                warning: Some(400.),
                critical: Some(475.),
            },
            MeterOptions::default(),
        );
        text!(cx, "Battery: {battery:.0}%").font_size(12).color(Color::Muted);
        row(cx).gap(10.).align(Align::Center) + |cx| {
            column(cx).grow(1.).min_width(0.) + |cx| {
                meter_with(
                    cx,
                    "Battery",
                    battery,
                    0.0..=100.,
                    MeterLevels {
                        warning: Some(20.),
                        critical: Some(10.),
                    },
                    MeterOptions::default(),
                );
            };
            stepper_labeled(cx, "Battery", &mut battery, 0.0..=100., 5.);
        };
        row(cx).gap(8.) + |cx| {
            for name in [
                "Ada Lovelace",
                "Grace Hopper",
                "Alan Turing",
                "Margaret Hamilton",
            ] {
                avatar(cx).key(name).name(name).tooltip(name);
            }
        };
    };
    charge.set(battery);
    stars.set(rating_value);
}
