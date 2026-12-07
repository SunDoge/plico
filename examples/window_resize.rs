//! Fixed width through OS size constraints; optional custom-border edge selection.
use plico_desktop::{
    EffectPayload, EffectQueue, EffectRequest, WindowCommand, WindowOptions, WindowResizeEdges,
};
use plico_tree::prelude::*;

#[derive(Default)]
struct Demo {
    effects: EffectQueue,
}

impl TreeView for Demo {
    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.effects.pop()
    }

    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size_full().padding(24.).gap(16.).show(ui, |ui| {
            text("Vertical window resizing").font_size(22.).show(ui);
            text("Width stays at 480 logical pixels. Height can vary from 240 to 900.").show(ui);
            text("Drag the top or bottom edge. Corners also resize vertically.").show(ui);
            if button("Close").show(ui).clicked() {
                self.effects.push(EffectPayload::window(WindowCommand::Close));
            }
        });
    }
}

fn main() -> Result<(), plico_desktop::DesktopError> {
    let custom = std::env::var_os("PLICO_CUSTOM_DECORATIONS").is_some();
    plico_desktop::run_source(
        TreeSource::new(Demo::default()),
        WindowOptions::new()
            .title("Plico window resize constraints")
            .initial_inner_size(480, 420)
            .min_inner_size(480, 240)
            .max_inner_size(480, 900)
            .resize_edges(WindowResizeEdges::TOP | WindowResizeEdges::BOTTOM)
            .decorations(!custom),
    )
}
