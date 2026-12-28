use plico::{Bitmap, ImageAsset, ImageFit};
use plico_renderer::{FrameSource as _, SemanticRole};
use plico_tree::testing::TestView;
use plico_tree::{Size, TreeTester, prelude::*};

fn test_png() -> &'static ImageAsset {
    use std::sync::OnceLock;
    static ASSET: OnceLock<ImageAsset> = OnceLock::new();
    ASSET.get_or_init(|| {
        // 1x1 red PNG: IHDR(1,1,8,RGB) + one filtered scanline + IEND.
        const PNG: &[u8] = &[
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
            8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 218, 99, 248, 207,
            192, 0, 0, 3, 1, 1, 0, 247, 3, 65, 67, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
        ];
        ImageAsset::new(PNG)
    })
}

#[test]
fn embedded_image_reaches_offscreen_pixels() {
    let view = TestView(|ui| {
        column().padding(30.).show(ui, |ui| {
            image(test_png())
                .size(40., 40.)
                .aria_label("Embedded image")
                .show(ui);
        });
    });
    let ui = TreeTester::with_viewport(view, Size::new(100., 100.));
    let semantics = ui.semantics();
    let image = semantics.expect_node(SemanticRole::Image, "Embedded image");
    assert_eq!(image.bounds, [30., 30., 70., 70.]);
    let raster_sizes: Vec<_> = ui
        .scene
        .flattened()
        .commands
        .iter()
        .filter_map(|command| {
            if let plico_renderer::PaintCommand::Fill {
                brush: peniko::Brush::Image(brush),
                ..
            } = command
            {
                Some([brush.image.width, brush.image.height])
            } else {
                None
            }
        })
        .collect();
    assert_eq!(raster_sizes, [[1, 1]]);

    let img = plico_shell::renderer::render_to_image(&ui.scene, 100, 100, ui.source.base_color())
        .unwrap();
    let center = img.get_pixel(50, 50).0;
    assert!(center[0] > 200, "center pixel should be red: {center:?}");
    assert!(
        center[1] < 60 && center[2] < 60,
        "center pixel should be red: {center:?}"
    );
}

#[test]
fn equal_length_replacements_after_source_drop_invalidate_both_image_widgets() {
    use plico::widgets::{NetImageOptions, NetImageSource};
    use plico_tree::{DirtyFlags, WidgetSpec, widgets::net_image};

    fn pixel(rgb: [u8; 3]) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        ::image::RgbImage::from_pixel(1, 1, ::image::Rgb(rgb))
            .write_to(&mut bytes, ::image::ImageFormat::Bmp)
            .unwrap();
        bytes.into_inner()
    }
    fn source(asset: &ImageAsset) -> NetImageSource<'_> {
        NetImageSource {
            asset,
            arrived_at: None,
        }
    }

    let red = pixel([255, 0, 0]);
    let blue = pixel([0, 0, 255]);
    assert_eq!(red.len(), blue.len());
    let invalidate = DirtyFlags::LAYOUT | DirtyFlags::PAINT;

    // Drop the caller's last handle before allocating the new bytes. The
    // allocator can otherwise reuse the previous image's address immediately.
    let old = ImageAsset::from_bytes(&red);
    let (mut local, _) = image(&old).mount();
    assert!(image(&old.clone()).update(&mut local).0.is_empty());
    drop(old);
    let new = ImageAsset::from_bytes(&blue);
    assert!(image(&new).update(&mut local).0.contains(invalidate));

    let options = NetImageOptions::default();
    let old = ImageAsset::from_bytes(&red);
    let (mut remote, _) = net_image(Some(source(&old)), options).mount();
    drop(old);
    let new = ImageAsset::from_bytes(&blue);
    let mut update = |asset, options| net_image(asset, options).update(&mut remote).0;
    let loaded = Some(source(&new));
    assert!(update(loaded, options).contains(invalidate));
    assert!(update(loaded, options).is_empty());
    let smaller = NetImageOptions {
        max_side: 64,
        ..options
    };
    assert!(update(loaded, smaller).contains(invalidate));
    assert!(update(None, smaller).contains(invalidate));
    assert!(update(None, smaller).is_empty());
}

