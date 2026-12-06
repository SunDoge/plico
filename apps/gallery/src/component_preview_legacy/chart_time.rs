//! Compare exact and rounded time axes for a day of measurements.
//! @family Charts
use chrono::{TimeDelta, TimeZone, Utc};
use plico::{
    chart::{self, Axes, Curve, Time},
    drawing::{Drawing, Rect},
    prelude::*,
};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let round = cx.state(|| true);
    let reverse = cx.state(|| false);
    row(cx).gap(8.).wrap(true) + |cx| {
        if button(cx).text(if round.get() { "Use exact range" } else { "Round range" }).clicked() {
            round.set(!round.get());
        }
        if button(cx).text("Reverse axis").clicked() {
            reverse.set(!reverse.get());
        }
    };
    let start = Utc.with_ymd_and_hms(2026, 3, 5, 14, 7, 0).unwrap();
    let end = start + TimeDelta::minutes(106);
    let scale = if reverse.get() { Time::new(end, start) } else { Time::new(start, end) };
    let scale = if round.get() { scale.nice(5) } else { scale };
    text!(
        cx,
        "{} – {} UTC",
        scale.from.format("%H:%M"),
        scale.to.format("%H:%M")
    );
    let ticks = scale.ticks(5);
    let samples = [(0, 0.18), (19, 0.48), (42, 0.39), (73, 0.84), (106, 0.68)]
        .map(|(minute, y)| [scale.at(&(start + TimeDelta::minutes(minute))), y]);

    chart::plot(
        cx,
        Axes {
            bottom: &ticks,
            ..Axes::default()
        },
    ).height(144.).configure(|layout| layout.width(percent(100.)).padding_x(24.)).area_with_labels(
        |cx, _, tick| {
            text(cx, &tick.label).font_size(11).no_wrap();
        },
        |area| {
            area.aria_label("Measurements by time").children(|cx| {
                for (i, tick) in ticks.iter().enumerate() {
                    cx.keyed(i, |cx| {
                        chart::rule_x(cx, tick.at, 1.).background(Color::Border).end();
                    });
                }
                if let Some([w, h]) = cx.layout_size() {
                    let mut drawing = Drawing::default();
                    let bounds = Rect::new(0., 0., f64::from(w), f64::from(h));
                    drawing.stroke(chart::line(bounds, &samples, Curve::Linear), Color::Accent, 2.);
                    cx.draw(drawing);
                }
            })
        },
    );
}
