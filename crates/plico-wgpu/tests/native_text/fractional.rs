use super::{FrameSource, Renderer, Scene, configured_text, wheel_events};
use plico_renderer::{Point, WheelDeltaMode};
use plico_tree::{TreeSource, prelude::*, widgets::TextWidget};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Placement {
    Translate,
    Absolute,
    Padding,
    Scroll,
    Wheel,
}

struct Digit(Placement, f32);

impl TreeView for Digit {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        let digit = |ui: &mut Ui<'_>| {
            text("8").wrap(false).font_size(36.).weight(600).color(Color::Literal(0xffffff)).show(ui);
        };
        column().size(96., 96.).background(Color::Literal(0)).clip(true).show(ui, |ui| match self.0 {
            Placement::Translate => {
                column().absolute(0., 24.).translate(0., -self.1).show(ui, digit);
            }
            Placement::Absolute => {
                column().absolute(0., 24. - self.1).show(ui, digit);
            }
            Placement::Padding => {
                column().padding_top(24. - self.1).show(ui, digit);
            }
            Placement::Scroll | Placement::Wheel => {
                let mut viewport = scroll().size(96., 96.);
                if self.0 == Placement::Scroll {
                    viewport = viewport.scroll_to(self.1);
                }
                viewport.show(ui, |ui| {
                    column().height(250.).padding_top(24.).show(ui, digit);
                });
            }
        });
    }
}

// Measure actual ink, excluding the scrollbar on the right.
fn ink_center(pixels: &[u8], side: usize) -> f64 {
    let mut sum = 0.;
    let mut weighted = 0.;
    for (y, row) in pixels.chunks_exact(side * 4).enumerate() {
        let ink = row
            .chunks_exact(4)
            .take(side / 2)
            .map(|pixel| f64::from(pixel[0]))
            .sum::<f64>();
        sum += ink;
        weighted += y as f64 * ink;
    }
    weighted / sum
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn fractional_digit_motion_matches_geometry_and_returns_to_rest() {
    use self::Placement::*;
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    for (scale, width) in [(1., 96.), (1.75, 96.), (1.75, 96.25)] {
        for mode in [Translate, Absolute, Padding, Scroll, Wheel] {
            let mut source =
                TreeSource::with_clock(Digit(mode, 0.), plico::VirtualClock::default());
            let mut text = configured_text(&mut renderer, scale);
            let mut scene = Scene::new();
            let side = (96. * scale) as u32;
            let mut initial = None;
            let mut previous = 0.;
            for step in (0..=8).chain((0..8).rev()) {
                let shift = f64::from(step) * 0.25;
                if mode != Wheel {
                    source.update(|view| view.1 = (shift / scale) as f32);
                } else if initial.is_some() {
                    let event = wheel_events::scroll(
                        Point { x: 12., y: 32. },
                        [0., (shift - previous) / scale],
                        WheelDeltaMode::Pixel,
                    );
                    assert!(source.handle_event(event).handled);
                }
                previous = shift;
                source
                    .render_logical_frame(&mut scene, &mut text, (width, 96.), scale)
                    .unwrap();
                let tree = &source.tree;
                let id = tree
                    .find_widget::<TextWidget>(|w| w.content == "8")
                    .unwrap();
                let y = tree.rect_of(id).unwrap().y0 * scale;
                let pixels = renderer
                    .render_scene(&scene, [side; 2], [0., 0., 0., 1.], true)
                    .unwrap();
                let ink = ink_center(&pixels, side as usize);
                let (start, center) = *initial.get_or_insert((y, ink));
                for (kind, delta) in [("layout", start - y), ("ink", center - ink)] {
                    assert!(
                        (delta - shift).abs() < 0.06,
                        "{mode:?} scale={scale} width={width} {kind} expected {shift} got {delta}"
                    );
                }
            }
        }
    }
}
