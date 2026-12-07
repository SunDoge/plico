use gallery::component_preview::ComponentPreview;
use plico::Theme;
use plico_renderer::PaintCommand;
use plico_tree::TreeTester;

fn preview(slug: &str) -> TreeTester<gallery::component_preview::PreviewView> {
    let view = ComponentPreview::from_slug(slug)
        .unwrap()
        .tree_view(Theme::dark())
        .expect("preview must use the retained tree");
    TreeTester::new(view)
}

#[test]
fn backdrop_preview_draws_uniform_and_progressive_shader_passes() {
    let tester = preview("backdrop-blur");
    let scene = tester.scene.flattened();
    let passes: Vec<_> = scene
        .commands
        .iter()
        .enumerate()
        .filter_map(|(index, command)| match command {
            PaintCommand::Shader { effect, .. } => Some((index, effect)),
            _ => None,
        })
        .collect();

    assert_eq!(passes.len(), 2);
    for (mode, (index, effect)) in passes.into_iter().enumerate() {
        assert!(effect.reads_backdrop());
        assert_eq!(effect.prefilter_backdrop(), Some(8.));
        assert_eq!(effect.uniform_words()[4..6], [8., mode as f32]);
        assert!(matches!(
            scene.commands[index - 1],
            PaintCommand::PushClip { .. }
        ));
        assert!(matches!(scene.commands[index + 1], PaintCommand::PopLayer));
    }
}

#[test]
fn liquid_glass_preview_keeps_a_scene_backed_surface() {
    let scene = preview("liquid-glass").scene.flattened();
    assert!(scene.commands.iter().any(|command| {
        matches!(command, PaintCommand::Shader { effect, .. } if effect.reads_backdrop() && effect.is_regular_glass())
    }));
}

#[cfg(all(feature = "wgpu", target_os = "linux"))]
#[test]
#[ignore = "requires a working wgpu adapter"]
fn retained_material_previews_render_through_wgpu() {
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    for slug in ["image", "shader", "backdrop-blur", "liquid-glass"] {
        let tester = preview(slug);
        let pixels = renderer
            .render_scene(&tester.scene, [800, 600], [1.; 4], false)
            .unwrap_or_else(|error| panic!("{slug}: {error}"));
        let pixel = |x: usize, y: usize| {
            let offset = (y * 800 + x) * 4;
            &pixels[offset..offset + 3]
        };
        if slug == "backdrop-blur" {
            // The stripe boundary at x=312 is crisp above the blur window.
            assert_ne!(pixel(313, 300), pixel(313, 230), "{slug}");
        } else {
            assert_ne!(pixel(400, 300), pixel(0, 0), "{slug}");
        }
    }
}

#[cfg(all(feature = "wgpu", target_os = "linux"))]
#[test]
#[ignore = "requires a working wgpu adapter"]
fn retained_picture_replacements_render_different_pixels_while_in_flight() {
    use std::time::Duration;

    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    for (slug, old_label, next_label) in [
        ("image--crossfade", "Shore", "Ridge"),
        ("icons--replacement", "Sun", "Moon"),
    ] {
        let mut tester = preview(slug);
        let picture_pixels = |renderer: &mut plico_wgpu::Renderer, tester: &TreeTester<_>| {
            let rgba = renderer
                .render_scene(&tester.scene, [800, 600], [1.; 4], false)
                .unwrap_or_else(|error| panic!("{slug}: {error}"));
            (305..340)
                .flat_map(|y| &rgba[(y * 800 + 385) * 4..(y * 800 + 415) * 4])
                .copied()
                .collect::<Vec<_>>()
        };
        let before = picture_pixels(&mut renderer, &tester);
        assert!(tester.semantics().nodes.iter().any(|node| {
            node.role == plico_renderer::SemanticRole::Image
                && node.label.as_deref() == Some(old_label)
        }));
        tester.click(next_label);
        assert!(tester.frame_pending());
        assert_eq!(picture_pixels(&mut renderer, &tester), before, "{slug}");
        tester.advance(Duration::from_millis(60));
        let moving = picture_pixels(&mut renderer, &tester);
        tester.advance(Duration::from_secs(1));
        let after = picture_pixels(&mut renderer, &tester);
        assert_ne!(moving, before, "{slug}");
        assert_ne!(moving, after, "{slug}");
        assert!(!tester.frame_pending());
    }
}
