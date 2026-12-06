//! Retained Gallery charts. Data and drawing algorithms are shared with Plico's chart module.

use plico::{
    chart::{self, Band, Curve, Linear, Log, Stacking, SymLog, Tick},
    drawing::{Drawing, Rect},
};
use plico_tree::{
    chart::{Axes, grid_lines, plot, point},
    prelude::*,
};

use super::{COLORS, noise};
mod interactive;
pub(crate) use interactive::{Sales, donut, live, sales};

pub(crate) fn frame_bounds(frame: CanvasFrame) -> Rect {
    Rect::new(
        0.,
        0.,
        f64::from(frame.size.width),
        f64::from(frame.size.height),
    )
}

#[derive(PartialEq)]
pub(crate) struct LinePlot {
    pub xs: Vec<Tick>,
    pub ys: Vec<Tick>,
    pub samples: Vec<[f32; 2]>,
    pub color: Color,
}

pub(crate) fn paint_line(state: &LinePlot, frame: CanvasFrame, drawing: &mut Drawing) -> bool {
    let bounds = frame_bounds(frame);
    grid_lines(drawing, bounds, &state.xs, &state.ys, Color::Border);
    drawing.stroke(
        chart::line(bounds, &state.samples, Curve::Linear),
        state.color,
        2.,
    );
    false
}

pub(crate) fn latency(ui: &mut Ui<'_>, log: &mut bool) {
    checkbox("Logarithmic scale", &mut *log).show(ui);
    text("Same samples and domain, in milliseconds.")
        .font_size(12.)
        .color(Color::Muted)
        .show(ui);
    let labels = ["Local", "Cache", "Read", "API", "Job", "Batch"];
    let values = [0.02, 0.2, 2., 20., 200., 800.];
    let x = Band::new(&labels).padding(0.2, 0.1);
    let linear = Linear::new(0.01, 1000.);
    let logarithmic = Log::new(0.01, 1000.);
    let yt = if *log {
        logarithmic.ticks(4)
    } else {
        linear.ticks(4)
    };
    let samples = std::array::from_fn::<_, 6, _>(|i| {
        [
            x.at(i),
            if *log {
                logarithmic.at(values[i])
            } else {
                linear.at(values[i])
            },
        ]
    });
    series(
        ui,
        "Latency in milliseconds",
        &x.ticks(),
        &yt,
        &samples,
        Color::Accent,
        |i| {
            (
                format!("{} latency", labels[i]),
                format!("{}: {} ms", labels[i], values[i]),
            )
        },
    );
}

pub(crate) fn signed(ui: &mut Ui<'_>, mode: &mut usize) {
    segmented(mode, &["c=1", "c=10", "c=100"])
        .aria_label("Linear region")
        .show(ui);
    text("c sets the width of the linear region around zero.")
        .font_size(12.)
        .color(Color::Muted)
        .show(ui);
    let y = SymLog {
        constant: [1., 10., 100.][*mode],
        ..SymLog::new(-1000., 1000.)
    };
    let values = [-800., -100., -10., -1., -0.1, 0., 0.1, 1., 10., 100., 800.];
    let samples = values.map(|value| y.at(value));
    let samples =
        std::array::from_fn::<_, 11, _>(|i| [i as f32 / (values.len() - 1) as f32, samples[i]]);
    series(
        ui,
        "Signed changes",
        &[],
        &y.ticks(2),
        &samples,
        COLORS[1],
        |i| {
            (
                format!("Change {:+}", values[i]),
                format!("Change: {:+}", values[i]),
            )
        },
    );
}

fn series(
    ui: &mut Ui<'_>,
    name: &str,
    xt: &[Tick],
    yt: &[Tick],
    samples: &[[f32; 2]],
    color: Color,
    label: impl Fn(usize) -> (String, String),
) {
    plot(Axes {
        left: yt,
        bottom: xt,
        ..Axes::default()
    })
    .show(ui, |ui, area| {
        area.group(name).show(ui, |ui| {
            let state = LinePlot {
                xs: Vec::new(),
                ys: yt.to_vec(),
                samples: samples.to_vec(),
                color,
            };
            canvas(state, paint_line)
                .size_full()
                .absolute(0., 0.)
                .show(ui);
            for (index, &[x, y]) in samples.iter().enumerate() {
                if let Some(mark) = point(x, y, 8., 8.) {
                    let (label, tip) = label(index);
                    mark.key(index)
                        .radius(4.)
                        .background(color)
                        .group(label)
                        .tooltip(tip)
                        .show(ui, |_| {});
                }
            }
        });
    });
}

