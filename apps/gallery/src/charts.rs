//! MyGO's Charts gallery, using the retained Plico drawing and mark APIs.
//! Reference: examples/gallery/charts.go at 74c3f26d (crates/plico/third_party/mygo-LICENSE).
use plico::{
    Layout,
    chart::{self, Axes, Band, Curve, Linear, Log, Stacking, SymLog, Tick},
    drawing::{BezPath, Drawing, Point, Rect},
    prelude::*,
};
use std::time::Duration;

const MONTHS: &[&str] = &[
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const COLORS: [Color; 4] = [
    Color::Literal(0x3b82f6),
    Color::Literal(0x10b981),
    Color::Literal(0xf59e0b),
    Color::Literal(0xec4899),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Charts {
    sales: [f64; 12],
    month: Option<usize>,
    sample: Option<usize>,
    stacking: usize,
    log: bool,
    sym_region: usize,
    shuffle: u64,
}

impl Default for Charts {
    fn default() -> Self {
        Self {
            sales: std::array::from_fn(|i| {
                40. + 50. * (i as f64 / 3.5).sin() + 20. * noise(i as u64)
            }),
            month: None,
            sample: None,
            stacking: 0,
            log: true,
            sym_region: 0,
            shuffle: 0,
        }
    }
}

#[component]
pub(crate) fn page(cx: &mut UiContext<'_>, state: &mut Charts) {
    column(cx)
        .grow(1.)
        .min_height(0.)
        .scroll_y(true)
        .padding_right(22.)
        .gap(16.)
        .children(|cx| {
            text(cx, "Charts").font_size(24).weight(650);
            row(cx)
                .gap(16.)
                .wrap(true)
                .align(Align::Start)
                .children(|cx| {
                    card(cx, "Sales", |cx| sales(cx, state));
                    card(cx, "Live data", |cx| live(cx, &mut state.sample));
                    card(cx, "Visits by source", |cx| visits(cx, &mut state.stacking));
                    card(cx, "Weight and fuel use", scatter);
                    card(cx, "Users by platform", donut);
                    card(cx, "Latency across orders of magnitude", |cx| {
                        latency(cx, &mut state.log)
                    });
                    card(cx, "Signed changes around zero", |cx| {
                        signed(cx, &mut state.sym_region)
                    });
                });
        });
}

#[component]
fn card(cx: &mut UiContext<'_>, label: &str, body: impl FnOnce(&mut UiContext<'_>)) {
    column(cx)
        .flex_basis(320.)
        .grow(1.)
        .min_width(0.)
        .padding(18.)
        .gap(12.)
        .radius(10.)
        .background(Color::Surface)
        .border(1., Color::Border)
        .children(|cx| {
            text(cx, label).font_size(15).weight(650);
            body(cx);
        });
}

fn plot_chart<R>(
    cx: &mut UiContext<'_>,
    axes: Axes<'_>,
    height: f32,
    build: impl FnOnce(Layout<'_, '_>) -> InnerResponse<R>,
) -> InnerResponse<R> {
    chart::plot(cx, axes)
        .height(height)
        .gap(8.)
        .area_with_labels(
            |cx, _, tick| {
                text(cx, &tick.label)
                    .no_wrap()
                    .shrink(0.)
                    .font_size(11)
                    .color(Color::Muted);
            },
            build,
        )
}

fn draw(cx: &mut UiContext<'_>, xs: &[Tick], ys: &[Tick], series: impl FnOnce(&mut Drawing, Rect)) {
    let Some([w, h]) = cx.layout_size() else {
        return;
    };
    let bounds = Rect::new(0., 0., f64::from(w), f64::from(h));
    let mut paint = Drawing::default();
    if !xs.is_empty() || !ys.is_empty() {
        let mut grid = BezPath::new();
        for tick in ys {
            let y = chart::y(bounds, tick.at);
            grid.move_to((0., y));
            grid.line_to((bounds.x1, y));
        }
        for tick in xs {
            let x = chart::x(bounds, tick.at);
            grid.move_to((x, 0.));
            grid.line_to((x, bounds.y1));
        }
        paint.stroke(grid, Color::Border, 1.);
    }
    series(&mut paint, bounds);
    cx.draw(paint);
}

#[component]
fn legend(cx: &mut UiContext<'_>, labels: &[&str]) {
    row(cx).gap(14.).wrap(true).children(|cx| {
        for (i, label) in labels.iter().enumerate() {
            cx.keyed(i, |cx| {
                row(cx).gap(6.).align(Align::Center).children(|cx| {
                    column(cx)
                        .width(10.)
                        .height(10.)
                        .radius(3.)
                        .background(COLORS[i])
                        .end();
                    text(cx, *label).font_size(12).color(Color::Muted);
                });
            });
        }
    });
}

#[component]
fn sales(cx: &mut UiContext<'_>, state: &mut Charts) {
    row(cx).gap(8.).align(Align::Center).children(|cx| {
        let caption = state.month.map_or_else(
            || "Click a bar to choose its month.".to_owned(),
            |i| format!("{}: ${:.1}k", MONTHS[i], state.sales[i]),
        );
        text(cx, caption).grow(1.).color(Color::Muted);
        if button(cx).text("Shuffle").response().clicked() {
            state.shuffle += 1;
            state.sales =
                std::array::from_fn(|i| 10. + 110. * noise(state.shuffle * 12 + i as u64));
        }
    });
    let x = Band::new(MONTHS).padding(0.3, 0.1);
    let y = Linear::new(0., chart::extent(&state.sales).1).nice(4);
    let yt = y.ticks_with(4, |v| {
        if v == 0. {
            "$0".into()
        } else {
            format!("${v:.0}k")
        }
    });
    let xt: Vec<_> = x.ticks().into_iter().step_by(2).collect();
    plot_chart(
        cx,
        Axes {
            left: &yt,
            bottom: &xt,
            ..Axes::default()
        },
        200.,
        |area| {
            area.aria_label("Sales by month").children(|cx| {
                draw(cx, &[], &yt, |_, _| {});
                for (i, (&value, &month)) in state.sales.iter().zip(MONTHS).enumerate() {
                    cx.keyed(i, |cx| {
                        let alpha = if state.month.is_none_or(|chosen| chosen == i) {
                            1.
                        } else {
                            0.35
                        };
                        if chart::rect(cx, x.band(i), y.span(0., value))
                            .transition(350)
                            .tooltip(format!("{month}: ${value:.1}k"))
                            .children(|cx| {
                                button_base(cx, month)
                                    .width_percent(100.)
                                    .height_percent(100.)
                                    .min_height(0.)
                                    .padding(0.)
                                    .radius(3.)
                                    .background(Color::Accent)
                                    .background_alpha(alpha)
                                    .children(|_| {})
                                    .response
                                    .clicked()
                            })
                            .inner
                        {
                            state.month = (state.month != Some(i)).then_some(i);
                            cx.request_rebuild();
                        }
                    });
                }
                if let Some(index) = state.month {
                    chart::anchor(
                        cx,
                        x.at(index),
                        y.at(state.sales[index]),
                        Align::Center,
                        Align::End,
                        |cx| {
                            text!(cx, "{:.0}", state.sales[index])
                                .no_wrap()
                                .font_size(11)
                                .weight(650)
                                .margin_bottom(4.);
                        },
                    );
                }
            })
        },
    );
}

#[component]
fn live(cx: &mut UiContext<'_>, selected: &mut Option<usize>) {
    let now = cx.now().as_secs();
    let x = Linear::new(-60., 0.);
    let y = Linear::new(0., 1.);
    let xt = x.ticks_with(4, |v| format!("{v:.0}s"));
    let yt = y.ticks_with(4, |v| format!("{:.0}%", 100. * v));
    let xs: [f32; 61] = std::array::from_fn(|i| x.at(i as f64 - 60.));
    let ys: [f32; 61] = std::array::from_fn(|i| y.at(sample(now as f64 + i as f64 - 60.)));
    let samples: [[f32; 2]; 61] = std::array::from_fn(|i| [xs[i], ys[i]]);
    let describe = |i: usize| format!("{} s ago · {:.0}%", 60 - i, 100. * ys[i]);
    let caption = selected.map_or_else(
        || "Point at the line or use the arrow keys.".to_owned(),
        describe,
    );
    text(cx, caption).color(Color::Muted);
    let result = plot_chart(
        cx,
        Axes {
            left: &yt,
            bottom: &xt,
            ..Axes::default()
        },
        200.,
        |area| {
            chart::select(
                area.aria_label("Live samples")
                    .focus_within_border(1., Color::Accent),
                selected,
                &xs,
                describe,
                |cx, index| {
                    draw(cx, &[], &yt, |paint, bounds| {
                        paint.fill_with_opacity(
                            chart::area(bounds, &xs, None, &ys, Curve::Monotone),
                            Color::Accent,
                            0.12,
                        );
                        paint.stroke(
                            chart::line(bounds, &samples, Curve::Monotone),
                            Color::Accent,
                            2.,
                        );
                    });
                    if let Some(i) = index {
                        chart::rule_x(cx, xs[i], 1.).background(Color::Muted).end();
                        chart::point(cx, xs[i], ys[i], 10., 10.)
                            .radius(5.)
                            .background(Color::Accent)
                            .border(2., Color::Surface)
                            .end();
                    }
                },
            )
        },
    );
    if result.inner.changed {
        cx.request_rebuild();
    }
    cx.request_rebuild_at(Duration::from_secs(now.saturating_add(1)));
}

#[component]
fn visits(cx: &mut UiContext<'_>, mode: &mut usize) {
    segmented(cx, mode, &["Values", "Shares"]);
    let stacked = chart::stack(
        &[
            &[30., 34., 38., 36., 42., 47., 45., 52., 58., 55., 61., 66.],
            &[12., 15., 13., 19., 24., 22., 28., 31., 27., 35., 38., 36.],
            &[20., 19., 22., 21., 23., 22., 25., 24., 27., 26., 28., 30.],
        ],
        if *mode == 0 {
            Stacking::Standard
        } else {
            Stacking::Normalized
        },
    );
    let x = Linear::new(1., 12.);
    let y = if *mode == 0 {
        Linear::new(0., stacked[2].iter().map(|p| p.hi).fold(0., f64::max)).nice(4)
    } else {
        Linear::new(0., 1.)
    };
    let xt = x.ticks_with(6, |v| format!("W{v:.0}"));
    let yt = if *mode == 0 {
        y.ticks(4)
    } else {
        y.ticks_with(4, |v| format!("{:.0}%", 100. * v))
    };
    let xs: [f32; 12] = std::array::from_fn(|i| x.at(i as f64 + 1.));
    plot_chart(
        cx,
        Axes {
            left: &yt,
            bottom: &xt,
            ..Axes::default()
        },
        180.,
        |area| {
            area.aria_label("Stacked visits").children(|cx| {
                draw(cx, &[], &yt, |paint, bounds| {
                    for (i, series) in stacked.iter().enumerate() {
                        let lo: [f32; 12] = std::array::from_fn(|j| y.at(series[j].lo));
                        let hi: [f32; 12] = std::array::from_fn(|j| y.at(series[j].hi));
                        let samples: [[f32; 2]; 12] = std::array::from_fn(|j| [xs[j], hi[j]]);
                        paint.fill_with_opacity(
                            chart::area(bounds, &xs, Some(&lo), &hi, Curve::Monotone),
                            COLORS[i],
                            0.75,
                        );
                        paint.stroke(
                            chart::line(bounds, &samples, Curve::Monotone),
                            COLORS[i],
                            1.5,
                        );
                    }
                });
            })
        },
    );
    legend(cx, &["Search", "Social", "Direct"]);
}

#[component]
fn scatter(cx: &mut UiContext<'_>) {
    legend(cx, &["Small", "Midsize", "Large"]);
    let samples: [(_, _, _); 72] = std::array::from_fn(|i| {
        let class = i / 24;
        let weight = 1100. + 450. * class as f64 + 340. * (noise(i as u64) - 0.5);
        let use_per_100 = 3. + weight / 420. + 2. * (noise(i as u64 + 72) - 0.5);
        (class, weight, use_per_100)
    });
    let x = Linear::new(850., 2300.).nice(4);
    let y = Linear::new(4., 10.).nice(4);
    let xt = x.ticks_with(4, |v| format!("{:.1} t", v / 1000.));
    let yt = y.ticks_with(4, |v| format!("{v:.0} L"));
    plot_chart(
        cx,
        Axes {
            left: &yt,
            bottom: &xt,
            ..Axes::default()
        },
        200.,
        |area| {
            area.aria_label("Weight and fuel use of cars")
                .children(|cx| {
                    draw(cx, &xt, &yt, |_, _| {});
                    for (i, &(class, weight, fuel)) in samples.iter().enumerate() {
                        cx.keyed(i, |cx| {
                            dot(
                                cx,
                                x.at(weight),
                                y.at(fuel),
                                9.,
                                COLORS[class],
                                format!("{weight:.0} kg, {fuel:.1} L/100 km"),
                            );
                        });
                    }
                })
        },
    );
}

#[component]
fn donut(cx: &mut UiContext<'_>) {
    const SHARES: [f64; 4] = [46., 31., 14., 9.];
    const PLATFORMS: [&str; 4] = ["macOS", "Windows", "Linux", "Browsers"];
    let slices = chart::pie(&SHARES, 0.025);
    row(cx)
        .wrap(true)
        .gap(28.)
        .align(Align::Center)
        .children(|cx| {
            column(cx)
                .width(180.)
                .height(180.)
                .shrink(0.)
                .align(Align::Center)
                .justify(Justify::Center)
                .aria_label("Platform shares")
                .children(|cx| {
                    let hover = cx
                        .pointer_fraction()
                        .filter(|_| cx.hovered_within())
                        .and_then(|[x, y]| {
                            chart::slice_at(
                                &slices,
                                (f64::from(x) * 180. - 90., f64::from(y) * 180. - 90.).into(),
                                56.,
                                86.,
                            )
                        });
                    let mut paint = Drawing::default();
                    for (i, &slice) in slices.iter().enumerate() {
                        let radius = if hover == Some(i) { 86. } else { 82. };
                        paint.fill(
                            chart::sector(Point::new(90., 90.), 56., radius, slice),
                            COLORS[i],
                        );
                    }
                    cx.draw(paint);
                    let count =
                        hover.map_or_else(|| "4.2M".to_owned(), |i| format!("{:.0}%", SHARES[i]));
                    text(cx, count).font_size(24).weight(650);
                    text(cx, hover.map_or("users", |i| PLATFORMS[i]))
                        .font_size(12)
                        .color(Color::Muted);
                });
            column(cx).gap(8.).children(|cx| {
                for (i, &name) in PLATFORMS.iter().enumerate() {
                    cx.keyed(i, |cx| {
                        row(cx).gap(8.).align(Align::Center).children(|cx| {
                            column(cx)
                                .width(10.)
                                .height(10.)
                                .radius(3.)
                                .background(COLORS[i])
                                .end();
                            text(cx, name).font_size(13).width(70.);
                            text!(cx, "{:.0}%", SHARES[i])
                                .font_size(13)
                                .color(Color::Muted);
                        });
                    });
                }
            });
        });
}

#[component]
fn latency(cx: &mut UiContext<'_>, log: &mut bool) {
    checkbox(cx, "Logarithmic scale", log);
    text(cx, "Same samples and domain, in milliseconds.")
        .font_size(12)
        .color(Color::Muted);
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
    let samples: [[f32; 2]; 6] = std::array::from_fn(|i| {
        [
            x.at(i),
            if *log {
                logarithmic.at(values[i])
            } else {
                linear.at(values[i])
            },
        ]
    });
    series_plot(
        cx,
        "Latency in milliseconds",
        &x.ticks(),
        &yt,
        &samples,
        Color::Accent,
        |i| format!("{}: {} ms", labels[i], values[i]),
    );
}

#[component]
fn signed(cx: &mut UiContext<'_>, region: &mut usize) {
    segmented(cx, region, &["c=1", "c=10", "c=100"]);
    text(cx, "c sets the width of the linear region around zero.")
        .font_size(12)
        .color(Color::Muted);
    let y = SymLog {
        constant: [1., 10., 100.][*region],
        ..SymLog::new(-1000., 1000.)
    };
    let values = [-800., -100., -10., -1., -0.1, 0., 0.1, 1., 10., 100., 800.];
    let samples: [[f32; 2]; 11] =
        std::array::from_fn(|i| [i as f32 / (values.len() - 1) as f32, y.at(values[i])]);
    series_plot(
        cx,
        "Signed changes",
        &[],
        &y.ticks(2),
        &samples,
        COLORS[1],
        |i| format!("Change: {:+}", values[i]),
    );
}

#[component]
fn series_plot(
    cx: &mut UiContext<'_>,
    title: &str,
    xt: &[Tick],
    yt: &[Tick],
    samples: &[[f32; 2]],
    color: Color,
    label: impl Fn(usize) -> String,
) {
    plot_chart(
        cx,
        Axes {
            left: yt,
            bottom: xt,
            ..Axes::default()
        },
        200.,
        |area| {
            area.aria_label(title).children(|cx| {
                draw(cx, &[], yt, |paint, bounds| {
                    paint.stroke(chart::line(bounds, samples, Curve::Linear), color, 2.);
                });
                for (i, &[x, y]) in samples.iter().enumerate() {
                    cx.keyed(i, |cx| dot(cx, x, y, 8., color, label(i)));
                }
            })
        },
    );
}

#[component]
fn dot(cx: &mut UiContext<'_>, x: f32, y: f32, size: f32, color: Color, label: String) {
    chart::point(cx, x, y, size, size)
        .tooltip(label)
        .radius(size / 2.)
        .background(color)
        .end();
}

fn noise(index: u64) -> f64 {
    let mut bits = index.wrapping_add(0x9e37_79b9_7f4a_7c15);
    bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((bits ^ (bits >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
}

fn sample(second: f64) -> f64 {
    (0.52
        + 0.19 * (second * 0.13).sin()
        + 0.14 * (second * 0.49).cos()
        + 0.13 * (noise(second as i64 as u64) - 0.5))
        .clamp(0., 1.)
}
