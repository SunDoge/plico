use plico::{Engine, ImageAsset, prelude::*};
use plico_renderer::FrameSource as _;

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

fn find_image(engine: &Engine) -> plico::Entity {
    fn walk(engine: &Engine, id: plico::Entity) -> Option<plico::Entity> {
        if engine.node(id).unwrap().kind == plico::Kind::Image {
            return Some(id);
        }
        engine
            .node(id)
            .unwrap()
            .children
            .iter()
            .find_map(|&c| walk(engine, c))
    }
    walk(engine, engine.root()).unwrap()
}

#[test]
fn image_node_carries_lossless_asset_bytes() {
    let asset = test_png().clone();
    let encoded = asset.encoded();
    assert_eq!(ImageAsset::decode(&encoded).unwrap(), asset.data());
    let mut engine = Engine::default();
    engine
        .frame_declarations(|cx| {
            image(cx, &asset).size(32., 32.);
        })
        .unwrap();
    let node = engine.node(find_image(&engine)).unwrap();
    assert_eq!(node.text, encoded);
    assert_eq!(node.style.width, Some(32.));
    assert_eq!(node.style.height, Some(32.));
    let first = find_image(&engine);
    engine
        .frame_declarations(|cx| {
            image(cx, &asset).size(32., 32.);
        })
        .unwrap();
    assert_eq!(first, find_image(&engine));
}

#[test]
fn embedded_image_reaches_offscreen_pixels() {
    use plico_desktop::{HostView, Source};
    use plico_renderer::TextContext;
    struct App;
    impl HostView for App {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).padding(30.).children(|cx| {
                image(cx, test_png()).size(40., 40.);
            });
        }
    }
    let mut source = Source::new(App);
    let mut tcx = TextContext::new();
    let nodes = source.build_frame(&mut tcx, 100, 100);
    let image_nodes: Vec<_> = nodes.iter().filter(|n| n.paint.image.is_some()).collect();
    assert_eq!(image_nodes.len(), 1);
    assert_eq!(
        image_nodes[0].paint.image.as_ref().unwrap().size(),
        [1., 1.]
    );
    let mut scene = plico_renderer::Scene::new();
    source.paint_scene(&mut scene, &nodes, &mut tcx, (100, 100), 1.);
    let img =
        plico_shell::renderer::render_to_image(&scene, 100, 100, source.base_color()).unwrap();
    let center = img.get_pixel(50, 50).0;
    assert!(center[0] > 200, "center pixel should be red: {center:?}");
    assert!(
        center[1] < 60 && center[2] < 60,
        "center pixel should be red: {center:?}"
    );
}

