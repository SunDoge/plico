use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{FrameSource, Scene, SemanticAction, SemanticRole, TextContext};
use plico_tree::TreeSource;
use std::time::Duration;

#[test]
fn retained_and_split_paths_render_identical_pixels_for_widgets() {
    check(Page::Controls);
}

#[test]
fn retained_and_split_paths_render_identical_pixels_for_shader_and_theme_retarget() {
    check(Page::Motion);
}

fn check(page: Page) {
    let clock = plico::VirtualClock::default();
    let source = || {
        let mut app = RetainedGallery::default();
        app.shell.navigation.go(page);
        TreeSource::with_clock(app, clock.clone())
    };
    let mut split = source();
    let mut combined = source();
    let mut split_text = TextContext::new();
    let mut combined_text = TextContext::new();
    let mut left = Scene::new();
    let mut right = Scene::new();
    for phase in 0..5 {
        if phase == 1 && page == Page::Controls {
            for source in [&mut split, &mut combined] {
                let target = source
                    .semantics()
                    .node_by_role(SemanticRole::Button, "Increment", None)
                    .unwrap()
                    .id;
                assert!(source.handle_semantic_action(SemanticAction::Focus { target }));
            }
        }
        if phase == 2 {
            for source in [&mut split, &mut combined] {
                source.update(|view| view.shell.dark = true);
            }
        }

        let placed = split.build_frame(&mut split_text, 640, 740);
        assert!(
            placed.is_empty(),
            "Tree must not materialize legacy placed nodes"
        );
        split.paint_scene(&mut left, &mut split_text, (640, 740), 1.);
        let (count, ..) = combined
            .render_frame(&mut right, &mut combined_text, (640, 740), 1.)
            .unwrap();
        assert!(count > 0, "combined frame must report retained nodes");

        let left_pixels =
            plico_shell::renderer::render_to_image(&left, 640, 740, split.base_color()).unwrap();
        let right_pixels =
            plico_shell::renderer::render_to_image(&right, 640, 740, combined.base_color())
                .unwrap();
        assert_eq!(
            left_pixels.as_raw(),
            right_pixels.as_raw(),
            "{page:?} phase {phase}"
        );

        clock.advance(Duration::from_millis(100)).unwrap();
    }
}
