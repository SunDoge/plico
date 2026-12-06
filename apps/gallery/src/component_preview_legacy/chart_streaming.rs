//! Three live waveforms, sampled at 1 kHz and reduced to each plot column's extrema.
//! @family Charts
// Adapted from MyGO examples/chart-streaming/main.go at 2b2ff53d (see third_party).
use std::{cell::RefCell, time::Duration};

use plico::{
    chart::{self, Axes, Linear},
    prelude::*,
};

use crate::charts::waveforms::Waveforms;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let now = cx.now();
    let started = cx.state(|| Some(now));
    let previous = cx.state(|| Duration::ZERO);
    let elapsed = previous.get()
        + started.get().map_or(Duration::ZERO, |start| now.saturating_sub(start));
    if button(cx).text(if started.get().is_some() { "Pause" } else { "Resume" }).clicked() {
        if started.get().is_some() {
            previous.set(elapsed);
            started.set(None);
        } else {
            started.set(Some(now));
        }
    }
    if started.get().is_some() {
        cx.request_animation_frame();
    }
    let history = cx.state(|| RefCell::new(Waveforms::default()));
    let xt = Linear::new(-15., 0.).ticks_with(5, |v| format!("{v:.0}s"));
    let yt = Linear::new(0., 1.).ticks(5);
    chart::plot(
        cx,
        Axes {
            left: &yt,
            bottom: &xt,
            ..Axes::default()
        },
    ).height(195.).gap(8.).configure(|layout| layout.width_percent(100.).padding_x(18.)).area_with_labels(
        |cx, _, tick| {
            text(cx, &tick.label).font_size(11).no_wrap();
        },
        |area| {
            area.aria_label("Three live waveforms").clip(true).children(|cx| {
                for (i, tick) in yt.iter().enumerate() {
                    cx.keyed(i, |cx| {
                        chart::rule_y(cx, tick.at, 1.).background(Color::Border).end();
                    });
                }
                if let Some([w, h]) = cx.layout_size() {
                    cx.draw(history.read().borrow_mut().draw(elapsed, w, h, cx.device_scale()));
                }
            })
        },
    );
    text!(cx, "1 kHz per channel · {:.3} s", elapsed.as_secs_f64());
}
