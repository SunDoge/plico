use super::*;

#[component]
pub(crate) fn visits(cx: &mut UiContext<'_>, mode: &mut usize) {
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
pub(crate) fn scatter(cx: &mut UiContext<'_>) {
    legend(cx, &["Small", "Midsize", "Large"]);
    let samples: [(_, _, _); 72] = std::array::from_fn(|i| {
        let class = i / 24;
        let weight = 1100. + 450. * class as f64 + 340. * (noise(i as u64) - 0.5);
        let use_per_100 = 3. + weight / 420. + 2. * (noise(i as u64 + 72) - 0.5);
        (class, weight, use_per_100)
    });
    let (lo, hi) = chart::extent(&samples.map(|(_, weight, _)| weight));
    let x = Linear::new(lo, hi).nice(4);
    let (lo, hi) = chart::extent(&samples.map(|(_, _, fuel)| fuel));
    let y = Linear::new(lo, hi).nice(4);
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
                            chart::point(cx, x.at(weight), y.at(fuel), 9., 9.)
                                .tooltip(format!("{weight:.0} kg, {fuel:.1} L/100 km"))
                                .radius(4.5)
                                .background(COLORS[class])
                                .background_alpha(0.8)
                                .border(1., COLORS[class])
                                .end();
                        });
                    }
                })
        },
    );
}

#[component]
pub(crate) fn donut(cx: &mut UiContext<'_>) {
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
                    let inside = cx.hovered_within();
                    let hover = cx.pointer_fraction().filter(|_| inside).and_then(|[x, y]| {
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