pub(crate) fn scatter(ui: &mut Ui<'_>) {
    legend(ui, &["Small", "Midsize", "Large"]);
    let samples = std::array::from_fn::<_, 72, _>(|i| {
        let class = i / 24;
        let weight = 1100. + 450. * class as f64 + 340. * (noise(i as u64) - 0.5);
        let fuel = 3. + weight / 420. + 2. * (noise(i as u64 + 72) - 0.5);
        (class, weight, fuel)
    });
    let (lo, hi) = chart::extent(&samples.map(|(_, weight, _)| weight));
    let x = Linear::new(lo, hi).nice(4);
    let (lo, hi) = chart::extent(&samples.map(|(_, _, fuel)| fuel));
    let y = Linear::new(lo, hi).nice(4);
    let xt = x.ticks_with(4, |v| format!("{:.1} t", v / 1000.));
    let yt = y.ticks_with(4, |v| format!("{v:.0} L"));
    plot(Axes {
        left: &yt,
        bottom: &xt,
        ..Axes::default()
    })
    .show(ui, |ui, area| {
        area.group("Weight and fuel use of cars").show(ui, |ui| {
            let state = LinePlot {
                xs: xt.clone(),
                ys: yt.clone(),
                samples: Vec::new(),
                color: Color::Accent,
            };
            canvas(state, paint_line)
                .size_full()
                .absolute(0., 0.)
                .show(ui);
            for (index, (class, weight, fuel)) in samples.into_iter().enumerate() {
                if let Some(mark) = point(x.at(weight), y.at(fuel), 9., 9.) {
                    let color = COLORS[class];
                    mark.key(index)
                        .tooltip(format!("{weight:.0} kg, {fuel:.1} L/100 km"))
                        .radius(4.5)
                        .background(color)
                        .border(1., color)
                        .opacity(0.8)
                        .show(ui, |_| {});
                }
            }
        });
    });
}

fn legend(ui: &mut Ui<'_>, labels: &[&str]) {
    row().gap(14.).wrap(true).show(ui, |ui| {
        for (index, &label) in labels.iter().enumerate() {
            row()
                .key(label)
                .gap(6.)
                .align(Align::Center)
                .show(ui, |ui| {
                    box_()
                        .size(10., 10.)
                        .radius(3.)
                        .background(COLORS[index])
                        .show(ui);
                    text(label).font_size(12.).color(Color::Muted).show(ui);
                });
        }
    });
}

#[derive(PartialEq)]
struct StackPlot {
    ticks: Vec<Tick>,
    xs: [f32; 12],
    bands: [([f32; 12], [f32; 12]); 3],
}

fn paint_stack(state: &StackPlot, frame: CanvasFrame, drawing: &mut Drawing) -> bool {
    let bounds = frame_bounds(frame);
    grid_lines(drawing, bounds, &[], &state.ticks, Color::Border);
    for ((low, high), color) in state.bands.iter().zip(COLORS) {
        let samples: [[f32; 2]; 12] = std::array::from_fn(|i| [state.xs[i], high[i]]);
        drawing.fill_with_opacity(
            chart::area(bounds, &state.xs, Some(low), high, Curve::Monotone),
            color,
            0.75,
        );
        drawing.stroke(chart::line(bounds, &samples, Curve::Monotone), color, 1.5);
    }
    false
}

pub(crate) fn visits(ui: &mut Ui<'_>, mode: &mut usize) {
    segmented(mode, &["Values", "Shares"])
        .aria_label("Traffic display")
        .show(ui);
    let stacked = chart::stack(
        &super::VISITS,
        if *mode == 0 {
            Stacking::Standard
        } else {
            Stacking::Normalized
        },
    );
    let x = Linear::new(1., 12.);
    let y = if *mode == 0 {
        Linear::new(
            0.,
            stacked[2]
                .iter()
                .map(|segment| segment.hi)
                .fold(0., f64::max),
        )
        .nice(4)
    } else {
        Linear::new(0., 1.)
    };
    let xt = x.ticks_with(6, |v| format!("W{v:.0}"));
    let yt = if *mode == 0 {
        y.ticks(4)
    } else {
        y.ticks_with(4, |v| format!("{:.0}%", 100. * v))
    };
    let state = StackPlot {
        ticks: yt.clone(),
        xs: std::array::from_fn(|i| x.at(i as f64 + 1.)),
        bands: std::array::from_fn(|i| {
            (
                std::array::from_fn(|j| y.at(stacked[i][j].lo)),
                std::array::from_fn(|j| y.at(stacked[i][j].hi)),
            )
        }),
    };
    plot(Axes {
        left: &yt,
        bottom: &xt,
        ..Axes::default()
    })
    .height(180.)
    .show(ui, |ui, area| {
        area.group("Stacked visits").show(ui, |ui| {
            canvas(state, paint_stack)
                .size_full()
                .absolute(0., 0.)
                .show(ui);
        });
    });
    legend(ui, &["Search", "Social", "Direct"]);
}
