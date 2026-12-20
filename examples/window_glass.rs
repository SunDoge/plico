//! Native blur underneath scene-backed glass. Run with cargo run --example window_glass.
use plico_desktop::{WindowBackground, WindowOptions};
use plico_tree::prelude::*;

struct Mixer {
    level: f64,
    opaque: bool,
}

impl TreeView for Mixer {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        let opaque = self.opaque || ui.display_preferences().reduce_transparency;
        let pane = LiquidGlass {
            enabled: !opaque,
            ..LiquidGlass::window()
        };
        column().size_full().align(Align::Center).justify(Justify::Center).background(
            ui.theme().with_alpha(Color::Surface, if opaque { 1. } else { 0.16 })).show(ui, |ui| {
                column().width(352.).padding(24.).gap(18.).radius(26.).material(pane).show(ui, |ui| {
                    row().width_full().align(Align::Center).justify(Justify::SpaceBetween).show(ui, |ui| {
                        text("Output volume").weight(600).font_size(18.).show(ui);
                        text_fmt(format_args!("{:.0}%", self.level)).weight(600).show(ui);
                    });
                    liquid::glass_slider(ui, "Volume", &mut self.level, 0.0..=100., 1., 304.);
                    switch("Opaque background", &mut self.opaque).show(ui);
                });
            });
    }
}

fn main() -> Result<(), plico_desktop::DesktopError> {
    plico_desktop::run_tree_with_services(
        Mixer {
            level: 60.,
            opaque: false,
        },
        WindowOptions::new()
            .title("Plico · Window glass")
            .initial_inner_size(480, 300)
            .min_inner_size(380, 220)
            .background(WindowBackground::Blurred),
        plico_desktop::DesktopServices::interactive(),
    )
}
