#![cfg(feature = "wgpu")]

#[path = "split-scroll-scene/profile.rs"]
mod profile;
#[path = "../../../tests/support/wheel.rs"]
mod wheel;

use plico::VirtualClock;
use plico_renderer::{FrameSource, PaintCommand, Point, Scene, TextContext, WheelDeltaMode};
use plico_tree::{TreeSource, prelude::*};
use std::time::Duration;

struct Panes {
    alternate: bool,
    widths: [f32; 2],
    height: f32,
    rows: [usize; 2],
}

impl Default for Panes {
    fn default() -> Self {
        Self {
            alternate: false,
            widths: [180., 190.],
            height: 150.,
            rows: [12, 40],
        }
    }
}

impl TreeView for Panes {
    fn show(&mut self, ui: &mut Ui<'_>) {
        row()
            .size(self.widths.iter().sum::<f32>() + 40., self.height + 10.)
            .gap(12.)
            .show(ui, |ui| {
                scroll().size(self.widths[0], self.height).show(ui, |ui| {
                    for row in 0..self.rows[0] {
                        column()
                            .key(row)
                            .height(28.)
                            .shrink(0.)
                            .background(Color::Panel)
                            .show(ui, |ui| {
                                text(format!("Queue {row}")).show(ui);
                            });
                    }
                });
                let background = if self.alternate {
                    Color::Accent
                } else {
                    Color::Panel
                };
                column()
                    .size(self.widths[1], self.height)
                    .clip(true)
                    .radius(8.)
                    .show(ui, |ui| {
                        for row in 0..self.rows[1] {
                            column()
                                .key(row)
                                .height(27.)
                                .shrink(0.)
                                .background(background)
                                .show(ui, |ui| {
                                    text(format!("History {row}")).show(ui);
                                });
                        }
                    });
            });
    }
}

fn sidebar_fragment(scene: &Scene, x_offset: f64) -> Option<&Scene> {
    scene.commands.iter().find_map(|command| {
        let PaintCommand::Fragment { scene, transform } = command else {
            return None;
        };
        let [_, _, _, _, x, _] = transform.as_coeffs();
        if x == x_offset {
            Some(scene)
        } else {
            sidebar_fragment(scene, x_offset - x)
        }
    })
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn cached_sidebar_matches_full_scene_through_scroll_and_invalidation() {
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut oracle = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    for scale in [1., 1.5] {
        let clock = VirtualClock::default();
        let bg = peniko::Color::WHITE;
        let mut source =
            TreeSource::with_clock(Panes::default(), clock.clone()).with_background(bg);
        let mut text = TextContext::new();
        let mut actual = Scene::new();
        source
            .render_frame(&mut actual, &mut text, (440, 240), scale)
            .unwrap();
        let sidebar_x = f64::from(source.view().widths[0] + 12.);
        let mut previous_sidebar = sidebar_fragment(&actual, sidebar_x).unwrap().clone();
        for step in 0..7 {
            clock.advance(Duration::from_millis(16)).unwrap();
            if step == 3 {
                source.update(|panes| panes.alternate = true);
            }
            let width = if step < 5 { 440 } else { 450 };
            assert!(
                source
                    .handle_event(wheel::scroll(
                        Point { x: 70., y: 60. },
                        [0., 12.],
                        WheelDeltaMode::Pixel,
                    ))
                    .handled
            );
            source
                .render_frame(&mut actual, &mut text, (width, 240), scale)
                .unwrap();
            let size = [(f64::from(width) * scale) as u32, (240. * scale) as u32];
            let cached = renderer.render_scene(&actual, size, [1.; 4], true).unwrap();
            let full = oracle
                .render_scene(&actual.flattened(), size, [1.; 4], false)
                .unwrap();
            assert!(cached == full, "step={step}, scale={scale}");
            if matches!(step, 1 | 2) {
                assert!(
                    previous_sidebar
                        .shares_commands_with(sidebar_fragment(&actual, sidebar_x).unwrap())
                );
                assert!(actual.project_scroll_paint().is_some());
            }
            if step == 3 {
                assert!(
                    !previous_sidebar
                        .shares_commands_with(sidebar_fragment(&actual, sidebar_x).unwrap())
                );
            }
            previous_sidebar = sidebar_fragment(&actual, sidebar_x).unwrap().clone();
        }
    }
}
