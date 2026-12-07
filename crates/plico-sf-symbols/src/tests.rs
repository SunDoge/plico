use super::*;
use cache::{Cache, Failure};

#[test]
fn filled_variant_precedes_original_and_falls_back_only_on_failure() {
    let mut calls = Vec::new();
    let mut lookup = |name: &str| {
        calls.push(name.to_owned());
        (name == "trash").then_some(7)
    };
    assert_eq!(preferred("trash", true, &mut lookup), Some(7));
    assert_eq!(calls, ["trash.fill", "trash"]);
    assert_eq!(
        preferred("trash", true, |s| Some(s.to_owned())).as_deref(),
        Some("trash.fill")
    );
    assert_eq!(
        preferred("trash", false, |s| Some(s.to_owned())).as_deref(),
        Some("trash")
    );
}

#[test]
fn coverage_is_shared_across_tints_and_bitmaps_across_repeat_requests() {
    let mut cache = Cache::new(1.try_into().unwrap(), 2.try_into().unwrap());
    let color = [30, 40, 235, 170];
    let first = cache
        .get("x", 2, color, Options::default(), |s| {
            assert_eq!(s.px, 8);
            Ok(vec![127; 64])
        })
        .unwrap();
    assert_eq!(first.dimensions(), [8, 8]);
    assert_eq!(&first.pixels()[..4], &[30, 40, 235, 84]);
    let same = cache
        .get("x", 8, color, Options::default(), |_| panic!())
        .unwrap();
    assert!(std::ptr::eq(first.pixels(), same.pixels()));
    cache
        .get("x", 8, [0; 4], Options::default(), |_| panic!())
        .unwrap();
    cache
        .get("big", 1000, color, Options::default(), |s| {
            assert_eq!(s.px, 512);
            Ok(vec![255; 512 * 512])
        })
        .unwrap();
    let reloaded = cache
        .get("x", 8, color, Options::default(), |_| Ok(vec![240; 64]))
        .unwrap();
    assert_eq!(reloaded.pixels()[3], 160);
}

#[test]
fn missing_names_are_bounded_and_transient_errors_can_retry() {
    let mut cache = Cache::new(1.try_into().unwrap(), 1.try_into().unwrap());
    let mut request = |name: &str, px, options, result: fn() -> Result<Vec<u8>, Failure>| {
        cache.get(name, px, [0; 4], options, |_| result())
    };
    let a = Options::default();
    let b = Options {
        natural: true,
        weight: Weight::Heavy,
    };
    assert!(request("a", 8, a, || Err(Failure::Missing)).is_none());
    assert!(request("a", 10, b, || panic!()).is_none());
    assert!(request("b", 10, a, || Err(Failure::Missing)).is_none());
    assert!(request("a", 8, a, || Err(Failure::Unavailable)).is_none());
    assert!(request("a", 8, a, || Ok(vec![255; 64])).is_some());
    assert!(request("a", 8, b, || Err(Failure::Unavailable)).is_none());
}

