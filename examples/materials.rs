//! Framework-only material demo: cargo run --example materials
use plico_tree::prelude::*;

#[derive(Default)]
struct Demo {
    opaque: bool,
    reduce_motion: bool,
}

impl TreeView for Demo {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().position(Position::Relative).size_full().background(Color::Literal(0xd4e4ed)).padding(48.).gap(24.)
            .show(ui, |ui| {
                for (x, y, color) in [
                    (24., 96., 0xf3b693),
                    (260., 160., 0x74b9d9),
                    (520., 48., 0xa9c6af),
                ] {
                    box_().key(color as u64).absolute(x, y).size(300., 300.).radius(150.)
                        .background(Color::Literal(color)).show(ui);
                }
                let glass = LiquidGlass {
                    enabled: !self.opaque,
                    reduce_motion: self.reduce_motion,
                    ..LiquidGlass::lens()
                };
                column().width(500.).padding(28.).gap(18.).radius(24.).material(glass).elevation(Elevation::OVERLAY)
                    .show(ui, |ui| {
                        text("Plico materials").font_size(30.).weight(700).show(ui);
                        text("Curved glass, sharp foreground and layered shadows.").show(ui);
                        switch("Opaque fallback", &mut self.opaque).show(ui);
                        switch("Reduce motion", &mut self.reduce_motion).show(ui);
                        button("Glass button").material(glass).show(ui);
                    });
            });
    }
}

fn main() -> Result<(), plico_desktop::DesktopError> {
    plico_desktop::run_source(
        TreeSource::new(Demo::default()),
        plico_desktop::WindowOptions::new().title("Plico materials"),
    )
}
