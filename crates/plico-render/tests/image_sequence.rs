use plico_render::{Composition, Error, FrameOptions, ImageOptions, images, images_with_options};
use plico_tree::{Color, widgets::column};

#[test]
fn invalid_patterns_formats_and_quality_fail_before_draw() {
    let mut comp = Composition::new(8, 8, 1, |_, _| panic!("invalid options drew a frame"));
    for pattern in [
        "frame.png",
        "%d-%d.png",
        "%x.png",
        "%999999999d.png",
        "%d\0.png",
        "%%d.png",
    ] {
        assert!(matches!(
            images(&mut comp, pattern, FrameOptions::default()),
            Err(Error::ImagePattern)
        ));
    }
    for pattern in ["%d", "%d.webp", "%d.jpg.bak"] {
        assert!(matches!(
            images(&mut comp, pattern, FrameOptions::default()),
            Err(Error::ImageFormat)
        ));
    }
    assert!(matches!(
        images_with_options(
            &mut comp,
            "%d.jpg",
            ImageOptions {
                quality: 101,
                ..Default::default()
            }
        ),
        Err(Error::ImageQuality)
    ));
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn capture_sequence_decodes_with_requested_format_alpha_and_frame_numbers() {
    let dir = tempfile::tempdir().unwrap();
    let mut comp = Composition::new(32, 16, 4, |cx, frame| {
        let color = if frame.index % 2 == 0 {
            Color::rgba(200, 64, 22, 128)
        } else {
            Color::rgba(20, 100, 220, 128)
        };
        column()
            .width(16.)
            .height(16.)
            .background(color)
            .show(cx, |_| {});
    })
    .transparent(true);
    for ext in ["PNG", "JpEg"] {
        let path = dir.path().join(format!("frame%%/%02d/img.{ext}"));
        images_with_options(
            &mut comp,
            path.to_str().unwrap(),
            ImageOptions {
                frames: FrameOptions {
                    from: 1,
                    to: Some(4),
                    ..Default::default()
                },
                quality: 98,
                workers: 2,
            },
        )
        .unwrap();
        assert!(!dir.path().join(format!("frame%/00/img.{ext}")).exists());
        for i in 1..4 {
            let bytes = std::fs::read(dir.path().join(format!("frame%/{i:02}/img.{ext}"))).unwrap();
            let png = ext == "PNG";
            assert_eq!(
                image::guess_format(&bytes).unwrap(),
                if png {
                    image::ImageFormat::Png
                } else {
                    image::ImageFormat::Jpeg
                }
            );
            let image = image::load_from_memory(&bytes).unwrap().to_rgba8();
            assert_eq!(image.dimensions(), (32, 16));
            assert_eq!(
                image.get_pixel(23, 8).0,
                if png { [0; 4] } else { [0, 0, 0, 255] }
            );
            let expected = match (png, i % 2) {
                (true, 0) => [200u8, 64, 22, 128],
                (true, _) => [20, 100, 220, 128],
                (false, 0) => [100, 32, 11, 255],
                (false, _) => [10, 50, 110, 255],
            };
            let pixel = image.get_pixel(8, 8).0;
            assert!(
                pixel
                    .iter()
                    .zip(expected)
                    .all(|(got, expected)| got.abs_diff(expected) <= 3),
                "{ext} frame {i}: {pixel:?}"
            );
        }
    }
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn public_export_propagates_failures_and_removes_unpublished_siblings() {
    let dir = tempfile::tempdir().unwrap();
    let blocked = dir.path().join("frame-02.jpg");
    std::fs::create_dir(&blocked).unwrap();
    let mut comp = Composition::new(8, 8, 3, |_, _| {});
    let err = images_with_options(
        &mut comp,
        dir.path().join("frame-%02d.jpg").to_str().unwrap(),
        ImageOptions {
            workers: 1,
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(matches!(err,Error::Io {path, ..} if path == blocked));
    assert!(blocked.is_dir());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 3);
    for index in 0..2 {
        assert_eq!(
            image::open(dir.path().join(format!("frame-{index:02}.jpg")))
                .unwrap()
                .width(),
            8
        );
    }
}
