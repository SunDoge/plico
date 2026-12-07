#![cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{
    animated_image::{AnimatedImage, AnimationLimits},
    image_surface::ImageLoadStatus,
};
use plico_tree::{Size, TreeTester};
use std::sync::Arc;

fn images_gallery() -> RetainedGallery {
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.go(Page::Images);
    gallery
}

#[test]
fn image_controls_work_without_network_or_manual_rebuild_requests() {
    let gallery = images_gallery();
    let mut bytes = Vec::new();
    {
        let mut encoder = image::codecs::gif::GifEncoder::new(&mut bytes);
        encoder
            .encode_frame(image::Frame::new(image::RgbaImage::from_pixel(
                2,
                2,
                image::Rgba([255, 0, 0, 255]),
            )))
            .unwrap();
    }
    let ticket = gallery.images().surface.begin_loading();
    gallery.images().surface.complete(
        ticket,
        Ok(Arc::new(
            AnimatedImage::decode_gif(&bytes, AnimationLimits::default()).unwrap(),
        )),
    );
    let surface = gallery.images().surface.clone();
    let mut driver = TreeTester::with_viewport(gallery, Size::new(1120., 820.));
    assert!(matches!(surface.status(), ImageLoadStatus::Ready { .. }));
    driver.click_button("Pause");
    assert!(surface.paused());
    driver.click_button("Play");
    assert!(!surface.paused());
    driver.click_button("Replay");
    assert!(!surface.paused());
    driver.click_button("GIF");
    assert_eq!(surface.status(), ImageLoadStatus::Loading);
    assert!(
        driver
            .semantics()
            .nodes
            .iter()
            .any(|n| n.label.as_deref() == Some("https://www.gstatic.com/webp/animated/1.gif"))
    );
    driver.click_button("WebP");
    assert!(
        driver
            .semantics()
            .nodes
            .iter()
            .any(|n| n.label.as_deref() == Some("https://www.gstatic.com/webp/animated/1.webp"))
    );
}

#[test]
#[ignore = "downloads public Google samples; normal CI stays offline"]
fn desktop_host_downloads_decodes_and_schedules_both_formats() {
    use gallery::images::Format;
    use plico_renderer::FrameSource;
    use std::{
        sync::mpsc,
        time::{Duration, Instant},
    };
    for format in [Format::WebP, Format::Gif] {
        let gallery = images_gallery();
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
