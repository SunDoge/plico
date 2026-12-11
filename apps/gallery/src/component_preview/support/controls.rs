use plico_tree::{prelude::*, widgets::Flex};

pub(in crate::component_preview) fn centered_row() -> Flex {
    row().gap(8.).wrap(true).justify(Justify::Center)
}

pub(in crate::component_preview) fn button_appearances(
    ui: &mut Ui<'_>,
    disabled: bool,
) -> Option<&'static str> {
    centered_row()
        .show(ui, |ui| {
            let mut pressed = None;
            for (label, control) in [
                ("Standard", button("Standard")),
                ("Primary", button("Primary").primary()),
                ("Ghost", button("Ghost").ghost()),
            ] {
                if control.disabled(disabled).show(ui).clicked() {
                    pressed = Some(label);
                }
            }
            pressed
        })
        .inner
}

pub(in crate::component_preview) fn badge_tones(ui: &mut Ui<'_>, danger: bool) {
    centered_row().show(ui, |ui| {
        badge("Draft", Tone::Neutral).show(ui);
        badge("Synced", Tone::Success).show(ui);
        badge("Review", Tone::Warning).show(ui);
        if danger {
            badge("Failed", Tone::Danger).show(ui);
        }
    });
}

pub(in crate::component_preview) fn price_range(ui: &mut Ui<'_>, initial: (f64, f64), step: f64) {
    ui.local(
        || initial,
        |(low, high), ui| {
            column().width(220.).gap(10.).show(ui, |ui| {
                fmt!("${low:.0} to ${high:.0}").show(ui);
                range_slider("Price", low, high, 0. ..=100.)
                    .width(220.)
                    .step(step)
                    .show(ui);
            });
        },
    );
}
