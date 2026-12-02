//! The image widget's declaration channel: hex encoding is lossless and the
//! node carries the asset bytes for backend decode.
use plico::{Engine, ImageAsset, prelude::*};

fn test_png() -> ImageAsset {
    const PNG: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2,
        0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 218, 99, 248, 207, 192, 0, 0,
        3, 1, 1, 0, 247, 3, 65, 67, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    ImageAsset::new(PNG)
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
    let asset = test_png();
    let encoded = asset.encoded();
    // Round trip.
    assert_eq!(ImageAsset::decode(&encoded).unwrap(), asset.data());
    let mut engine = Engine::default();
    engine
        .frame_declarations(|cx| {
            image(cx, &asset).size(32., 32.);
        })
        .unwrap();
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
    let node = engine.node(find_image(&engine)).unwrap();
    assert_eq!(node.text, encoded);
    assert_eq!(node.style.width, Some(32.));
    assert_eq!(node.style.height, Some(32.));
    // A second identical declaration reuses identity (hex text unchanged).
    let first = find_image(&engine);
    engine
        .frame_declarations(|cx| {
            image(cx, &asset).size(32., 32.);
        })
        .unwrap();
    let second = find_image(&engine);
    assert_eq!(first, second);
}

#[test]
fn runtime_loaded_images_declare_and_swap_content() {
    // Two distinct 1x1 colors, loaded as runtime bytes (from_bytes) — the
    // node's channel text follows the content, so swapping the asset
    // re-declares rather than silently keeping stale pixels.
    let mut engine = Engine::default();
    let red = ImageAsset::from_bytes(test_png_bytes());
    engine
        .frame_declarations(|cx| {
            image(cx, &red).size(20., 20.);
        })
        .unwrap();
    let first = find_image(&engine);
    let first_text = engine.node(first).unwrap().text.to_string();

    // Same bytes again: identity and content unchanged.
    let red_again = ImageAsset::from_bytes(test_png_bytes());
    engine
        .frame_declarations(|cx| {
            image(cx, &red_again).size(20., 20.);
        })
        .unwrap();
    assert_eq!(first, find_image(&engine));
    assert_eq!(engine.node(first).unwrap().text, first_text);

    // Different content under the same identity: the channel text changes,
    // which is what drives backend re-decode and paint.
    let blue = ImageAsset::from_bytes(blue_png_bytes());
    engine
        .frame_declarations(|cx| {
            image(cx, &blue).size(20., 20.);
        })
        .unwrap();
    assert_eq!(first, find_image(&engine));
    assert_ne!(engine.node(first).unwrap().text, first_text);
}

fn test_png_bytes() -> &'static [u8] {
    TEST_PNG
}

fn blue_png_bytes() -> &'static [u8] {
    BLUE_PNG
}

const TEST_PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0,
    0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 218, 99, 248, 207, 192, 0, 0, 3, 1,
    1, 0, 247, 3, 65, 67, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];
const BLUE_PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0,
    0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 218, 99, 248, 207, 192, 0, 0, 1, 61,
    0, 59, 247, 3, 56, 11, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

#[test]
fn raw_bitmap_retains_original_storage_and_validates_replacements() {
    let bytes = vec![1, 2, 3, 4, 5, 6, 7, 8];
    let ptr = bytes.as_ptr();
    let mut bitmap_data = Bitmap::from_rgba(2, 1, bytes).unwrap();
    let old = bitmap_data.clone();
    let id = old.pixel_blob().id();
    assert_eq!(bitmap_data.pixels().as_ptr(), ptr);
    for dimensions in [[0, 1], [1, 0], [2, 2], [u32::MAX, u32::MAX]] {
        assert!(
            bitmap_data
                .update_rgba(dimensions[0], dimensions[1], vec![0; 4])
                .is_err()
        );
        assert_eq!(bitmap_data.pixel_blob().id(), id);
    }
    let mut engine = Engine::default();
    let mut declare = |frame: &Bitmap| {
        engine
            .frame_declarations(|cx| {
                bitmap(cx, frame)
                    .key("clock")
                    .fit(plico::ImageFit::Cover)
                    .size(30., 40.)
                    .aria_label("Frame");
            })
            .unwrap();
        let node = find_image(&engine);
        assert_eq!(engine.node(node).unwrap().content, "");
        assert_eq!(
            engine.bitmap(node).unwrap().pixels().as_ptr(),
            frame.pixels().as_ptr()
        );
        node
    };
    let initial = declare(&bitmap_data);
    assert_eq!(declare(&old), initial);
    bitmap_data.update_rgba(1, 1, vec![9; 4]).unwrap();
    assert_eq!(declare(&bitmap_data), initial);
    assert_ne!(bitmap_data.pixel_blob().id(), id);
    assert_eq!(old.pixels(), [1, 2, 3, 4, 5, 6, 7, 8]);
    engine
        .frame_declarations(|cx| {
            image(cx, &test_png()).key("clock");
        })
        .unwrap();
    assert!(engine.bitmap(initial).is_none());
}
