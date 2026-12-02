use super::*;

#[component]
pub(crate) fn latency(cx: &mut UiContext<'_>, log: &mut bool) {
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
        |i| {
            (
                format!("{} latency", labels[i]),
                format!("{}: {} ms", labels[i], values[i]),
            )
        },
    );
}

#[component]
pub(crate) fn signed(cx: &mut UiContext<'_>, region: &mut usize) {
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
        |i| {
            (
                format!("Change {:+}", values[i]),
                format!("Change: {:+}", values[i]),
            )
        },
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
    label: impl Fn(usize) -> (String, String),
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
                    cx.keyed(i, |cx| {
                        let (name, tip) = label(i);
                        chart::point(cx, x, y, 8., 8.)
                            .radius(4.)
                            .background(color)
                            .aria_label(&name)
                            .tooltip(tip)
                            .end();
                    });
                }
            })
        },
    );
}
