#![cfg(all(feature = "host", not(target_arch = "wasm32")))]

use std::{
    sync::{Arc, mpsc},
    time::Duration,
};

#[path = "support/gif.rs"]
mod gif;
use gif::animated_gif;

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{
    FrameSource, PaintCommand,
    animated_image::AnimatedImage,
    image_surface::{ImageLoadStatus, ImageSurfaceState},
};
use plico_tree::{Size, TreeTester};

fn image_page() -> RetainedGallery {
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.go(Page::Images);
    gallery
}

fn loading_image() -> (TreeTester<RetainedGallery>, ImageSurfaceState, u64) {
    let gallery = image_page();
    let surface = gallery.images().surface.clone();
    let ticket = surface.begin_loading();
    let tester = TreeTester::with_viewport(gallery, Size::new(1120., 820.));
    (tester, surface, ticket)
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
    let (mut tester, surface, ticket) = loading_image();
    let image = animated_gif([4, 2], [[255, 0, 0, 255], [0, 255, 0, 255]]);
    assert!(surface.complete(ticket, Ok(image.clone())));
    assert!(tester.source.poll_async());
    tester.frame();
    assert!(matches!(surface.status(), ImageLoadStatus::Ready { .. }));
    assert!(shows_frame(&tester, &image, 0));
    assert!(tester.source.animation_deadline().is_some());
    assert!(tester.has_text("4 × 2 px · 2 frames · 0.0 MiB decoded"));

    tester.advance(Duration::from_millis(100));
    assert!(shows_frame(&tester, &image, 1));
    assert_eq!(tester.source.tree.last_layout_runs(), 0);
    tester.click_button("Pause");
    assert!(surface.paused());
    tester.advance(Duration::from_secs(1));
    assert!(shows_frame(&tester, &image, 1));
    assert!(tester.source.animation_deadline().is_none());

    tester.click_button("Play");
    assert!(!surface.paused());
    tester.advance(Duration::from_millis(100));
    assert!(shows_frame(&tester, &image, 0));
    tester.advance(Duration::from_millis(100));
    assert!(shows_frame(&tester, &image, 1));
    tester.click_button("Replay");
    assert!(!surface.paused());
    assert!(shows_frame(&tester, &image, 0));
    tester
        .source
        .update(|view| view.shell.navigation.go(Page::Workspace));
    tester.frame();
    assert!(tester.source.animation_deadline().is_none());
}

#[test]
fn changing_format_updates_the_download_source() {
    let (mut tester, surface, ticket) = loading_image();
    assert!(surface.complete(
        ticket,
        Ok(animated_gif([2, 2], [[255, 0, 0, 255], [0, 255, 0, 255]]))
    ));
    assert!(tester.source.poll_async());
    tester.frame();
    for (button, url) in [
        ("GIF", "https://www.gstatic.com/webp/animated/1.gif"),
        ("WebP", "https://www.gstatic.com/webp/animated/1.webp"),
    ] {
        tester.click_button(button);
        assert!(
            tester
                .semantics()
                .nodes
                .iter()
                .any(|node| node.label.as_deref() == Some(url))
        );
        if button == "GIF" {
            assert_eq!(surface.status(), ImageLoadStatus::Loading);
        }
    }
}

#[test]
fn worker_completion_wakes_retained_gallery_and_replaces_loading_state() {
    let (mut tester, surface, ticket) = loading_image();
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

#[test]
#[ignore = "downloads public Google samples; normal CI stays offline"]
fn desktop_host_downloads_decodes_and_schedules_both_formats() {
    use gallery::images::Format;
    use std::time::Instant;
    for format in [Format::WebP, Format::Gif] {
        let gallery = image_page();
        let state = gallery.images().surface.clone();
        gallery.images().request(format, true);
        let mut tester = TreeTester::with_viewport(gallery, Size::new(1120., 820.));
        let (tx, rx) = mpsc::channel();
        tester.source.set_wake_callback(Arc::new(move || {
            let _ = tx.send(());
        }));
        tester.source.poll_async();
        let deadline = Instant::now() + Duration::from_secs(30);
        while matches!(state.status(), ImageLoadStatus::Loading) {
            rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .expect("download completion wake");
            tester.source.poll_async();
        }
        assert!(
            matches!(state.status(),ImageLoadStatus::Ready{frames,..} if frames>1),
            "{:?}",
            state.status()
        );
        tester.frame();
        assert!(tester.source.animation_deadline().is_some());
        state.set_paused(true);
        assert!(tester.source.poll_async());
        tester.frame();
        assert!(tester.source.animation_deadline().is_none());
    }
}

#[test]
fn cloned_image_state_can_be_compared_without_blocking() {
    let (done, result) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let images = gallery::images::Images::default();
        let independent = gallery::images::Images::default();
        assert_eq!(images, images.clone());
        assert_eq!(images, independent);
        images.surface.set_paused(true);
        assert_ne!(images, independent);
        done.send(()).unwrap();
    });
    result
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("image state comparison must complete");
}
