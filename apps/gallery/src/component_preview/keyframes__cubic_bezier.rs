//! Compare constant speed with the fade timing curve from MyGO's Wind example.
//! @name Cubic Bézier

use plico::{Keyframe, KeyframeOptions};
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(0_u64, |run, ui| {
        column().gap(10.).show(ui, |ui| {
            button("Reverse direction").on_click(|| *run = run.wrapping_add(1)).show(ui);
            for (label, easing) in [
                ("Linear", Easing::Linear),
                ("Wind fade", Easing::cubic_bezier(0., 0., 0.58, 1.)),
            ] {
                column().key(label).gap(4.).show(ui, |ui| {
                    text(label).show(ui);
                    row().size(160., 12.).radius(6.).border(1., Color::Border).show(ui, |ui| {
                        let end = if run.is_multiple_of(2) { 1. } else { 0. };
                        let frames = [
                            Keyframe::new(Duration::ZERO, 0.),
                            Keyframe::new(Duration::from_secs(1), end).easing(easing),
                        ];
                        let value = ui.keyframes(
                            &frames,
                            KeyframeOptions {
                                run: *run,
                                ..KeyframeOptions::default()
                            },
                        );
                        row().absolute(0., 0.).square(12.).radius(6.).background(Color::Accent)
                            .translate(value * 148., 0.).group(label).show_empty(ui);
                    });
                });
            }
        });
    });
}
