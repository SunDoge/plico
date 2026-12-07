//! Trace fractional scroll geometry through retained glyph commands to pixels.
use plico::VirtualClock;
use plico_renderer::{
    FrameSource, GesturePhase, Modifiers, Point, Scene, TextContext, UiEvent, WheelDeltaMode,
    WheelEvent,
};
use plico_tree::prelude::*;
use std::{path::PathBuf, time::Duration};

struct Demo;
impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        scroll()
            .size(120., 100.)
            .background(Color::Literal(0x000000))
            .show(ui, |ui| {
                column()
                    .height(300.)
                    .shrink(0.)
                    .padding(20.)
                    .show(ui, |ui| {
                        text("H")
                            .font_family("Noto Sans")
                            .font_size(14.)
                            .color(Color::Literal(0xffffff))
                            .show(ui);
                    });
            });
    }
}

fn main() {
    let output = PathBuf::from("reports/retained-text-scroll");
    std::fs::create_dir_all(&output).unwrap();
    let clock = VirtualClock::default();
    let mut source = TreeSource::with_clock(Demo, clock.clone());
    let mut text = TextContext::new();
    text.load_font(std::fs::read("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf").unwrap());
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (120, 100), 1.)
        .unwrap();
    let mut records = Vec::new();
    let mut previous = [None, None];
    let mut previous_glyph_y = None;
    for tick in 0..33 {
        if tick > 0 {
            clock.advance(Duration::from_millis(4)).unwrap();
            assert!(
                source
                    .dispatch(
                        &mut text,
                        UiEvent::Wheel(WheelEvent {
                            position: Point { x: 40., y: 40. },
                            delta_x: 0.,
                            delta_y: 1. / 32.,
                            delta_mode: WheelDeltaMode::Pixel,
                            phase: GesturePhase::Changed,
                            modifiers: Modifiers::empty(),
                        })
                    )
                    .handled
            );
        }
        source
            .render_frame(&mut scene, &mut text, (120, 100), 1.)
            .unwrap();
        let flat = scene.flattened();
        let positions: Vec<_> = flat
            .commands
            .iter()
            .filter_map(|command| {
                let plico_renderer::PaintCommand::GlyphRun {
                    transform,
                    glyphs,
                    hint,
                    ..
                } = command
                else {
                    return None;
                };
                let glyph = glyphs.first()?;
                let p = *transform * kurbo::Point::new(glyph.x.into(), glyph.y.into());
                Some((p.x, p.y, *hint))
            })
            .collect();
        assert_eq!(positions.len(), 1);
        if let Some(y) = previous_glyph_y {
            let delta: f64 = y - positions[0].1;
            assert!(
                (delta - 1. / 32.).abs() < 0.001,
                "unexpected glyph step: {delta}"
            );
            assert_eq!(source.tree.last_layout_runs(), 0);
        }
        previous_glyph_y = Some(positions[0].1);
        for (index, mode, hinted) in [(0, "hint", true), (1, "nohint", false)] {
            let mut paint_scene = flat.clone();
            if !hinted {
                for command in paint_scene.commands.iter_mut() {
                    if let plico_renderer::PaintCommand::GlyphRun { hint, .. } = command {
                        *hint = false;
                    }
                }
            }
            let path = output.join(format!("{mode}-{tick:02}.png"));
            let image =
                plico_shell::renderer::render_to_image(&paint_scene, 120, 100, source.base_color())
                    .unwrap();
            image.save(path).unwrap();
            let mut pixels = Vec::new();
            let (mut mass, mut moment) = (0_u64, 0_u64);
            for y in 10..55 {
                for x in 10..50 {
                    let value = image.get_pixel(x, y).0[0];
                    pixels.push(value);
                    mass += u64::from(value);
                    moment += u64::from(value) * u64::from(y);
                }
            }
            assert!(mass > 0);
            records.push(serde_json::json!({"tick": tick, "time_ms": tick*4,
            "glyph_y": positions[0].1, "hint": hinted, "mode": mode,
            "pixel_centroid_y": moment as f64 / mass as f64,
            "same_pixels_as_previous": previous[index].as_ref().map(|v| v == &pixels),
            "layout_runs": source.tree.last_layout_runs()}));
            previous[index] = Some(pixels);
        }
    }
    std::fs::write(
        output.join("measurements.json"),
        serde_json::to_vec_pretty(&records).unwrap(),
    )
    .unwrap();
    println!("{}", output.display());
}
