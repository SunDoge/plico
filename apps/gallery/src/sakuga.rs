//! Gallery controls inspired by Sakuga VFX (MIT), revision
//! 58e1fae697fde98957d4bdad21e9ae8184bed7bf. See licenses/Sakuga-VFX-MIT.txt.
mod checkbox;
mod choices;
mod effects;
mod fields;
mod impact_button;
mod overlays;
mod progress;
mod retained_tabs;
mod speed_slider;
mod splash_switch;
mod tooltip;

pub(super) use checkbox::preview as retained_checkbox_demo;
pub(super) use choices::{radio as retained_radio_demo, rating as retained_rating_demo};
pub(super) use fields::preview as retained_input_demo;
pub(super) use impact_button::preview as retained_impact_demo;
pub(super) use overlays::preview as retained_toast_demo;
pub(super) use progress::storm_progress as retained_progress_demo;
pub(super) use retained_tabs::preview as retained_tabs_demo;
pub(super) use speed_slider::preview as retained_slider_demo;
pub(super) use splash_switch::preview as retained_switch_demo;
pub(super) use tooltip::speech_tooltip as retained_tooltip_demo;

use plico::Color;

const PAPER: Color = Color::Literal(0xffffff);
const INK: Color = Color::Literal(0x1d1a4a);
const LAVENDER: Color = Color::Literal(0xb8b3ff);
const VIOLET: Color = Color::Literal(0x5a4fd8);
const PINK: Color = Color::Literal(0xff5fa8);

#[plico_tree::component]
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
                        column().width(264.).align(Align::Center).show(ui, |ui| {
                            component_view(demo).show(ui);
                        });
                    });
                }
            });
        });
    });
}
