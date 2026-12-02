use super::*;

#[component]
pub(crate) fn sales(cx: &mut UiContext<'_>, state: &mut Charts) {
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
pub(crate) fn live(cx: &mut UiContext<'_>, selected: &mut Option<usize>) {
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
