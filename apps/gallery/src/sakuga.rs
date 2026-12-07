//! Gallery controls inspired by Sakuga VFX (MIT), revision
//! 58e1fae697fde98957d4bdad21e9ae8184bed7bf. See licenses/Sakuga-VFX-MIT.txt.
mod checkbox;
mod choices;
mod effects;
mod fields;
mod impact_button;
mod overlays;
mod progress;
mod retained_demos;
mod retained_tabs;
mod speed_slider;
mod splash_switch;
mod tooltip;

pub(super) use checkbox::preview as retained_checkbox_demo;
pub(super) use overlays::streak_toast;
pub(super) use progress::storm_progress;
pub(super) use retained_demos::{
    impact_demo as retained_impact_demo, input_demo as retained_input_demo,
    progress_demo as retained_progress_demo, radio_demo as retained_radio_demo,
    rating_demo as retained_rating_demo, slider_demo as retained_slider_demo,
    switch_demo as retained_switch_demo, toast_demo as retained_toast_demo,
    tooltip_demo as retained_tooltip_demo,
};
pub(super) use retained_tabs::preview as retained_tabs_demo;
pub(super) use tooltip::speech_tooltip;

use plico::{Layout, TextBuffer, prelude::*};

const PAPER: Color = Color::Literal(0xffffff);
const INK: Color = Color::Literal(0x1d1a4a);
const LAVENDER: Color = Color::Literal(0xb8b3ff);
const VIOLET: Color = Color::Literal(0x5a4fd8);
const PINK: Color = Color::Literal(0xff5fa8);

#[track_caller]
fn stage<'u, 'e>(cx: &'u mut UiContext<'e>) -> Layout<'u, 'e> {
    column(cx)
        .width(264.)
        .height(218.)
        .position(Position::Relative)
        .background(PAPER)
        .radius(14.)
}

#[component]
pub(super) fn impact_demo(cx: &mut UiContext) {
    impact_button::impact_button(cx, "Confirm");
}
#[component]
pub(super) fn switch_demo(cx: &mut UiContext) {
    let state = cx.state(|| false);
    let mut checked = state.get();
    splash_switch::splash_switch(cx, "Notifications", &mut checked);
    state.set(checked);
}
#[component]
pub(super) fn slider_demo(cx: &mut UiContext) {
    let state = cx.state(|| 30.);
    let mut value = state.get();
    speed_slider::speed_slider(cx, "Volume", &mut value);
    state.set(value);
}
#[component]
pub(super) fn checkbox_demo(cx: &mut UiContext) {
    let state = cx.state(|| false);
    let mut checked = state.get();
    checkbox::slash_checkbox(cx, "Remember me", &mut checked);
    state.set(checked);
}
#[component]
pub(super) fn radio_demo(cx: &mut UiContext) {
    let state = cx.state(|| 0);
    let mut selected = state.get();
    choices::pop_radio(cx, &["Small", "Medium", "Large"], &mut selected);
    state.set(selected);
}
#[component]
pub(super) fn rating_demo(cx: &mut UiContext) {
    let state = cx.state(|| 0.);
    let mut score = state.get();
    choices::pop_rating(cx, &mut score);
    state.set(score);
}
#[component]
pub(super) fn input_demo(cx: &mut UiContext) {
    let buffer = cx.state(TextBuffer::new).get();
    fields::dust_input(cx, &buffer);
}
#[component]
pub(super) fn tabs_demo(cx: &mut UiContext) {
    let state = cx.state(|| 0);
    let mut selected = state.get();
    fields::streak_tabs(cx, &mut selected);
    state.set(selected);
}

type Demo = fn(&mut UiContext);

#[component]
#[rustfmt::skip]
pub(super) fn page(cx: &mut UiContext) {
    let demos: [(&str, Demo); 11] = [
        ("Button", impact_demo),
        ("Switch", switch_demo),
        ("Slider", slider_demo),
        ("Checkbox", checkbox_demo),
        ("Radio", radio_demo),
        ("Input", input_demo),
        ("Tabs", tabs_demo),
        ("Progress", storm_progress),
        ("Rating", rating_demo),
        ("Toast", streak_toast),
        ("Tooltip", speech_tooltip),
    ];
    column(cx).width_percent(100.).height_percent(100.).scroll_y(true).padding(24).gap(18) + |cx| {
        text(cx, "Sakuga VFX").font_size(28).weight(750);
        row(cx).gap(12).wrap(true) + |cx| {
            for (name, demo) in demos {
                cx.keyed(name, |cx| {
                    column(cx).width(264.).gap(7).padding_bottom(7) + |cx| {
                        text(cx, name).font_size(13).weight(650).color(Color::Muted);
                        column(cx).width(264.).align(Align::Center) + |cx| {
                            demo(cx);
                        };
                    };
                });
            }
        };
    };
}

#[rustfmt::skip]
pub(super) fn retained_page(ui: &mut plico_tree::Ui<'_>) {
    use plico_tree::prelude::*;
    type Demo = fn(&mut Ui<'_>);
    let demos: [(&str, Demo); 11] = [
        ("Button", retained_impact_demo),
        ("Switch", retained_switch_demo),
        ("Slider", retained_slider_demo),
        ("Checkbox", retained_checkbox_demo),
        ("Radio", retained_radio_demo),
        ("Input", retained_input_demo),
        ("Tabs", retained_tabs_demo),
        ("Progress", retained_progress_demo),
        ("Rating", retained_rating_demo),
        ("Toast", retained_toast_demo),
        ("Tooltip", retained_tooltip_demo),
    ];
    scroll().size_full().show(ui, |ui| {
        column().width_full().padding(24.).gap(18.).show(ui, |ui| {
            text("Sakuga VFX").font_size(28.).weight(750).show(ui);
            row().gap(12.).wrap(true).show(ui, |ui| {
                for (name, demo) in demos {
                    column().key(name).width(264.).gap(7.).padding_bottom(7.).show(ui, |ui| {
                        text(name).font_size(13.).weight(650).color(Color::Muted).show(ui);
                        column().width(264.).align(Align::Center).show(ui, demo);
                    });
                }
            });
        });
    });
}
