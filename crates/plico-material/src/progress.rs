use crate::Palette;
use plico_tree::prelude::*;

/// A fraction in 0..=1, or None while the total is unknown.
pub fn linear_progress(label: &str, progress: Option<f32>) -> impl Component<Response = ()> + '_ {
    component_view(move |ui| {
        let p = Palette::of(ui);
        progress_bar(label, progress.map_or(-1., |t| t.clamp(0., 1.)))
            .colors(p.primary, p.secondary_container)
            .show(ui);
    })
}

pub fn circular_progress(label: &str, progress: Option<f32>) -> impl Component<Response = ()> + '_ {
    component_view(move |ui| {
        let p = Palette::of(ui);
        if let Some(value) = progress {
            progress_ring(value, 40.)
                .label(label)
                .stroke(4.)
                .colors(p.primary, p.secondary_container)
                .show(ui);
        } else {
            spinner(40.).label(label).color(p.primary).show(ui);
        }
    })
}
