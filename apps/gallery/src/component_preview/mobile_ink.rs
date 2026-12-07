//! Press and hold a custom surface to spread Material ink from the point of contact.
//! @family Controls

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::ink;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 0u32,
        |presses, ui| {
            if button_base("Ink surface").width(216.).height(72.).radius(16.).clip(true).align(Align::Center)
                .justify(Justify::Center).background(Color::Surface).border(1., Color::Border)
                .position(Position::Relative).show_children(ui, |ui| {
                    text("Press and hold").show(ui);
                    ink(ui);
                }).response.clicked()
            {
                *presses += 1;
            }
            text_fmt(format_args!("Presses: {presses}")).show(ui);
        },
    );
}
