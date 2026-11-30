#[allow(dead_code)]
#[path = "support/icons.rs"]
mod icons;
use plico::{VirtualClock, prelude::*};
use plico_desktop::{HostView, Source};
use plico_renderer::svg::{SvgImage, usvg};
use plico_renderer::{FrameSource, PaintCommand, TextContext};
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
#[derive(Default)]
struct Demo {
    checked: bool,
    dark: bool,
    compact: bool,
    visible: bool,
}
impl HostView for Demo {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        if self.visible {
            checkbox(cx, "Choice", &mut self.checked);
            button(cx).text("Save").primary().children(|cx| {
                icon(cx, &icons::SAVE);
                icon(cx, &icons::SAVE);
                text(cx, "Save");
            });
            icon(cx, &icons::SAVE).color(Color::Accent);
        }
    }
    fn theme(&self) -> Theme {
        let mut theme = if self.dark {
            Theme::dark()
        } else {
            Theme::light()
        };
        if self.compact {
            theme.metrics = Metrics::compact();
        }
        theme
    }
}
fn check_color(s: &Source<Demo>) -> Option<u32> {
    let scene = s
        .placed_nodes()
        .iter()
        .find(|n| n.paint.text.as_deref() == Some("Choice"))?
        .paint
        .widget
        .as_ref()?;
    scene.commands.iter().find_map(|c| {
        if let PaintCommand::Stroke {
            shape,
            brush: peniko::Brush::Solid(color),
            ..
        } = c
            && shape.primitive().is_none()
        {
            let [r, g, b, _] = color.to_rgba8().to_u8_array();
            return Some(u32::from_be_bytes([0, r, g, b]));
        }
        None
    })
}
#[test]
fn representative_lucide_icons_parse_and_current_color_preserves_explicit_paints() {
    for asset in [
        icons::CHECK,
        icons::PLUS,
        icons::ROTATE_CCW,
        icons::SAVE,
        icons::ARCHIVE,
        icons::ARCHIVE_RESTORE,
        icons::FOLDER,
        icons::LAYOUT_GRID,
        icons::SLIDERS_HORIZONTAL,
        icons::SPARKLES,
        icons::CHEVRON_RIGHT,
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
    let mut source = Source::new(Demo {
        visible: true,
        ..Default::default()
    });
    let mut text = TextContext::new();
    for dark in [false, true] {
        source.update(|view| view.dark = dark);
        let nodes = source.build_frame(&mut text, 480, 400);
        let theme = if dark { Theme::dark() } else { Theme::light() };
        let icons: Vec<_> = nodes
            .iter()
            .filter_map(|n| Some((n.paint.svg.as_ref()?.document(), n.paint.text_color)))
            .collect();
        assert_eq!(icons.len(), 3);
        for ((document, tint), expected) in
            icons
                .iter()
                .zip([theme.on_accent, theme.on_accent, theme.accent])
        {
            assert!(Arc::ptr_eq(&icons[0].0.0, &document.0));
            let [r, g, b, _] = tint.to_rgba8().to_u8_array();
            assert_eq!(u32::from_be_bytes([0, r, g, b]), expected);
        }
        assert_eq!(
            source.frame_diagnostics().backend.svg_parses,
            if dark { 0 } else { 1 }
        );
    }
}
#[test]
fn icons_follow_font_size_and_keep_the_artwork_aspect_in_a_stretched_column() {
    static WIDE: plico::SvgAsset = plico::SvgAsset::new(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 4"><rect width="8" height="4"/></svg>"#,
    );
    struct Demo(u16);
    impl HostView for Demo {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).width(180.).font_size(self.0).children(|cx| {
                icon(cx, &WIDE);
                let name = if self.0 == 13 { "Save" } else { "" };
                icon(cx, &WIDE).size(25., 16.).aria_label(name);
                svg(cx, &WIDE).size(8., 4.);
                icon(cx, &WIDE).font_size(7);
            });
        }
    }
    let mut source = Source::new(Demo(13));
    let mut text = TextContext::new();
    for em in [13, 21] {
        source.update(|view| view.0 = em);
        let nodes = source.build_frame(&mut text, 200, 120);
        let sizes: Vec<_> = nodes
            .iter()
            .filter(|n| n.paint.svg.is_some())
            .map(|n| n.content_size)
            .collect();
        let h = f32::from(em);
        assert_eq!(sizes, [[2. * h, h], [25., 16.], [8., 4.], [14., 7.]]);
        let semantics = source.semantics();
        assert_eq!(
            semantics
                .node_by_role(plico_renderer::SemanticRole::Image, "Save", None)
                .is_some(),
            em == 13
        );
    }
}
#[test]
fn checkbox_animates_vector_check_with_theme_color_and_keeps_layout() {
    let clock = VirtualClock::default();
    let mut s = Source::with_clock(
        Demo {
            visible: true,
            compact: true,
            ..Default::default()
        },
        clock.clone(),
    );
    let mut tcx = TextContext::new();
    s.set_theme_transition_duration(Duration::ZERO);
    s.build_frame(&mut tcx, 480, 400);
    assert!(check_color(&s).is_none());
    s.update(|view| view.checked = true);
    s.build_frame(&mut tcx, 480, 400);
    clock.set(Duration::from_millis(70)).unwrap();
    s.build_frame(&mut tcx, 480, 400);
    assert_eq!(check_color(&s), Some(Theme::light().on_accent));
    assert_eq!(s.frame_diagnostics().backend.layout_runs, 0);
    clock.set(Duration::from_millis(140)).unwrap();
    s.build_frame(&mut tcx, 480, 400);
    assert_eq!(check_color(&s), Some(Theme::light().on_accent));
    assert_eq!(s.frame_diagnostics().backend.svg_parses, 0);
    assert!(!s.has_anim());
    s.update(|view| view.dark = true);
    s.build_frame(&mut tcx, 480, 400);
    assert_eq!(check_color(&s), Some(Theme::dark().on_accent));
    s.update(|view| view.checked = false);
    s.build_frame(&mut tcx, 480, 400);
    clock.set(Duration::from_millis(280)).unwrap();
    s.build_frame(&mut tcx, 480, 400);
    assert!(check_color(&s).is_none());
    s.update(|view| view.visible = false);
    s.build_frame(&mut tcx, 480, 400);
    assert!(s.svg_diagnostics().next().is_none());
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
    impl HostView for Bar {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).padding(12.).children(|cx| {
                icon(cx, &BAR)
                    .size(20., 4.)
                    .color(Color::Literal(0xff0000))
                    .rotate(self.0);
            });
        }
    }
    let mut source = Source::new(Bar(0.)).with_background(peniko::Color::TRANSPARENT);
    let mut text = TextContext::new();
    let mut gpu = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut uploads = None;
    for angle in [0., 90., -270., 450.01, 0.] {
        source.update(|bar| bar.0 = angle);
        let nodes = source.build_frame(&mut text, 44, 32);
        let bar = nodes.iter().find(|n| n.paint.svg.is_some()).unwrap();
        assert_eq!(bar.content_size, [20., 4.]);
        let mut scene = plico_renderer::Scene::new();
        source.paint_scene(&mut scene, &nodes, &mut text, (44, 32), 1.);
        let pixels = gpu.render_scene(&scene, [44, 32], [0.; 4], true).unwrap();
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
