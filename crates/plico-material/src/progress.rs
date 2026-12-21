use crate::Palette;
use plico_tree::{prelude::*, widgets};

/// A fraction in 0..=1, or None while the total is unknown.
pub fn linear_progress(label: &str, progress: Option<f32>) -> impl Component<Response = ()> + '_ {
    component_view(move |ui| {
        let p = Palette::of(ui);
        widgets::progress_bar(
            ui,
            label,
            progress.map_or(-1., |t| t.clamp(0., 1.)),
            widgets::ProgressOptions {
                fill: p.primary,
                track: p.secondary_container,
                ..Default::default()
            },
        );
    })
}

pub fn circular_progress(label: &str, progress: Option<f32>) -> impl Component<Response = ()> + '_ {
    component_view(move |ui| {
        let p = Palette::of(ui);
        if let Some(value) = progress {
            widgets::progress_ring_named(
                ui,
                label,
                value,
                40.,
                4.,
                p.primary,
                p.secondary_container,
            );
        } else {
            widgets::spinner_with(ui, label, 40., p.primary);
        }
    })
}
