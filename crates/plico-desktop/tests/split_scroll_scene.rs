#![cfg(feature = "wgpu")]

#[path = "split-scroll-scene/profile.rs"]
mod profile;
#[path = "../../../tests/support/wheel.rs"]
mod wheel;

use plico::{VirtualClock, prelude::*};
use plico_desktop::{HostView, Source};
use plico_renderer::{FrameSource, Point, Scene, TextContext, WheelDeltaMode};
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

impl HostView for Panes {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        row(cx)
            .width(self.widths[0] + self.widths[1] + 40.)
            .height(self.height + 10.)
            .gap(12)
            + |cx| {
                column(cx)
                    .width(self.widths[0])
                    .height(self.height)
                    .scroll_y(true)
                    + |cx| {
                        for row in 0..self.rows[0] {
                            column(cx)
                                .key(row)
                                .height(28.)
                                .shrink(0.)
                                .background(Color::Panel)
                                + |cx| {
                                    text!(cx, "Queue {row}");
                                };
                        }
                    };
                column(cx)
                    .width(self.widths[1])
                    .height(self.height)
                    .clip(true)
                    .radius(8.)
                    + |cx| {
                        for row in 0..self.rows[1] {
                            column(cx).key(row).height(27.).shrink(0.).background(
                                if self.alternate {
                                    Color::Accent
                                } else {
                                    Color::Panel
                                },
                            ) + |cx| {
                                text!(cx, "History {row}");
                            };
                        }
                    };
            };
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn cached_sidebar_matches_full_scene_through_scroll_and_invalidation() {
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut oracle = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    for scale in [1., 1.5] {
        let clock = VirtualClock::default();
        let bg = peniko::Color::WHITE;
        let mut source = Source::with_clock(Panes::default(), clock.clone()).with_background(bg);
        let mut text = TextContext::new();
        let (mut actual, mut expected) = (Scene::new(), Scene::new());
        source
            .render_frame(&mut actual, &mut text, (440, 240), scale)
            .unwrap();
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
            plico_renderer::scene::build_presented_scene_scaled_layers(
                &mut expected,
                &[source.placed_nodes()],
                &mut text,
                width,
                240,
                bg,
                scale,
            );
            let size = [(f64::from(width) * scale) as u32, (240. * scale) as u32];
            let cached = renderer.render_scene(&actual, size, [1.; 4], true).unwrap();
            let full = oracle
                .render_scene(&expected, size, [1.; 4], false)
                .unwrap();
            assert!(cached == full, "step={step}, scale={scale}");
            if matches!(step, 1 | 2) {
                assert!(source.frame_diagnostics().backend.scene_parts_reused > 0);
                assert!(actual.scroll_paint().is_some());
            }
        }
    }
}