#[test]
fn fallback_and_empty_symbol_preserve_size_and_accessible_image() {
    use plico::{Engine, Kind, WidgetRole};
    const ICON: SvgAsset =
        SvgAsset::new(r#"<svg viewBox="0 0 2 2"><rect width="2" height="2"/></svg>"#);
    for (fallback, size, kind) in [
        (Some(&ICON), Some(32.), Kind::Svg),
        (None, None, Kind::Image),
    ] {
        let mut engine = Engine::default();
        engine
            .frame_declarations(|cx| {
                legacy_symbol(
                    cx,
                    "plico.nonexistent.symbol",
                    SymbolOptions {
                        size,
                        color: Some(Color::Accent),
                        fallback,
                        fill: true,
                        ..Default::default()
                    },
                );
            })
            .unwrap();
        let node = engine.node(engine.root()).unwrap();
        let square = engine.node(node.children[0]).unwrap();
        let leaf = engine.node(square.children[0]).unwrap();
        assert_eq!(square.style.shrink, 0.);
        assert_eq!(leaf.kind, kind);
        assert_eq!(leaf.style.role, Some(WidgetRole::Image));
        assert_eq!(leaf.semantic_label, Some("plico.nonexistent.symbol"));
        assert_eq!(leaf.style.height, Some(size.unwrap_or(13.)));
        assert_eq!(leaf.style.width, leaf.style.height);
        if fallback.is_some() {
            assert_eq!(leaf.style.foreground, Color::Accent);
            assert!(leaf.style.image_placement.icon_mask);
        } else {
            assert_eq!(engine.bitmap(leaf.entity).unwrap().pixels(), &[0; 4]);
        }
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn unsupported_hosts_have_no_system_catalog_or_artwork() {
    assert!(!available());
    assert!(names().is_empty());
    assert!(image("xmark", 32, [255; 4], Options::default()).is_none());
}

#[test]
fn retained_missing_symbols_keep_their_image_identity_and_layout() {
    use plico_renderer::{PaintCommand, SemanticRole};
    use plico_tree::{TreeTester, TreeView, Ui, widgets::row};

    struct View;
    impl TreeView for View {
        fn show(&mut self, ui: &mut Ui<'_>) {
            const WIDE: SvgAsset = SvgAsset::new(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 4"><rect width="8" height="4" fill="currentColor"/></svg>"#,
            );
            row().gap(4.).show(ui, |ui| {
                symbol(
                    ui,
                    "plico.nonexistent.fallback",
                    SymbolOptions {
                        size: Some(28.),
                        fallback: Some(&WIDE),
                        ..Default::default()
                    },
                );
                symbol(
                    ui,
                    "plico.nonexistent.empty",
                    SymbolOptions {
                        size: Some(32.),
                        ..Default::default()
                    },
                );
            });
        }
    }
    let tester = TreeTester::new(View);
    for (name, side) in [
        ("plico.nonexistent.fallback", 28.),
        ("plico.nonexistent.empty", 32.),
    ] {
        let node = tester.find(name).unwrap();
        assert_eq!(node.role, SemanticRole::Image);
        assert_eq!(
            [
                node.bounds[2] - node.bounds[0],
                node.bounds[3] - node.bounds[1]
            ],
            [side; 2]
        );
    }
    let scene = tester.scene.flattened();
    let transforms: Vec<_> = scene
        .commands
        .iter()
        .filter_map(|command| match command {
            PaintCommand::Svg { transform, .. } => Some(transform.as_coeffs()),
            _ => None,
        })
        .collect();
    assert_eq!(transforms.len(), 1);
    assert_eq!(transforms[0][0], 3.5);
    assert_eq!(transforms[0][3], 3.5);
    assert_eq!(transforms[0][5], 7.);
}

#[cfg(target_os = "macos")]
#[test]
fn system_artwork_is_centered_and_responds_to_weight_size_and_variant() {
    assert!(available());
    assert!(names().iter().any(|name| name == "gearshape"));
    assert!(image("plico.nonexistent.symbol", 48, [255; 4], Options::default()).is_none());
    let ink = |name, drawing| {
        let bitmap = image(name, 48, [64, 32, 190, 255], drawing).unwrap();
        let (mut left, mut top, mut right, mut bottom, mut total) = (48, 48, 0, 0, 0u32);
        for (i, pixel) in bitmap.pixels().as_chunks::<4>().0.iter().enumerate() {
            if pixel[3] > 0 {
                assert_eq!(pixel[..3], [64, 32, 190]);
                left = left.min(i % 48);
                right = right.max(i % 48);
                top = top.min(i / 48);
                bottom = bottom.max(i / 48);
                total += u32::from(pixel[3]);
            }
        }
        assert!(total > 0);
        (left, top, right, bottom, total)
    };
    let normal = Options::default();
    for name in [
        "xmark",
        "gearshape",
        "rectangle.split.2x1",
        "chevron.down",
        "square.and.arrow.up",
    ] {
        let (left, top, right, bottom, _) = ink(name, normal);
        assert!((40..=44).contains(&(1 + (right - left).max(bottom - top))));
        assert!(left.abs_diff(47 - right) <= 1 && top.abs_diff(47 - bottom) <= 1);
    }
    let (left, _, right, _, regular) = ink("xmark", normal);
    let (l, _, r, _, _) = ink(
        "xmark",
        Options {
            natural: true,
            ..normal
        },
    );
    assert!(r - l < right - left);
    assert!(
        ink(
            "xmark",
            Options {
                weight: Weight::Bold,
                ..normal
            }
        )
        .4 > regular
    );
    assert!(ink("trash.fill", normal).4 > ink("trash", normal).4);
}

#[cfg(target_os = "macos")]
#[test]
fn bitmap_requests_share_storage_across_threads_and_tint_the_same_mask() {
    let bitmap = image("gearshape", 48, [255; 4], Options::default()).unwrap();
    let same = std::thread::spawn(|| image("gearshape", 48, [255; 4], Options::default()).unwrap())
        .join()
        .unwrap();
    assert!(std::ptr::eq(bitmap.pixels(), same.pixels()));
    let tinted = image("gearshape", 48, [200, 40, 90, 128], Options::default()).unwrap();
    for (mask, color) in bitmap
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(tinted.pixels().as_chunks::<4>().0)
    {
        assert_eq!(color[3], (u16::from(mask[3]) * 128 / 255) as u8);
    }
}
