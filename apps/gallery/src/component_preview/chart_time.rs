//! Compare exact and rounded time axes for a day of measurements.
//! @family Charts
use chrono::{TimeDelta, TimeZone, Utc};
use plico::chart::Time;
use plico_tree::{
    chart::{Axes, plot},
    prelude::*,
};

use crate::charts::retained::{LinePlot, paint_line};

struct Range {
    rounded: bool,
    reversed: bool,
}

use super::support::charts::chart_column;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || Range {
            rounded: true,
            reversed: false,
        },
        |range, ui| {
            chart_column().show(ui, |ui| {
                row().gap(8.).wrap(true).show(ui, |ui| {
                    let label = if range.rounded {
                        "Use exact range"
                    } else {
                        "Round range"
                    };
                    if button(label).show(ui).clicked() {
                        range.rounded = !range.rounded;
                    }
                    if button("Reverse axis").show(ui).clicked() {
                        range.reversed = !range.reversed;
                    }
                });
                let start = Utc.with_ymd_and_hms(2026, 3, 5, 14, 7, 0).unwrap();
                let end = start + TimeDelta::minutes(106);
                let scale = if range.reversed {
                    Time::new(end, start)
                } else {
                    Time::new(start, end)
                };
                let scale = if range.rounded { scale.nice(5) } else { scale };
                text_fmt(format_args!(
                    "{} – {} UTC",
                    scale.from.format("%H:%M"),
                    scale.to.format("%H:%M")
                ))
                .show(ui);
                let ticks = scale.ticks(5);
                let samples = [(0, 0.18), (19, 0.48), (42, 0.39), (73, 0.84), (106, 0.68)]
                    .map(|(minute, y)| [scale.at(&(start + TimeDelta::minutes(minute))), y]);
                let state = LinePlot {
                    xs: ticks.clone(),
                    ys: Vec::new(),
                    samples: samples.into(),
                    color: Color::Accent,
                };
                plot(Axes {
                    bottom: &ticks,
                    ..Axes::default()
                })
                .height(144.)
                .padding_x(24.)
                .show(ui, |ui, area| {
                    area.group("Measurements by time").show(ui, |ui| {
                        canvas(state, paint_line)
                            .absolute(0., 0.)
                            .size_full()
                            .show(ui);
                    });
                });
            });
        },
    );
}