#[test]
fn named_avatar_center_crops_a_wide_photo_and_exposes_one_image() {
    use plico_desktop::{HostView, Source};
    use plico_renderer::{SemanticRole, TextContext};
    struct App(ImageAsset);
    impl HostView for App {
        fn show(&mut self, cx: &mut UiContext) {
            row(cx).padding(8.).children(|cx| {
                avatar(cx).name("Ada Lovelace").image(&self.0).size(40.);
            });
        }
    }
    // The square center is green, with red and blue outer thirds.
    let photo = image::RgbImage::from_fn(120, 40, |x, _| {
        image::Rgb(match x {
            0..40 => [255, 0, 0],
            40..80 => [0, 255, 0],
            _ => [0, 0, 255],
        })
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    photo.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    let mut source = Source::new(App(ImageAsset::from_bytes(bytes.get_ref())));
    let mut tcx = TextContext::new();
    let nodes = source.build_frame(&mut tcx, 64, 64);
    let semantic = source.semantics();
    assert!(
        semantic
            .node_by_role(SemanticRole::Image, "Ada Lovelace", None)
            .unwrap()
            .children
            .is_empty()
    );
    let mut scene = plico_renderer::Scene::new();
    source.paint_scene(&mut scene, &nodes, &mut tcx, (64, 64), 1.);
    let img = plico_shell::renderer::render_to_image(&scene, 64, 64, source.base_color()).unwrap();
    for (x, y) in [(12, 28), (44, 28), (28, 12), (28, 44)] {
        assert_eq!(img.get_pixel(x, y).0, [0, 255, 0, 255]);
    }
    assert_eq!(img.get_pixel(9, 9), img.get_pixel(0, 0));
}

#[test]
fn svg_and_bitmap_share_fit_position_and_clipping() {
    use plico_desktop::{HostView, Source};
    use plico_renderer::TextContext;
    static SVG: plico::SvgAsset = plico::SvgAsset::new(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="8"><path fill="#ff0000" d="M0 0h8v8H0z"/><path fill="#00ff00" d="M8 0h8v8H8z"/><path fill="#0000ff" d="M16 0h8v8h-8z"/></svg>"##,
    );
    struct App {
        asset: ImageAsset,
        fit: ImageFit,
        position: [f32; 2],
        size: f32,
    }
    impl HostView for App {
        fn show(&mut self, cx: &mut UiContext) {
            row(cx)
                .padding(4.)
                .gap(4.)
                .align(Align::Start)
                .background(Color::Literal(0))
                .children(|cx| {
                    let [x, y] = self.position;
                    let radius = if self.fit == ImageFit::Cover {
                        self.size / 2.
                    } else {
                        0.
                    };
                    image(cx, &self.asset)
                        .size(self.size, self.size)
                        .fit(self.fit)
                        .object_position(x, y)
                        .radius(radius);
                    svg(cx, &SVG)
                        .size(self.size, self.size)
                        .fit(self.fit)
                        .object_position(x, y)
                        .radius(radius);
                });
        }
    }
    let bitmap = image::RgbImage::from_fn(24, 8, |x, _| {
        image::Rgb(match x {
            0..8 => [255, 0, 0],
            8..16 => [0, 255, 0],
            _ => [0, 0, 255],
        })
    });
    let mut png = std::io::Cursor::new(Vec::new());
    bitmap.write_to(&mut png, image::ImageFormat::Png).unwrap();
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
        let mut source = Source::new(App {
            asset: asset.clone(),
            fit,
            position,
            size: size as f32,
        });
        let mut tcx = TextContext::new();
        let width = 2 * size + 12;
        let height = size + 8;
        let nodes = source.build_frame(&mut tcx, width, height);
        let mut scene = plico_renderer::Scene::new();
        source.paint_scene(&mut scene, &nodes, &mut tcx, (width, height), 1.);
        let rendered =
            plico_shell::renderer::render_to_image(&scene, width, height, source.base_color())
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
    use plico_desktop::{HostView, Source};
    use plico_renderer::TextContext;
    struct Pics {
        wide: bool,
    }
    impl HostView for Pics {
        fn show(&mut self, cx: &mut UiContext) {
            row(cx).align(Align::Start).children(|cx| {
                image(cx,test_png());
                let width = if self.wide { 31 } else { 12 };
                svg_source(cx,format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="9"><rect width="10" height="9"/></svg>"#));
            });
        }
    }
    let mut source = Source::new(Pics { wide: false });
    let mut tcx = TextContext::new();
    for (wide, expected) in [(false, 12.), (true, 31.)] {
        source.update(|view| view.wide = wide);
        let nodes = source.build_frame(&mut tcx, 120, 80);
        let bitmap = nodes.iter().find(|n| n.paint.image.is_some()).unwrap();
        assert_eq!(bitmap.content_size, [1., 1.]);
        let svg = nodes.iter().find(|n| n.paint.svg.is_some()).unwrap();
        assert_eq!(svg.content_size, [expected, 9.]);
    }
}

#[cfg(feature = "wgpu")]
#[test]
fn grayscale_preserves_alpha_and_reuses_the_color_texture() {
    use plico_desktop::{HostView, Source};
    static SVG: plico::SvgAsset = plico::SvgAsset::new(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12"><rect width="12" height="12" fill="red" fill-opacity=".5"/></svg>"#,
    );
    struct Pictures {
        asset: ImageAsset,
        gray: bool,
    }
    impl HostView for Pictures {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            row(cx).gap(0.).children(|cx| {
                image(cx, &self.asset).size(12., 12.).grayscale(self.gray);
                svg(cx, &SVG).size(12., 12.).grayscale(self.gray);
                icon(cx, &SVG)
                    .size(12., 12.)
                    .color(Color::Literal(0x00ff00))
                    .grayscale(self.gray);
                image(cx, &self.asset).size(12., 12.);
            });
        }
    }
    let bitmap = image::RgbaImage::from_pixel(1, 1, image::Rgba([255, 0, 0, 128]));
    let mut png = std::io::Cursor::new(Vec::new());
    bitmap.write_to(&mut png, image::ImageFormat::Png).unwrap();
    let mut source = Source::new(Pictures {
        asset: ImageAsset::from_bytes(png.get_ref()),
        gray: false,
    })
    .with_background(peniko::Color::TRANSPARENT);
    let mut text = plico_renderer::TextContext::new();
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut uploads = None;
    for general in [true, false] {
        renderer.force_general_pipelines(general);
        for gray in [false, true, false] {
            source.update(|app| app.gray = gray);
            let nodes = source.build_frame(&mut text, 48, 12);
            let mut scene = plico_renderer::Scene::new();
            source.paint_scene(&mut scene, &nodes, &mut text, (48, 12), 1.);
            let pixels = renderer
                .render_scene(&scene, [48, 12], [0.; 4], true)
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
    use plico_desktop::{HostView, Source};
    struct Video {
        picture: Bitmap,
    }
    impl HostView for Video {
        fn show(&mut self, cx: &mut UiContext) {
            bitmap(cx, &self.picture).size(8., 8.).aria_label("Camera");
        }
    }
    let mut source = Source::new(Video {
        picture: Bitmap::from_rgba(1, 1, vec![255, 0, 0, 255]).unwrap(),
    });
    let mut text = plico_renderer::TextContext::new();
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
            source.update(|app| app.picture.update_rgba(1, 1, color.to_vec()).unwrap());
        }
        let nodes = source.build_frame(&mut text, 8, 8);
        let mut scene = plico_renderer::Scene::new();
        source.paint_scene(&mut scene, &nodes, &mut text, (8, 8), 1.);
        let pixels = renderer
            .render_scene(&scene, [8, 8], [0.; 4], false)
            .unwrap();
        assert_eq!(&pixels[4 * 36..4 * 37], &color);
        assert_eq!(renderer.image_cache_stats().2, [1, 1, 2, 3][i]);
        if i == 0 {
            bindings = renderer.image_binding_stats().1;
        }
        assert_eq!(renderer.image_binding_stats().1, bindings);
    }
}
