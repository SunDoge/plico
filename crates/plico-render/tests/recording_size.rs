use plico::Color;
use plico_render::{Composition, still};
use plico_tree::widgets::column;

#[test]
fn recorded_viewport_and_edge_pixels_match_mygo_recorder_sizes() {
    for (w, h, scale) in [
        (1920, 1080, 1.),
        (1920, 1080, 2.),
        (1920, 1080, 1.5),
        (1080, 1920, 3.),
        (1001, 777, 1.25),
        (7, 3, 2.5),
        (27, 29, 1.2),
        (1, 1, 4.),
    ] {
        let mut layout = None;
        let mut comp = Composition::new(w, h, 1, |ui, _| {
            layout = Some(ui.viewport_size());
            column()
                .width_full()
                .height_full()
                .background(Color::rgba(255, 0, 0, 255))
                .show(ui, |_| {});
        })
        .transparent(true)
        .scale(scale);
        let frame = still(&mut comp, 0).unwrap();
        assert_eq!((frame.width(), frame.height()), (w, h));
        let [width, height] = layout.unwrap();
        let s = scale as f32;
        assert_eq!(
            ((width * s).ceil() as u32, (height * s).ceil() as u32),
            (w, h)
        );
        for (d, p) in [(width, w), (height, h)] {
            let ideal = p as f32 / s;
            assert!(d == ideal || d == ideal.next_down());
        }
        if w == 27 {
            assert_eq!(width, 22.5f32.next_down());
        }
        for idx in [
            0,
            (w - 1) as usize,
            (w * (h - 1)) as usize,
            (w * h - 1) as usize,
        ] {
            assert_eq!(
                &frame.rgba()[idx * 4..idx * 4 + 4],
                &[255, 0, 0, 255],
                "{w}x{h}@{s} pixel {idx}"
            );
        }
    }
}

#[test]
fn retained_source_resizes_between_fractional_and_whole_viewports() {
    use plico_desktop::{CaptureSession, CaptureViewport};
    use plico_tree::{TreeSource, TreeView, Ui};
    struct Fill;
    impl TreeView for Fill {
        fn show(&mut self, cx: &mut Ui<'_>) {
            let color = if cx.viewport_width() > 3. {
                Color::rgba(0, 255, 0, 255)
            } else {
                Color::rgba(255, 0, 0, 255)
            };
            column()
                .width_full()
                .height_full()
                .background(color)
                .show(cx, |_| {});
        }
    }
    let mut source = TreeSource::new(Fill);
    let mut capture = CaptureSession::default();
    for (w, color) in [
        (7, [255, 0, 0, 255]),
        (8, [0, 255, 0, 255]),
        (10, [0, 255, 0, 255]),
        (7, [255, 0, 0, 255]),
    ] {
        let viewport = CaptureViewport::from_physical(w, 5, 2.5, 0).unwrap();
        let readback = capture
            .render_retained_viewport(&mut source, viewport)
            .unwrap();
        assert_eq!(readback.width(), w);
        assert!(
            readback
                .rgba()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| *p == color)
        );
    }
    assert_eq!(capture.capture_reuse_stats().draws_and_readbacks, 4);
}
