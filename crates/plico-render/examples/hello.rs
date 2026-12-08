use plico_render::{Composition, VideoOptions};
use plico_tree::prelude::*;

fn main() -> Result<(), plico_render::Error> {
    let mut composition = Composition::new(1280, 720, 90, |ui, frame| {
        column()
            .size_full()
            .align(Align::Center)
            .justify(Justify::Center)
            .show(ui, |ui| {
                text("Hello from Plico")
                    .font_size(64.)
                    .opacity(frame.interpolate(&[0., 20.], &[0., 1.]) as f32)
                    .show(ui);
            });
    })
    .fps(30.)
    .scale(2.);

    plico_render::video(&mut composition, "hello.mp4", VideoOptions::default())
}
