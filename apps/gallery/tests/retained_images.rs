#![cfg(all(feature = "host", not(target_arch = "wasm32")))]

use std::{
    sync::{Arc, mpsc},
    time::Duration,
};

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{
    FrameSource, PaintCommand,
    animated_image::{AnimatedImage, AnimationLimits},
    image_surface::ImageSurfaceState,
};
use plico_tree::TreeTester;

fn tester() -> (TreeTester<RetainedGallery>, ImageSurfaceState, u64) {
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.page = Page::Images;
    let surface = gallery.images().surface.clone();
    let ticket = surface.begin_loading();
    let mut tester = TreeTester::new(gallery);
    tester.resize(1120, 820);
    (tester, surface, ticket)
}

fn fixture() -> Arc<AnimatedImage> {
    let mut bytes = Vec::new();
    {
        let mut encoder = image::codecs::gif::GifEncoder::new(&mut bytes);
        encoder
            .set_repeat(image::codecs::gif::Repeat::Infinite)
            .unwrap();
        for color in [[255, 0, 0, 255], [0, 255, 0, 255]] {
            encoder
                .encode_frame(image::Frame::from_parts(
                    image::RgbaImage::from_pixel(4, 2, image::Rgba(color)),
                    0,
                    0,
                    image::Delay::from_numer_denom_ms(100, 1),
                ))
                .unwrap();
        }
    }
    Arc::new(AnimatedImage::decode_gif(&bytes, AnimationLimits::default()).unwrap())
}

fn shows_frame(tester: &TreeTester<RetainedGallery>, image: &AnimatedImage, frame: usize) -> bool {
    let expected = image.frame(frame).unwrap().brush().clone().into();
    tester
        .scene
        .flattened()
        .commands
        .iter()
        .any(|command| matches!(command, PaintCommand::Fill { brush, .. } if *brush == expected))
}

#[test]
fn animated_image_repaints_on_frame_deadlines_and_pause_replay_work() {
    let (mut tester, surface, ticket) = tester();
    let image = fixture();
    assert!(surface.complete(ticket, Ok(image.clone())));
    assert!(tester.source.poll_async());
    tester.frame();
    assert!(shows_frame(&tester, &image, 0));
    assert!(tester.source.animation_deadline().is_some());
    assert!(tester.has_text("4 × 2 px · 2 frames · 0.0 MiB decoded"));

    tester.advance(Duration::from_millis(100));
    assert!(shows_frame(&tester, &image, 1));
    assert_eq!(tester.source.tree.last_layout_runs(), 0);
    tester.click_button("Pause");
    tester.advance(Duration::from_secs(1));
    assert!(shows_frame(&tester, &image, 1));
    assert!(tester.source.animation_deadline().is_none());

    tester.click_button("Play");
    tester.advance(Duration::from_millis(100));
    assert!(shows_frame(&tester, &image, 0));
    tester.advance(Duration::from_millis(100));
    assert!(shows_frame(&tester, &image, 1));
    tester.click_button("Replay");
    assert!(shows_frame(&tester, &image, 0));
    tester
        .source
        .update(|view| view.shell.navigation.page = Page::Workspace);
    tester.frame();
    assert!(tester.source.animation_deadline().is_none());
}

#[test]
fn worker_completion_wakes_retained_gallery_and_replaces_loading_state() {
    let (mut tester, surface, ticket) = tester();
    let (wake, ready) = mpsc::channel();
    tester.source.set_wake_callback(Arc::new(move || {
        let _ = wake.send(());
    }));
    assert!(tester.has_text("Downloading and decoding…"));
    std::thread::spawn(move || {
        assert!(surface.complete(ticket, Err("offline test fixture".into())));
    })
    .join()
    .unwrap();
    ready.recv_timeout(Duration::from_secs(1)).unwrap();
    assert!(tester.source.poll_async());
    tester.frame();
    assert!(tester.has_text("offline test fixture"));
    assert!(!tester.has_text("Downloading and decoding…"));
    assert!(!tester.source.poll_async());
}
