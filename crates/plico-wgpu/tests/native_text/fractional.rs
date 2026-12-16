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
            .as_chunks::<4>()
            .0
            .iter()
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

#[test]
#[ignore = "requires a working wgpu adapter"]
fn flip_replays_cached_ink_at_subpixel_positions_without_layout() {
    use std::time::Duration;
    struct View(f32);
    impl TreeView for View {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column()
                .size(96., 96.)
                .background(Color::Literal(0))
                .show(ui, |ui| {
                    box_().height(self.0).show(ui);
                    column()
                        .animate_layout(Animation::tween(
                            Duration::from_millis(280),
                            Easing::Linear,
                        ))
                        .show(ui, |ui| {
                            text("8")
                                .wrap(false)
                                .font_size(36.)
                                .weight(600)
                                .color(Color::Literal(0xffffff))
                                .show(ui);
                        });
                });
        }
    }

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let clock = plico::VirtualClock::default();
    let mut source = TreeSource::with_clock(View(12.), clock.clone());
    let mut text = configured_text(&mut renderer, 1.75);
    let mut scene = Scene::new();
    let mut center = None;
    for step in -1..=28 {
        if step == 0 {
            source.update(|v| v.0 = 16.);
        } else if step > 0 {
            clock.advance(Duration::from_millis(10)).unwrap();
        }
        source
            .render_logical_frame(&mut scene, &mut text, (96., 96.), 1.75)
            .unwrap();
        if step > 0 {
            assert_eq!(source.tree.last_layout_runs(), 0);
        }
        let image = renderer
            .render_scene(&scene, [168; 2], [0., 0., 0., 1.], true)
            .unwrap();
        let y = ink_center(&image, 168);
        let start = *center.get_or_insert(y);
        let expected = f64::from(step.max(0)) * 0.25;
        assert!(
            (y - start - expected).abs() < 0.06,
            "frame {step}: {} vs {expected}",
            y - start
        );
    }
    assert!(!source.has_anim());
}
