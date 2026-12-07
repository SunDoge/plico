use std::time::Duration;

use plico::{
    Easing,
    chart::{self, Band, Curve, Linear},
    drawing::{Drawing, Point},
};
use plico_motion::Animated;
use plico_tree::{
    chart::{Axes, Inspection, anchor, grid_lines, inspect, plot, point, rect},
    prelude::*,
};

use super::{COLORS, LinePlot, frame_bounds, noise, paint_line};
use crate::charts::{MONTHS, PLATFORMS, SHARES, sample};

pub(crate) struct Sales {
    sales: [f64; 12],
    month: Option<usize>,
    shuffle: u64,
    bars: [Option<Animated>; 12],
}

impl Default for Sales {
    fn default() -> Self {
        Self {
            sales: std::array::from_fn(|i| {
                40. + 50. * (i as f64 / 3.5).sin() + 20. * noise(i as u64)
            }),
            month: None,
            shuffle: 0,
            bars: Default::default(),
        }
    }
}

pub(crate) fn sales(ui: &mut Ui<'_>, state: &mut Sales) {
    row().gap(8.).align(Align::Center).show(ui, |ui| {
        let caption = state.month.map_or_else(
            || "Click a bar to choose its month.".to_owned(),
            |i| format!("{}: ${:.1}k", MONTHS[i], state.sales[i]),
        );
        text(caption).grow(1.).color(Color::Muted).show(ui);
        if button("Shuffle").show(ui).clicked() {
            state.shuffle += 1;
            state.sales =
                std::array::from_fn(|i| 10. + 110. * noise(state.shuffle * 12 + i as u64));
            ui.request_rebuild();
        }
    });
    let x = Band::new(MONTHS).padding(0.3, 0.1);
    let y = Linear::new(0., chart::extent(&state.sales).1).nice(4);
    let yt = y.ticks_with(4, |value| {
        if value == 0. {
            "$0".into()
        } else {
            format!("${value:.0}k")
        }
    });
    let xt: Vec<_> = x.ticks().into_iter().step_by(2).collect();
    plot(Axes {
        left: &yt,
        bottom: &xt,
        ..Axes::default()
    })
    .show(ui, |ui, area| {
        area.group("Sales by month").show(ui, |ui| {
            let line = LinePlot {
                xs: Vec::new(),
                ys: yt.clone(),
                samples: Vec::new(),
                color: Color::Accent,
            };
            canvas(line, paint_line)
                .absolute(0., 0.)
                .size_full()
                .show(ui);
            for (i, (&value, &month)) in state.sales.iter().zip(MONTHS).enumerate() {
                let top = animate_bar(ui, &mut state.bars[i], y.at(value));
                let span = chart::Span {
                    lo: y.at(0.),
                    hi: top,
                };
                if let Some(bar) = rect(x.band(i), span) {
                    let alpha = if state.month.is_none_or(|m| m == i) {
                        1.
                    } else {
                        0.35
                    };
                    bar.key((i, "bar")).show(ui, |ui| {
                        if button_base(month)
                            .size_full()
                            .padding(0.)
                            .radius(3.)
                            .background(Color::Accent)
                            .opacity(alpha)
                            .tooltip(format!("{month}: ${value:.1}k"))
                            .show_children(ui, |_| {})
                            .clicked()
                        {
                            state.month = (state.month != Some(i)).then_some(i);
                            ui.request_rebuild();
                        }
                    });
                }
                if state.month == Some(i)
                    && let Some(tag) = anchor(x.at(i), top)
                {
                    tag.key((i, "label")).margin_bottom(4.).show(ui, |ui| {
                        text_fmt(format_args!("{value:.0}"))
                            .font_size(11.)
                            .weight(650)
                            .show(ui);
                    });
                }
            }
        });
    });
}

fn animate_bar(ui: &mut Ui<'_>, motion: &mut Option<Animated>, target: f32) -> f32 {
    let now = ui.now();
    let motion = motion.get_or_insert_with(|| Animated::new(f64::from(target)));
    motion.set_reduced(ui.display_preferences().reduce_motion);
    motion.retarget(
        now,
        f64::from(target),
        Duration::from_millis(350),
        Easing::EaseInOut,
    );
    if motion.active(now) {
        ui.request_animation_frame();
    }
    motion.value(now) as f32
}

#[derive(PartialEq)]
struct Live {
    ticks: Vec<chart::Tick>,
    xs: [f32; 61],
    ys: [f32; 61],
}

fn paint_live(state: &Live, frame: CanvasFrame, drawing: &mut Drawing) -> bool {
    let bounds = frame_bounds(frame);
    grid_lines(drawing, bounds, &[], &state.ticks, Color::Border);
    drawing.fill_with_opacity(
        chart::area(bounds, &state.xs, None, &state.ys, Curve::Monotone),
        Color::Accent,
        0.12,
    );
    let samples: [[f32; 2]; 61] = std::array::from_fn(|i| [state.xs[i], state.ys[i]]);
    drawing.stroke(
        chart::line(bounds, &samples, Curve::Monotone),
        Color::Accent,
        2.,
    );
    false
}

