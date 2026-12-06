#![cfg(all(feature = "wgpu", target_os = "linux"))]
use plico::prelude::*;
use plico_desktop::{CaptureOptions, CaptureSession, HostView, PreviewScenario, capture};
use plico_renderer::{FrameSource, TextContext, layout::PlacedNode};
use std::{cell::Cell, rc::Rc};

#[derive(Default, serde::Deserialize)]
struct Fixture {
    count: u32,
}
struct Demo {
    count: u32,
    observed: Rc<Cell<(u32, u128)>>,
}
impl HostView for Demo {
    fn set_frame_time(&mut self, time: plico::FrameTime) {
        self.observed.set((self.count, time.now.as_millis()));
    }
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        column(cx).padding(12).gap(8).children(|cx| {
            text!(cx, "Count {} · 日本語", self.count);
            if button(cx).text("Increment").clicked() {
                self.count += 1;
            }
        });
    }
}
#[test]
#[ignore = "requires system fonts and a working wgpu adapter"]
fn wgpu_preview_replays_seeded_actions_and_virtual_clock_repeatably() {
    let json = r#"{"state":{"count":4},"steps":[{"after_ms":10,"command":{"action":"click","role":"button","label":"Increment"}}],"time_ms":200,"viewport":{"width":320,"height":240,"scale":1.5}}"#;
    let render = || {
        let observed = Rc::new(Cell::new((0, 0)));
        let scenario: PreviewScenario<Fixture> = serde_json::from_str(json).unwrap();
        let image = scenario
            .render(|state| Demo {
                count: state.count,
                observed: observed.clone(),
            })
            .unwrap();
        assert_eq!(observed.get(), (5, 210));
        assert_eq!((image.width(), image.height()), (480, 360));
        assert!(
            image
                .rgba()
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[..3] != [0, 0, 0])
        );
        image
    };
    assert_eq!(render(), render());
}
struct Empty;
impl FrameSource for Empty {
    fn build_frame(&mut self, _: &mut TextContext, _: u32, _: u32) -> Vec<PlacedNode> {
        Vec::new()
    }
    // This fixture tests the renderer clear itself; the default FrameSource
    // painter also emits a background rectangle, so intentionally emit no scene.
    fn paint_scene(
        &mut self,
        _: &mut plico_renderer::Scene,
        _: &[PlacedNode],
        _: &mut TextContext,
        _: (u32, u32),
        _: f64,
    ) {
    }
    fn base_color(&self) -> peniko::Color {
        peniko::Color::from_rgba8(255, 0, 0, 128)
    }
}
#[test]
#[ignore = "requires a working wgpu adapter"]
fn wgpu_capture_preserves_premultiplied_pixels_and_writes_straight_alpha_png() {
    let image = capture(
        &mut Empty,
        CaptureOptions {
            scale: 1.25,
            ..CaptureOptions::new(80, 40)
        },
    )
    .unwrap();
    assert_eq!((image.width(), image.height()), (100, 50));
    assert!(
        image
            .rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| *pixel == [128, 0, 0, 128])
    );
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("preview.png");
    image.write_png(&path).unwrap();
    let decoded = image::open(path).unwrap().to_rgba8();
    assert!(decoded.pixels().all(|pixel| pixel.0 == [255, 0, 0, 128]));
}
#[test]
fn capture_rejects_invalid_size_without_silent_fallback() {
    let mut session = CaptureSession::default();
    assert!(
        session
            .render(&mut Empty, CaptureOptions::new(0, 40))
            .is_err()
    );
    assert!(session.adapter_name().is_none());
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn capture_session_reuses_resources_across_fractional_scales_and_invalid_input() {
    let mut session = CaptureSession::default();
    let options = CaptureOptions::new(80, 40);
    let first = session.render(&mut Empty, options).unwrap();
    let scaled = session
        .render(
            &mut Empty,
            CaptureOptions {
                scale: 1.5,
                ..options
            },
        )
        .unwrap();
    assert_eq!((scaled.width(), scaled.height()), (120, 60));
    assert!(
        session
            .render(
                &mut Empty,
                CaptureOptions {
                    scale: f64::NAN,
                    ..options
                }
            )
            .is_err()
    );
    assert_eq!(session.render(&mut Empty, options).unwrap(), first);
    assert!(session.last_frame_budget().is_some());
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn wgpu_preview_captures_a_hosted_image_canvas_with_the_same_backend() {
    use plico_renderer::{
        image::RasterImage,
        image_canvas::{ImageCanvas, ImageCanvasState},
    };
    use std::sync::Arc;
    struct Canvas;
    impl HostView for Canvas {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).key("canvas").width(100.).height(100.).end();
        }
    }
    let scenario: PreviewScenario<()> =
        serde_json::from_str(r#"{"viewport":{"width":100,"height":100,"scale":1.25}}"#).unwrap();
    let image = scenario
        .render_source(|(), clock| {
            let state = ImageCanvasState::default();
            state.set_document(
                Some(Arc::new(RasterImage::from_rgba(
                    image::RgbaImage::from_pixel(4, 4, image::Rgba([0, 255, 0, 255])),
                ))),
                vec![],
            );
            plico_desktop::SurfaceSource::with_clock(
                Canvas,
                ImageCanvas::new(state),
                "canvas",
                clock,
            )
        })
        .unwrap();
    assert_eq!((image.width(), image.height()), (125, 125));
    assert!(image.rgba().as_chunks::<4>().0.contains(&[0, 255, 0, 255]));
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn hosted_scene_fragments_match_full_paint_pixels() {
    use plico_desktop::SurfaceSource;
    use plico_renderer::{
        GesturePhase, PaintContext, Point, Scene, UiEvent, WheelDeltaMode, WheelEvent, Widget,
        WidgetRasterImage,
    };

    struct Board(u64);
    impl HostView for Board {
        #[component]
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx)
                .width(216)
                .height(160)
                .padding(7)
                .clip(true)
                .radius(15.)
                .opacity(0.8)
                .background(Color::Surface)
                .children(|cx| {
                    for key in 0..70_u64 {
                        if key == 8 {
                            column(cx)
                                .key("picture")
                                .width(188)
                                .height(80)
                                .shrink(0.)
                                .clip(true)
                                .radius(12.)
                                .end();
                            row(cx)
                                .width(188)
                                .height(28)
                                .gap(8)
                                .shrink(0.)
                                .children(|cx| {
                                    for pane in 0..2_u64 {
                                        column(cx)
                                            .key(pane)
                                            .width(90)
                                            .height(28)
                                            .scroll_y(true)
                                            .children(|cx| {
                                                for stripe in 0..5_u64 {
                                                    column(cx)
                                                        .key(stripe)
                                                        .height(16)
                                                        .shrink(0.)
                                                        .background(Color::Literal(
                                                            0x29ac9c
                                                                + ((stripe + pane) as u32
                                                                    * 0x180000),
                                                        ))
                                                        .end();
                                                }
                                            });
                                    }
                                });
                        }
                        row(cx).key(key).height(5).shrink(0.).children(|cx| {
                            column(cx)
                                .width(112)
                                .height(4)
                                .background(Color::Literal(if key == self.0 {
                                    0xe0a05d
                                } else {
                                    0xbac0e3
                                }))
                                .end();
                        });
                    }
                });
        }
    }
    struct Picture(WidgetRasterImage);
    impl Widget for Picture {
        fn paint(&mut self, cx: &mut PaintContext<'_>) {
            cx.draw_raster_image(&self.0);
        }
    }
    let picture =
        |color| WidgetRasterImage::from_bitmap(&plico::Bitmap::from_rgba(1, 1, color).unwrap());
    let size = (216, 160);
    let scale = 1.5;
    let physical = [324, 240];
    let mut source =
        SurfaceSource::new(Board(0), Picture(picture(vec![255, 0, 0, 255])), "picture");
    source.source.set_reduced_motion(true);
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut retained = Scene::new();
    let mut full = Scene::new();
    let mut text = TextContext::new();
    let mut previous = None;
    for (selected, color, delta) in [
        (3, vec![255, 0, 0, 255], 4.),
        (6, vec![0, 112, 255, 166], -4.),
    ] {
        source.widget.0 = picture(color);
        for _ in 0..3 {
            source
                .render_frame(&mut retained, &mut text, size, scale)
                .unwrap();
        }
        source.source.update(|view| view.0 = selected - 1);
        source
            .render_frame(&mut retained, &mut text, size, scale)
            .unwrap();
        let stats = source.source.frame_diagnostics().backend;
        assert_eq!(stats.layout_runs, 0);
        assert_eq!(stats.placed_node_clones, 2);
        assert!(stats.scene_parts_reused > 0);
        source.source.update(|view| view.0 = selected);
        for x in [32., 132.] {
            let event = UiEvent::Wheel(WheelEvent {
                position: Point { x, y: 140. },
                delta_x: 0.,
                delta_y: delta,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: Default::default(),
            });
            assert!(source.handle_event(event).handled);
        }
        source
            .render_frame(&mut retained, &mut text, size, scale)
            .unwrap();
        assert_eq!(source.source.frame_diagnostics().backend.flatten_patches, 2);
        assert!(source.source.frame_diagnostics().backend.scene_parts_reused > 0);
        assert!(retained.scroll_paint().is_some());
        let nodes = source.try_build_frame(&mut text, size.0, size.1).unwrap();
        source.paint_scene(&mut full, &nodes, &mut text, size, scale);
        let expected = renderer
            .render_scene(&full, physical, [0.; 4], true)
            .unwrap();
        let actual = renderer
            .render_scene(&retained, physical, [0.; 4], true)
            .unwrap();
        assert_eq!(actual, expected);
        if let Some(previous) = &previous {
            assert_ne!(&actual, previous);
        }
        previous = Some(actual);
    }
}
