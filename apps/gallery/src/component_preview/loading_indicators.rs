//! Loading.dev's 29 animated progress indicators.
//! @family Feedback
use plico_tree::prelude::*;
use std::time::Duration;

#[derive(Default)]
struct Settings {
    paused: bool,
    uniform: bool,
}

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(Settings::default, |settings, ui| {
        column().width_full().gap(12.).show(ui, |ui| {
            row().wrap(true).gap(12.).show(ui, |ui| {
                switch("Pause animations", &mut settings.paused).show(ui);
                switch("One-second cycles", &mut settings.uniform).show(ui);
            });
            row().width_full().wrap(true).gap(8.).show(ui, |ui| {
                let options = LoadingOptions {
                    size: 40.,
                    paused: settings.paused,
                    duration: if settings.uniform {
                        Duration::from_secs(1)
                    } else {
                        Duration::ZERO
                    },
                    ..LoadingOptions::default()
                };
                for kind in LoadingKind::ALL {
                    column()
                        .key(kind.name())
                        .width(94.)
                        .gap(4.)
                        .align(Align::Center)
                        .show(ui, |ui| {
                            loading_indicator(kind, kind.name())
                                .options(options)
                                .show(ui);
                            text(kind.name()).show(ui);
                        });
                }
            });
        });
    });
}