pub(crate) fn live(ui: &mut Ui<'_>, selected: &mut Option<usize>) {
    let now = ui.now().as_secs();
    let x = Linear::new(-60., 0.);
    let y = Linear::new(0., 1.);
    let xt = x.ticks_with(4, |v| format!("{v:.0}s"));
    let yt = y.ticks_with(4, |v| format!("{:.0}%", 100. * v));
    let xs = std::array::from_fn(|i| x.at(i as f64 - 60.));
    let ys = std::array::from_fn(|i| y.at(sample(now as f64 + i as f64 - 60.)));
    let describe = |i: usize| format!("{} s ago · {:.0}%", 60 - i, 100. * ys[i]);
    let value = selected.map(describe);
    text(
        value
            .as_deref()
            .unwrap_or("Point at the line or use the arrow keys."),
    )
    .color(Color::Muted)
    .show(ui);
    plot(Axes {
        left: &yt,
        bottom: &xt,
        ..Axes::default()
    })
    .show(ui, |ui, area| {
        inspect(ui, area.group("Live samples"), true, value, |ui, event| {
            if let Some(event) = event {
                let next = match event {
                    Inspection::Point([x, _]) => chart::nearest(&xs, x),
                    Inspection::Leave | Inspection::Clear => None,
                    Inspection::Previous => Some(selected.map_or(60, |i| i.saturating_sub(1))),
                    Inspection::Next => Some(selected.map_or(0, |i| (i + 1).min(60))),
                    Inspection::First => Some(0),
                    Inspection::Last => Some(60),
                };
                if next != *selected {
                    *selected = next;
                    ui.request_rebuild();
                }
            }
            canvas(
                Live {
                    ticks: yt.clone(),
                    xs,
                    ys,
                },
                paint_live,
            )
            .absolute(0., 0.)
            .size_full()
            .show(ui);
            if let Some(i) = *selected {
                box_()
                    .absolute(Length::Percent(xs[i] * 100.), 0.)
                    .width(1.)
                    .height_full()
                    .background(Color::Muted)
                    .show(ui);
                if let Some(mark) = point(xs[i], ys[i], 10., 10.) {
                    mark.radius(5.)
                        .background(Color::Accent)
                        .border(2., Color::Surface)
                        .show(ui, |_| {});
                }
            }
        });
    });
    ui.request_rebuild_at(Duration::from_secs(now.saturating_add(1)));
}

fn paint_donut(hover: &Option<usize>, _: CanvasFrame, drawing: &mut Drawing) -> bool {
    for (i, slice) in chart::pie(&SHARES, 0.025).into_iter().enumerate() {
        let radius = if *hover == Some(i) { 86. } else { 82. };
        drawing.fill(
            chart::sector(Point::new(90., 90.), 56., radius, slice),
            COLORS[i],
        );
    }
    false
}

pub(crate) fn donut(ui: &mut Ui<'_>, hover: &mut Option<usize>) {
    row()
        .wrap(true)
        .gap(28.)
        .align(Align::Center)
        .show(ui, |ui| {
            let ring = column()
                .size(180., 180.)
                .shrink(0.)
                .align(Align::Center)
                .justify(Justify::Center)
                .group("Platform shares");
            inspect(ui, ring, false, None, |ui, event| {
                if let Some(event) = event {
                    *hover = match event {
                        Inspection::Point([x, y]) => chart::slice_at(
                            &chart::pie(&SHARES, 0.025),
                            (f64::from(x) * 180. - 90., 90. - f64::from(y) * 180.).into(),
                            56.,
                            86.,
                        ),
                        _ => None,
                    };
                }
                canvas(*hover, paint_donut)
                    .absolute(0., 0.)
                    .size_full()
                    .show(ui);
                let count =
                    hover.map_or_else(|| "4.2M".to_owned(), |i| format!("{:.0}%", SHARES[i]));
                text(count).font_size(24.).weight(650).show(ui);
                text(hover.map_or("users", |i| PLATFORMS[i]))
                    .font_size(12.)
                    .color(Color::Muted)
                    .show(ui);
            });
            column().gap(8.).show(ui, |ui| {
                for (i, &name) in PLATFORMS.iter().enumerate() {
                    row().key(name).gap(8.).align(Align::Center).show(ui, |ui| {
                        box_()
                            .size(10., 10.)
                            .radius(3.)
                            .background(COLORS[i])
                            .show(ui);
                        column().width(70.).show(ui, |ui| {
                            text(name).font_size(13.).show(ui);
                        });
                        text_fmt(format_args!("{:.0}%", SHARES[i]))
                            .font_size(13.)
                            .color(Color::Muted)
                            .show(ui);
                    });
                }
            });
        });
}
