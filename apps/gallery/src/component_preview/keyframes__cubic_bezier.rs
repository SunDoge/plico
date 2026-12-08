//! Compare constant speed with the fade timing curve from MyGO's Wind example.
//! @name Cubic Bézier

use plico::{Easing, Keyframe, KeyframeOptions};
use plico_tree::prelude::*;
use std::time::Duration;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 0_u64,
        |run, ui| {
            column().gap(10.).show(ui, |ui| {
                if button("Reverse direction").show(ui).clicked() {
                    *run = run.wrapping_add(1);
                }
                for (label, easing) in [
                    ("Linear", Easing::Linear),
                    ("Wind fade", Easing::cubic_bezier(0., 0., 0.58, 1.)),
                ] {
                    column().key(label).gap(4.).show(ui, |ui| {
                        text(label).show(ui);
                        row().width(160.).height(12.).radius(6.).border(1., Color::Border).show(ui, |ui| {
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
                            row().absolute(0., 0.).width(12.).height(12.).radius(6.).background(Color::Accent)
                                .translate(value * 148., 0.).group(label).show(ui, |_| {});
                        });
                    });
                }
            });
        },
    );
}
