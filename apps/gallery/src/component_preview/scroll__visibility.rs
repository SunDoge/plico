//! Scroll the card through its viewport to compare visibility thresholds and preload margins.
//! @name Visibility thresholds
use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let mut visible = [false; 4];
    column(cx).width_percent(100.).max_width(320.).gap(8) + |cx| {
        scroll(cx).aria_label("Scroll viewport").height(120.).background(Color::Panel) + |cx| {
            column(cx).height(144.).shrink(0.).align(Align::Center).justify(Justify::Center) + |cx| {
                text(cx, "Scroll down to reveal the card").color(Color::Muted);
            };
            column(cx).height(80.).shrink(0.).background(Color::Accent).radius(8.).align(Align::Center)
                .justify(Justify::Center) + |cx|
            {
                visible = [
                    cx.in_view(0., [32.; 4]),
                    cx.in_view(0., [0.; 4]),
                    cx.in_view(0.5, [0.; 4]),
                    cx.in_view(1., [0.; 4]),
                ];
                text(cx, "Observed card").color(Color::OnAccent);
            };
            column(cx).height(144.).shrink(0.) + |_cx| {};
        };
        for (label, active) in ["Within 32 px", "In view", "Half visible", "Fully visible"].into_iter().zip(visible)
        {
            cx.keyed(label, |cx| {
                text!(cx, "{label} · {}", if active { "yes" } else { "no" });
            });
        }
    };
}
