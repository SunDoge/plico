//! The MyGO / Loading.dev catalogue rendered through the retained vector canvas.

use plico::{drawing::Drawing, widgets::loading::LoadingClock};
use plico_renderer::SemanticRole;

use crate::{
    Ui,
    widgets::{CanvasFrame, canvas},
};

pub use plico::widgets::{LoadingKind, LoadingOptions};

#[derive(Clone, Copy, PartialEq)]
struct Loader {
    kind: LoadingKind,
    options: LoadingOptions,
    clock: LoadingClock,
}

fn paint(state: &Loader, frame: CanvasFrame, drawing: &mut Drawing) -> bool {
    state.kind.draw_into(
        f64::from(frame.size.width),
        f64::from(frame.size.height),
        state.clock.elapsed(frame.now),
        frame.reduce_motion,
        state.options,
        drawing,
    );
    !state.options.paused
}

/// An indeterminate loading indicator backed by a named vector canvas.
#[must_use = "call .show(ui) to render"]
pub struct LoadingIndicator<'a> {
    kind: LoadingKind,
    label: &'a str,
    options: LoadingOptions,
}

impl LoadingIndicator<'_> {
    pub fn options(mut self, options: LoadingOptions) -> Self {
        self.options = options;
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) {
        let now = ui.now();
        ui.local(
            || LoadingClock::new(now),
            |clock, ui| {
                clock.set_paused(now, self.options.paused);
                let height = self.options.height();
                let state = Loader {
                    kind: self.kind,
                    options: self.options,
                    clock: *clock,
                };
                canvas(state, paint)
                    .size(height * self.kind.aspect() as f32, height)
                    .shrink(0.)
                    .named_semantics(SemanticRole::ProgressBar, self.label)
                    .show(ui);
            },
        );
    }
}

pub fn loading_indicator(kind: LoadingKind, label: &str) -> LoadingIndicator<'_> {
    LoadingIndicator {
        kind,
        label,
        options: LoadingOptions::default(),
    }
}
