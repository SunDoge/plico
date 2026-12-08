#![cfg(feature = "wgpu")]
#[path = "../../../tests/support/wheel.rs"]
mod wheel_events;
use plico_renderer::{FrameSource, Point, Scene, TextContext, WheelDeltaMode};
use plico_tree::{NodeId, TreeSource, prelude::*};

#[derive(Default)]
struct ScrollGlass {
    glass: bool,
    first: Option<NodeId>,
}

impl TreeView for ScrollGlass {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column()
            .size(200., 160.)
            .background(Color::Literal(0xe2e8ec))
            .show(ui, |ui| {
                scroll()
                    .absolute(24., 24.)
                    .size(120., 100.)
                    .radius(16.)
                    .padding(8.)
                    .gap(10.)
                    .background(Color::Panel)
                    .show(ui, |ui| {
                        for index in 0..8 {
                            let tile = column().key(index).size(100., 40.).shrink(0.).radius(18.);
                            let tile = if self.glass {
                                tile.material(LiquidGlass::default())
                                    .elevation(Elevation::CONTROL)
                                    .opacity(0.8)
                            } else {
                                tile
                            };
                            let (id, _) = tile.show_id(ui, |_| {});
                            if index == 0 {
                                self.first = Some(id);
                            }
                        }
                    });
            });
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn scrolling_glass_and_shadows_cannot_escape_the_scrollport_at_multiple_scales() {
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    for scale in [1., 1.5, 2.] {
        let mut source =
            TreeSource::with_clock(ScrollGlass::default(), plico::VirtualClock::default());
        let mut text = TextContext::new();
        let size = [(200. * scale) as u32, (160. * scale) as u32];
        let mut scene = Scene::new();
        source
            .render_frame(&mut scene, &mut text, (200, 160), scale)
            .unwrap();
        let baseline = renderer.render_scene(&scene, size, [0.; 4], false).unwrap();
        let first = source.view().first.unwrap();
        let initial_y = source.tree.rect_of(first).unwrap().y0;
        source.update(|view| view.glass = true);
        for delta in [0., -30., -70., 40., -200., 200.] {
            source.prepare_for_event(&mut text).unwrap();
            source.handle_event(wheel_events::scroll(
                Point { x: 60., y: 60. },
                [0., delta],
                WheelDeltaMode::Pixel,
            ));
            source
                .render_frame(&mut scene, &mut text, (200, 160), scale)
                .unwrap();
            let actual = renderer.render_scene(&scene, size, [0.; 4], false).unwrap();
            if delta == 0. {
                assert_ne!(actual, baseline, "glass was not drawn");
            }
            for y in 0..size[1] {
                for x in 0..size[0] {
                    let lx = (x as f64 + 0.5) / scale;
                    let ly = (y as f64 + 0.5) / scale;
                    let outside = lx < 24. || lx >= 144. || ly < 24. || ly >= 124.;
                    let corner = (lx - 24.).min(144. - lx) < 3. && (ly - 24.).min(124. - ly) < 3.;
                    if outside || corner {
                        let index = ((y * size[0] + x) * 4) as usize;
                        assert_eq!(
                            &actual[index..index + 4],
                            &baseline[index..index + 4],
                            "escaped scrollport: scale={scale} delta={delta} at ({lx},{ly})"
                        );
                    }
                }
            }
        }
        assert!(source.tree.rect_of(first).unwrap().y0 < initial_y);
    }
}
