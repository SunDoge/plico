use plico_example_icons as icons;
use plico_renderer::svg::{SvgImage, usvg};
use plico_renderer::{FrameSource, PaintCommand, PictureSource, SemanticRole};
use plico_tree::{Size, TreeTester, prelude::*};
use std::{sync::Arc, time::Duration};
fn stroke(group: &usvg::Group) -> Option<u32> {
    for node in group.children() {
        match node {
            usvg::Node::Path(path) => {
                if let Some(stroke) = path.stroke()
                    && let usvg::Paint::Color(c) = stroke.paint()
                {
                    return Some((c.red as u32) << 16 | (c.green as u32) << 8 | c.blue as u32);
                }
            }
            usvg::Node::Group(g) => {
                if let Some(c) = stroke(g) {
                    return Some(c);
                }
            }
            _ => {}
        }
    }
    None
}
#[test]
fn representative_lucide_icons_parse_and_current_color_preserves_explicit_paints() {
    for asset in [
        plico::icons::CHECK,
        icons::PLUS,
        icons::ROTATE_CCW,
        icons::SAVE,
        icons::ARCHIVE,
        icons::ARCHIVE_RESTORE,
        icons::FOLDER,
        icons::LAYOUT_GRID,
        icons::SLIDERS_HORIZONTAL,
        icons::SPARKLES,
        plico::icons::CHEVRON_RIGHT,
        icons::MOON,
        icons::SUN,
        icons::LOCK,
    ] {
        let parsed = SvgImage::parse_with_current_color(asset.source(), 0x123456).unwrap();
        assert_eq!(parsed.size(), [24., 24.]);
        assert_eq!(stroke(parsed.document().0.root()), Some(0x123456));
    }
    let fixed=SvgImage::parse_with_current_color(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M1 1h20" stroke="#abcdef"/></svg>"##,0x123456).unwrap();
    assert_eq!(stroke(fixed.document().0.root()), Some(0xabcdef));
}
#[test]
fn icons_inherit_foreground_and_share_one_document_across_colors_and_themes() {
    struct Demo(bool);
    impl TreeView for Demo {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().align(Align::Start).show(ui, |ui| {
                button("Save").primary().show_children(ui, |ui| {
                    row().show(ui, |ui| {
                        icon(&icons::SAVE).show(ui);
                        icon(&icons::SAVE).show(ui);
                        text("Save").show(ui);
                    });
                });
                row().text_color(Color::Border).show(ui, |ui| {
                    icon(&icons::SAVE).show(ui);
                    icon(&icons::SAVE).color(Color::Accent).show(ui);
                });
            });
        }

        fn theme(&self) -> Theme {
            if self.0 {
                Theme::dark()
            } else {
                Theme::light()
            }
        }
    }

    let mut ui = TreeTester::with_viewport(Demo(false), Size::new(480., 400.));
    let mut shared = None;
    for dark in [false, true] {
        ui.source.update(|view| view.0 = dark);
        ui.frame();
        let theme = if dark { Theme::dark() } else { Theme::light() };
        let scene = ui.scene.flattened();
        let icons: Vec<_> = scene
            .commands
            .iter()
            .filter_map(|command| match command {
                PaintCommand::FilteredPicture {
                    source: PictureSource::Svg(document),
                    tint: Some(tint),
                    ..
                } => Some((document, tint)),
                _ => None,
            })
            .collect();
        assert_eq!(icons.len(), 4);
        for ((document, tint), expected) in
            icons
                .iter()
                .zip([theme.on_accent, theme.on_accent, theme.border, theme.accent])
        {
            let first = shared.get_or_insert_with(|| Arc::clone(&document.0));
            assert!(Arc::ptr_eq(first, &document.0));
            let [r, g, b, _] = tint.to_rgba8().to_u8_array();
            assert_eq!(u32::from_be_bytes([0, r, g, b]), expected);
        }
    }
}

#[test]
fn icons_follow_font_size_and_keep_the_artwork_aspect_in_a_stretched_column() {
    static WIDE: plico::SvgAsset = plico::SvgAsset::new(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 4"><rect width="8" height="4"/></svg>"#,
    );
    struct Demo(f32);
    impl TreeView for Demo {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().width(180.).font_size(self.0).show(ui, |ui| {
                // The manual dependency stays constant while the inherited size changes.
                ui.memo((), |ui| icon(&WIDE).aria_label("Inherited size").show(ui));
                let name = if self.0 == 13. { "Save" } else { "" };
                icon(&WIDE).size(25., 16.).aria_label(name).show(ui);
                svg(&WIDE).size(8., 4.).aria_label("SVG").show(ui);
                icon(&WIDE)
                    .font_size(7.)
                    .aria_label("Explicit font size")
                    .show(ui);
            });
        }
    }
    let mut ui = TreeTester::with_viewport(Demo(13.), Size::new(200., 120.));
    for em in [13., 21.] {
        ui.source.update(|view| view.0 = em);
        ui.frame();
        let semantics = ui.semantics();
        let size = |label| {
            let [x0, y0, x1, y1] = semantics
                .node_by_role(SemanticRole::Image, label, None)?
                .bounds;
            Some([x1 - x0, y1 - y0])
        };
        assert_eq!(size("Inherited size"), Some([2. * em, em]));
        assert_eq!(size("Save"), (em == 13.).then_some([25., 16.]));
        assert_eq!(size("SVG"), Some([8., 4.]));
        assert_eq!(size("Explicit font size"), Some([14., 7.]));
    }
}

