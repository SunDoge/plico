#![cfg(all(feature = "wgpu", target_os = "linux"))]
use plico_desktop::{CaptureOptions, CaptureSession, PreviewScenario, capture};
use plico_renderer::{FrameSource, TextContext};
use plico_tree::prelude::{TreeSource, TreeView, Ui, button, column, hosted, text};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Default, serde::Deserialize)]
struct Fixture {
    count: u32,
}
struct Demo {
    count: u32,
    observed: Rc<Cell<(u32, u128)>>,
}
impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.observed.set((self.count, ui.now().as_millis()));
        ui.request_animation_frame();
        column().padding(12.).gap(8.).show(ui, |ui| {
            text(format!("Count {} · 日本語", self.count)).show(ui);
            if button("Increment").show(ui).clicked() {
                self.count += 1;
                ui.request_rebuild();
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
            .render_tree(|state| Demo {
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
    // This fixture tests the renderer clear itself; the default FrameSource
    // painter also emits a background rectangle, so intentionally emit no scene.
    fn paint_scene(
        &mut self,
        _: &mut plico_renderer::Scene,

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
    struct Canvas(Rc<RefCell<ImageCanvas>>);
    impl TreeView for Canvas {
        fn show(&mut self, ui: &mut Ui<'_>) {
            hosted(&self.0).width(100.).height(100.).show(ui);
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
            TreeSource::with_clock(
                Canvas(Rc::new(RefCell::new(ImageCanvas::new(state)))),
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
    use plico::{DisplayPreferences, VirtualClock};
    use plico_renderer::{
        GesturePhase, PaintCommand, PaintContext, Point, Scene, UiEvent, WheelDeltaMode,
        WheelEvent, Widget, WidgetRasterImage,
    };
    use plico_tree::prelude::{Color, box_, row, scroll};

    struct Board {
        picture: Rc<RefCell<Picture>>,
        picture_revision: u64,
        selected: u64,
    }

    impl TreeView for Board {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column()
                .size(216., 160.)
                .padding(7.)
                .clip(true)
                .radius(15.)
                .opacity(0.8)
                .background(Color::Surface)
                .show(ui, |ui| {
                    for key in 0..70_u64 {
                        if key == 8 {
                            hosted(&self.picture)
                                .key("picture")
                                .revision(self.picture_revision)
                                .size(188., 80.)
                                .shrink(0.)
                                .clip(true)
                                .radius(12.)
                                .show(ui);
                            row().size(188., 28.).gap(8.).shrink(0.).show(ui, |ui| {
                                for pane in 0..2_u64 {
                                    scroll().key(pane).size(90., 28.).show(ui, |ui| {
                                        for stripe in 0..5_u64 {
                                            let color =
                                                0x29ac9c + ((stripe + pane) as u32 * 0x180000);
                                            box_()
                                                .key(stripe)
                                                .height(16.)
                                                .shrink(0.)
                                                .background(Color::Literal(color))
                                                .show(ui);
                                        }
                                    });
                                }
                            });
                        }
                        row().key(key).height(5.).shrink(0.).show(ui, |ui| {
                            let color = if key == self.selected {
                                0xe0a05d
                            } else {
                                0xbac0e3
                            };
                            box_()
                                .size(112., 4.)
                                .background(Color::Literal(color))
                                .show(ui);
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

    fn picture(color: [u8; 4]) -> WidgetRasterImage {
        WidgetRasterImage::from_bitmap(&plico::Bitmap::from_rgba(1, 1, color.to_vec()).unwrap())
    }

    fn source(selected: u64, color: [u8; 4]) -> TreeSource<Board> {
        let mut source = TreeSource::with_clock(
            Board {
                picture: Rc::new(RefCell::new(Picture(picture(color)))),
                picture_revision: 0,
                selected,
            },
            VirtualClock::default(),
        );
        source.tree.set_display_preferences(DisplayPreferences {
            reduce_motion: true,
            ..DisplayPreferences::default()
        });
        source
    }

    fn scroll_pair(source: &mut TreeSource<Board>, delta: f64) {
        for x in [32., 132.] {
            let response = source.handle_event(UiEvent::Wheel(WheelEvent {
                position: Point { x, y: 140. },
                delta_x: 0.,
                delta_y: delta,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: Default::default(),
            }));
            assert!(response.handled);
        }
    }

    fn stripe_y(scene: &Scene, red: u8) -> f64 {
        let color = peniko::Color::from_rgb8(red, 0xac, 0x9c);
        scene
            .flattened()
            .commands
            .iter()
            .find_map(|command| {
                let PaintCommand::Fill {
                    brush: peniko::Brush::Solid(brush),
                    shape,
                    transform,
                    ..
                } = command
                else {
                    return None;
                };
                (*brush == color).then(|| {
                    transform
                        .transform_rect_bbox(kurbo::Shape::bounding_box(shape))
                        .y0
                })
            })
            .unwrap()
    }

    let size = (216, 160);
    let scale = 1.5;
    let physical = [324, 240];
    let patches = [(3, [255, 0, 0, 255], 4.), (6, [0, 112, 255, 166], -4.)];

    let mut retained_source = source(0, patches[0].1);
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut retained = Scene::new();
    let mut text = TextContext::new();
    let mut previous = None;
    for (index, &(selected, color, delta)) in patches.iter().enumerate() {
        retained_source.update(|view| {
            view.picture.borrow_mut().0 = picture(color);
            view.picture_revision += 1;
        });
        let (nodes, _, _) = retained_source
            .render_frame(&mut retained, &mut text, size, scale)
            .unwrap();
        retained_source.update(|view| view.selected = selected - 1);
        retained_source
            .render_frame(&mut retained, &mut text, size, scale)
            .unwrap();
        assert_eq!(retained_source.tree.last_layout_runs(), 0);
        assert!(retained_source.tree.last_paint_runs() < nodes);

        retained_source.update(|view| view.selected = selected);
        let before = [stripe_y(&retained, 0x29), stripe_y(&retained, 0x41)];
        scroll_pair(&mut retained_source, delta);
        retained_source
            .render_frame(&mut retained, &mut text, size, scale)
            .unwrap();
        assert_eq!(retained_source.tree.last_layout_runs(), 0);
        assert!(retained_source.tree.last_paint_runs() < nodes);

        for (red, y) in [0x29, 0x41].into_iter().zip(before) {
            assert_eq!(stripe_y(&retained, red) - y, -delta * scale);
        }

        // Paint a separate retained tree from scratch with the same state and
        // scroll inputs so the reference cannot reuse the updated fragments.
        let mut reference = source(selected, color);
        let mut reference_text = TextContext::new();
        reference
            .prepare_layout(&mut reference_text, size.0, size.1)
            .unwrap();
        for &(_, _, delta) in &patches[..=index] {
            scroll_pair(&mut reference, delta);
        }
        let mut full = Scene::new();
        reference
            .render_frame(&mut full, &mut reference_text, size, scale)
            .unwrap();

        let expected = renderer
            .render_scene(&full.flattened(), physical, [0.; 4], false)
            .unwrap();
        let actual = renderer
            .render_scene(&retained, physical, [0.; 4], true)
            .unwrap();
        assert_eq!(actual, expected, "retained scroll and raster pixels differ");
        if let Some(previous) = &previous {
            assert_ne!(&actual, previous);
        }
        previous = Some(actual);
    }
}
