//! Write the middle frame of a layered Plico composition to timeline.png.
use plico_render::{Composition, layer, still};
use plico_tree::prelude::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut comp = Composition::new(480, 270, 48, |cx, frame| {
        let tint = frame.interpolate_color(
            *cx.theme(),
            &[0., 47.],
            &[Color::Literal(0x182548), Color::Literal(0x52447c)],
        );
        layer().background(tint).show(cx, |_| {});
        frame.sequence(cx, 8, 32, |cx, local| {
            let opacity = local.interpolate(&[0., 6., 25., 31.], &[0., 1., 1., 0.]) as f32;
            layer()
                .align(Align::Center)
                .justify(Justify::Center)
                .opacity(opacity)
                .show(cx, |cx| {
                    text("Plico")
                        .font_size(48.)
                        .color(Color::Literal(0xffffff))
                        .show(cx);
                });
        });
    })
    .fps(24.);
    still(&mut comp, 24)?.write_png("timeline.png")?;
    Ok(())
}
