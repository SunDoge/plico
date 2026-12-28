#![doc = include_str!("../README.md")]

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

pub use checkbox::slash_checkbox;
pub use choices::{pop_radio, stars_rating};
pub use fields::dust_input;
pub use impact_button::impact_button;
pub use overlays::StreakToast;
pub use progress::storm_progress;
pub use retained_tabs::streak_tabs;
pub use speed_slider::speed_slider;
pub use splash_switch::splash_switch;
pub use tooltip::{speech_tooltip, speech_tooltip_for};

use plico::Color;
use plico_tree::prelude::*;

const PAPER: Color = Color::Literal(0xffffff);
const INK: Color = Color::Literal(0x1d1a4a);
const LAVENDER: Color = Color::Literal(0xb8b3ff);
const VIOLET: Color = Color::Literal(0x5a4fd8);
const PINK: Color = Color::Literal(0xff5fa8);

// Reserve only the hit area in layout. Keep the original artwork coordinates
// for effects that extend beyond it. Clipping belongs to the caller.
fn artwork(ui: &mut Ui<'_>, [x, y, w, h]: [f32; 4], draw: impl FnOnce(&mut Ui<'_>)) {
    column().size(w, h).shrink(0.).show(ui, |ui| {
        column()
            .absolute(-x, -y)
            .size((x + w).max(264.), (y + h).max(218.))
            .show(ui, draw);
    });
}