#[test]
fn checkbox_animates_vector_check_with_theme_color_and_keeps_layout() {
    struct Checkbox {
        checked: bool,
        dark: bool,
        visible: bool,
    }
    impl TreeView for Checkbox {
        fn show(&mut self, ui: &mut Ui<'_>) {
            if self.visible {
                column().align(Align::Start).show(ui, |ui| {
                    checkbox("Choice", &mut self.checked).show(ui);
                });
            }
        }

        fn theme(&self) -> Theme {
            let mut theme = if self.dark {
                Theme::dark()
            } else {
                Theme::light()
            };
            theme.metrics = Metrics::compact();
            theme
        }
    }
    let mut ui = TreeTester::with_viewport(
        Checkbox {
            checked: false,
            dark: false,
            visible: true,
        },
        Size::new(480., 400.),
    );
    let check_color = |ui: &TreeTester<Checkbox>| {
        ui.scene.flattened().commands.iter().find_map(|command| {
            if let PaintCommand::Stroke {
                shape,
                brush: peniko::Brush::Solid(color),
                ..
            } = command
                && shape.primitive().is_none()
            {
                let [r, g, b, _] = color.to_rgba8().to_u8_array();
                return Some(u32::from_be_bytes([0, r, g, b]));
            }
            None
        })
    };

    assert!(check_color(&ui).is_none());
    ui.source.update(|view| view.checked = true);
    ui.frame();
    ui.advance(Duration::from_millis(70));
    assert_eq!(check_color(&ui), Some(Theme::light().on_accent));
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    ui.advance(Duration::from_millis(70));
    assert_eq!(check_color(&ui), Some(Theme::light().on_accent));
    assert!(!ui.scene.flattened().commands.iter().any(|command| {
        matches!(
            command,
            PaintCommand::Svg { .. } | PaintCommand::FilteredPicture { .. }
        )
    }));
    assert!(!ui.source.has_anim());
    ui.source.update(|view| view.dark = true);
    ui.frame();
    assert_eq!(check_color(&ui), Some(Theme::dark().on_accent));
    ui.source.update(|view| view.checked = false);
    ui.frame();
    ui.advance(Duration::from_millis(140));
    assert!(check_color(&ui).is_none());
    ui.source.update(|view| view.visible = false);
    ui.frame();
    assert!(ui.find("Choice").is_none());
}

#[test]
fn generated_control_icons_parse_without_a_runtime_registry() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("plico/src");
    let source: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("icons.rs.json")).unwrap()).unwrap();
    // Parse the committed generated literals, never the optional download cache.
    // This is test-only enumeration; applications have no all-icons registry.
    let rust = include_str!("../../plico/src/icons.rs");
    let mut remaining = rust;
    let mut count = 0;
    while let Some((_, literal)) = remaining.split_once("SvgAsset::new(") {
        let literal = literal.trim_start().strip_prefix('r').unwrap();
        let (hashes, literal) = literal.split_once('"').unwrap();
        assert!(!hashes.is_empty() && hashes.chars().all(|c| c == '#'));
        let ending = format!("\"{hashes}");
        let (xml, rest) = literal.split_once(&ending).unwrap();
        remaining = rest;
        let svg = SvgImage::parse_with_current_color(xml, 0x123456)
            .unwrap_or_else(|error| panic!("icon {count}: {error}"));
        assert_eq!(svg.size(), [24., 24.], "icon {count}");
        count += 1;
    }
    assert_eq!(count, source["files"].as_object().unwrap().len());
}

#[cfg(feature = "wgpu")]
#[test]
fn rotating_a_wide_icon_keeps_its_center_and_reuses_equivalent_angles() {
    static BAR: plico::SvgAsset = plico::SvgAsset::new(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 4"><rect width="20" height="4" fill="blue"/></svg>"#,
    );
    struct Bar(f32);
    impl TreeView for Bar {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().padding(12.).show(ui, |ui| {
                icon(&BAR)
                    .size(20., 4.)
                    .color(Color::Literal(0xff0000))
                    .rotate(self.0)
                    .aria_label("Bar")
                    .show(ui);
            });
        }
    }
    let mut ui = TreeTester::with_viewport(Bar(0.), Size::new(44., 32.));
    ui.source = ui.source.with_background(peniko::Color::TRANSPARENT);
    let mut gpu = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut uploads = None;
    for angle in [0., 90., -270., 450.01, 0.] {
        ui.source.update(|bar| bar.0 = angle);
        ui.frame();
        let semantic = ui.semantics();
        let bar = semantic
            .node_by_role(plico_renderer::SemanticRole::Image, "Bar", None)
            .unwrap();
        assert_eq!(bar.bounds, [12., 12., 32., 16.]);
        let pixels = gpu
            .render_scene(&ui.scene, [44, 32], [0.; 4], true)
            .unwrap();
        for (x, y, visible) in [(22, 14, true), (14, 14, angle == 0.), (22, 6, angle != 0.)] {
            let i = 4 * (44 * y + x);
            assert_eq!(
                &pixels[i..i + 4],
                if visible { &[255, 0, 0, 255] } else { &[0; 4] },
                "angle={angle} at {x},{y}"
            );
        }
        if angle != 0. {
            let count = gpu.image_cache_stats().2;
            assert_eq!(count, *uploads.get_or_insert(count));
        }
    }
}