#[test]
fn named_avatar_center_crops_a_wide_photo_and_exposes_one_image() {
    struct App(ImageAsset);
    impl TreeView for App {
        fn show(&mut self, ui: &mut Ui<'_>) {
            row().padding(8.).show(ui, |ui| {
                avatar("Ada Lovelace").image(&self.0).size(40.).show(ui);
            });
        }
    }
    // The square center is green, with red and blue outer thirds.
    let photo = ::image::RgbImage::from_fn(120, 40, |x, _| {
        ::image::Rgb(match x {
            0..40 => [255, 0, 0],
            40..80 => [0, 255, 0],
            _ => [0, 0, 255],
        })
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    photo
        .write_to(&mut bytes, ::image::ImageFormat::Png)
        .unwrap();
    let ui = TreeTester::with_viewport(
        App(ImageAsset::from_bytes(bytes.get_ref())),
        Size::new(64., 64.),
    );
    let semantic = ui.semantics();
    assert!(
        semantic
            .expect_node(SemanticRole::Image, "Ada Lovelace")
            .children
            .is_empty()
    );
    let img =
        plico_shell::renderer::render_to_image(&ui.scene, 64, 64, ui.source.base_color()).unwrap();
    for (x, y) in [(12, 28), (44, 28), (28, 12), (28, 44)] {
        assert_eq!(img.get_pixel(x, y).0, [0, 255, 0, 255]);
    }
    assert_eq!(img.get_pixel(9, 9), img.get_pixel(0, 0));
}

#[test]
fn svg_and_bitmap_share_fit_position_and_clipping() {
    static SVG: plico::SvgAsset = plico::SvgAsset::new(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="8"><path fill="#ff0000" d="M0 0h8v8H0z"/><path fill="#00ff00" d="M8 0h8v8H8z"/><path fill="#0000ff" d="M16 0h8v8h-8z"/></svg>"##,
    );
    struct App {
        asset: ImageAsset,
        fit: ImageFit,
        position: [f32; 2],
        size: f32,
    }
    impl TreeView for App {
        fn show(&mut self, ui: &mut Ui<'_>) {
            row()
                .padding(4.)
                .gap(4.)
                .align(Align::Start)
                .background(Color::Literal(0))
                .show(ui, |ui| {
                    let [x, y] = self.position;
                    let radius = if self.fit == ImageFit::Cover {
                        self.size / 2.
                    } else {
                        0.
                    };
                    image(&self.asset)
                        .size(self.size, self.size)
                        .fit(self.fit)
                        .object_position(x, y)
                        .radius(radius)
                        .show(ui);
                    svg(&SVG)
                        .size(self.size, self.size)
                        .fit(self.fit)
                        .object_position(x, y)
                        .radius(radius)
                        .show(ui);
                });
        }
    }
    let bitmap = ::image::RgbImage::from_fn(24, 8, |x, _| {
        ::image::Rgb(match x {
            0..8 => [255, 0, 0],
            8..16 => [0, 255, 0],
            _ => [0, 0, 255],
        })
    });
    let mut png = std::io::Cursor::new(Vec::new());
    bitmap
        .write_to(&mut png, ::image::ImageFormat::Png)
        .unwrap();
    let asset = ImageAsset::from_bytes(png.get_ref());
    let black = [0, 0, 0];
    let red = [255, 0, 0];
    let green = [0, 255, 0];
    let blue = [0, 0, 255];
    for (fit, position, size, samples) in [
        (
            ImageFit::Contain,
            [0.5, 0.5],
            24,
            [(2, 2, black), (2, 12, red), (21, 12, blue)],
        ),
        (
            ImageFit::Cover,
            [0., 0.5],
            24,
            [(1, 1, black), (12, 12, red), (21, 12, red)],
        ),
        (
            ImageFit::FillBox,
            [0., 0.],
            24,
            [(2, 2, red), (12, 12, green), (21, 21, blue)],
        ),
        (
            ImageFit::ScaleDown,
            [0., 1.],
            32,
            [(2, 2, black), (2, 30, red), (28, 30, black)],
        ),
        (
            ImageFit::NaturalSize,
            [1., 0.],
            8,
            [(1, 1, blue), (4, 4, blue), (6, 6, blue)],
        ),
        (
            ImageFit::NaturalSize,
            [2., 0.],
            8,
            [(1, 1, black), (4, 4, black), (6, 6, black)],
        ),
    ] {
        let width = 2 * size + 12;
        let height = size + 8;
        let ui = TreeTester::with_viewport(
            App {
                asset: asset.clone(),
                fit,
                position,
                size: size as f32,
            },
            Size::new(width as f32, height as f32),
        );
        let rendered = plico_shell::renderer::render_to_image(
            &ui.scene,
            width,
            height,
            ui.source.base_color(),
        )
        .unwrap();
        for offset in [4, size + 8] {
            for (x, y, expected) in samples {
                assert_eq!(
                    rendered.get_pixel(offset + x, 4 + y).0[..3],
                    expected,
                    "{fit:?} at {x},{y} (offset {offset})"
                );
            }
        }
        assert_eq!(rendered.get_pixel(size + 5, 5).0[..3], black);
    }
}

#[test]
fn an_unsized_picture_tracks_its_source_dimensions() {
    struct Pics {
        wide: bool,
    }
    impl TreeView for Pics {
        fn show(&mut self, ui: &mut Ui<'_>) {
            row().align(Align::Start).show(ui, |ui| {
                image(test_png()).aria_label("Raster").show(ui);
                let width = if self.wide { 31 } else { 12 };
                svg_source(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="9"><rect width="10" height="9"/></svg>"#))
                    .aria_label("Vector").show(ui);
            });
        }
    }
    let mut ui = TreeTester::with_viewport(Pics { wide: false }, Size::new(120., 80.));
    for (wide, expected) in [(false, 12.), (true, 31.)] {
        ui.source.update(|view| view.wide = wide);
        ui.frame();
        let semantics = ui.semantics();
        let size = |name| {
            let [left, top, right, bottom] =
                semantics.expect_node(SemanticRole::Image, name).bounds;
            [right - left, bottom - top]
        };
        assert_eq!(size("Raster"), [1., 1.]);
        assert_eq!(size("Vector"), [expected, 9.]);
    }
}

#[cfg(feature = "wgpu")]
#[test]
fn grayscale_preserves_alpha_and_reuses_the_color_texture() {
    static SVG: plico::SvgAsset = plico::SvgAsset::new(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12"><rect width="12" height="12" fill="red" fill-opacity=".5"/></svg>"#,
    );
    struct Pictures {
        asset: ImageAsset,
        gray: bool,
    }
    impl TreeView for Pictures {
        fn show(&mut self, ui: &mut Ui<'_>) {
            row().gap(0.).show(ui, |ui| {
                image(&self.asset)
                    .size(12., 12.)
                    .grayscale(self.gray)
                    .show(ui);
                svg(&SVG).size(12., 12.).grayscale(self.gray).show(ui);
                icon(&SVG)
                    .size(12., 12.)
                    .color(Color::Literal(0x00ff00))
                    .grayscale(self.gray)
                    .show(ui);
                image(&self.asset).size(12., 12.).show(ui);
            });
        }
    }
    let bitmap = ::image::RgbaImage::from_pixel(1, 1, ::image::Rgba([255, 0, 0, 128]));
    let mut png = std::io::Cursor::new(Vec::new());
    bitmap
        .write_to(&mut png, ::image::ImageFormat::Png)
        .unwrap();
    let mut ui = TreeTester::with_viewport(
        Pictures {
            asset: ImageAsset::from_bytes(png.get_ref()),
            gray: false,
        },
        Size::new(48., 12.),
    );
    ui.source = ui.source.with_background(peniko::Color::TRANSPARENT);
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut uploads = None;
    for general in [true, false] {
        renderer.force_general_pipelines(general);
        for gray in [false, true, false] {
            ui.source.update(|app| app.gray = gray);
            ui.frame();
            let pixels = renderer
                .render_scene(&ui.scene, [48, 12], [0.; 4], true)
                .unwrap();
            for x in [6, 18, 30, 42] {
                let i = 4 * (48 * 6 + x);
                let pixel = &pixels[i..i + 4];
                let expected = if x == 30 {
                    if gray {
                        [92, 92, 92, 128]
                    } else {
                        [0, 128, 0, 128]
                    }
                } else if gray && x < 42 {
                    [27, 27, 27, 128]
                } else {
                    [128, 0, 0, 128]
                };
                assert!(
                    pixel.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 1),
                    "gray={gray} x={x} pixel={pixel:?}"
                );
            }
            let current = renderer.image_cache_stats().2;
            assert_eq!(current, *uploads.get_or_insert(current));
        }
    }
}

#[cfg(feature = "wgpu")]
#[test]
fn streaming_bitmap_updates_pixels_and_reuses_unchanged_uploads() {
    struct Video {
        picture: Bitmap,
    }
    impl TreeView for Video {
        fn show(&mut self, ui: &mut Ui<'_>) {
            bitmap(&self.picture)
                .size(8., 8.)
                .aria_label("Camera")
                .show(ui);
        }
    }
    let mut ui = TreeTester::with_viewport(
        Video {
            picture: Bitmap::from_rgba(1, 1, vec![255, 0, 0, 255]).unwrap(),
        },
        Size::new(8., 8.),
    );
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut bindings = 0;
    for (i, color) in [
        [255, 0, 0, 255],
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
    ]
    .into_iter()
    .enumerate()
    {
        if i >= 2 {
            ui.source
                .update(|app| app.picture.update_rgba(1, 1, color.to_vec()).unwrap());
        }
        ui.frame();
        let pixels = renderer
            .render_scene(&ui.scene, [8, 8], [0.; 4], false)
            .unwrap();
        assert_eq!(&pixels[4 * 36..4 * 37], &color);
        assert_eq!(renderer.image_cache_stats().2, [1, 1, 2, 3][i]);
        if i == 0 {
            bindings = renderer.image_binding_stats().1;
        }
        assert_eq!(renderer.image_binding_stats().1, bindings);
    }
}
