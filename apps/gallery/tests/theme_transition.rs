#![cfg(all(feature = "desktop", not(target_arch = "wasm32")))]

use std::time::Duration;

use gallery::{Page, retained_gallery::RetainedGallery};
use plico::VirtualClock;
use plico_renderer::{
    FrameSource, Scene, SemanticAction, SemanticRole, TextContext, UiEvent, WindowMetrics,
};
use plico_tree::{TreeSource, prelude::*};

struct Counting {
    gallery: RetainedGallery,
    calls: usize,
}

impl TreeView for Counting {
    fn theme(&self) -> Theme {
        self.gallery.theme()
    }

    fn theme_transition_duration(&self) -> Duration {
        self.gallery.theme_transition_duration()
    }

    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        self.gallery.show(ui);
    }
}

#[test]
fn animated_theme_reuses_scene_and_accepts_events_without_stale_geometry() {
    let clock = VirtualClock::default();
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.go(Page::Controls);
    let mut source = TreeSource::with_clock(Counting { gallery, calls: 0 }, clock.clone());
    source.set_semantics_enabled(true);
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let frame = |source: &mut TreeSource<Counting>, text: &mut TextContext, scene: &mut Scene| {
        source.render_frame(scene, text, (920, 780), 1.).unwrap();
    };

    frame(&mut source, &mut text, &mut scene);
    let dark_switch = source
        .semantics()
        .expect_node(SemanticRole::Switch, "Dark theme")
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Click {
        target: dark_switch
    }));
    frame(&mut source, &mut text, &mut scene);
    assert_eq!(
        source.tree.theme().surface,
        plico_ui::desktop_theme(true).surface
    );
    assert!(source.has_anim());

    let geometry = |source: &mut TreeSource<Counting>| {
        source
            .semantics()
            .nodes
            .iter()
            .map(|node| (node.id, node.bounds))
            .collect::<Vec<_>>()
    };
    let before = geometry(&mut source);
    let calls = source.view().calls;
    let mut frames = vec![scene.clone()];
    for delta in [100, 100] {
        clock.advance(Duration::from_millis(delta)).unwrap();
        frame(&mut source, &mut text, &mut scene);
        assert_eq!(
            source.view().calls,
            calls,
            "animation must not re-declare the app"
        );
        assert_eq!(source.tree.last_layout_runs(), 0);
        assert_eq!(geometry(&mut source), before);
        frames.push(scene.clone());
    }
    assert!(!source.has_anim());
    assert_ne!(frames[0], frames[1]);
    assert_ne!(frames[1], frames[2]);
    if let Ok(directory) = std::env::var("PLICO_THEME_REPORT_DIR") {
        std::fs::create_dir_all(&directory).unwrap();
        for (ms, scene) in [0, 100, 200].into_iter().zip(&frames) {
            plico_shell::renderer::render_to_png(
                scene,
                920,
                780,
                source.base_color(),
                &format!("{directory}/{ms}.png"),
            )
            .unwrap();
        }
    }

    // Start the reverse transition, then dispatch an action before its next display tick.
    assert!(source.handle_semantic_action(SemanticAction::Click {
        target: dark_switch
    }));
    frame(&mut source, &mut text, &mut scene);
    assert!(source.has_anim());
    let target = source
        .semantics()
        .expect_node(SemanticRole::Button, "Increment")
        .id;
    let calls = source.view().calls;
    assert!(source.handle_semantic_action(SemanticAction::Click { target }));
    source.prepare_for_event(&mut text).unwrap();
    frame(&mut source, &mut text, &mut scene);
    assert!(source.view().calls > calls);
    let expected = gallery::i18n::count_message(
        source.view().gallery.shell.navigation.language,
        "clicked-count",
        1,
    );
    assert!(
        source
            .semantics()
            .nodes
            .iter()
            .any(|n| n.label.as_deref() == Some(expected.as_str()))
    );

    source.handle_event(UiEvent::WindowMetrics(WindowMetrics {
        reduced_motion: true,
        ..Default::default()
    }));
    frame(&mut source, &mut text, &mut scene);
    assert!(!source.has_anim());
    assert!(source.handle_semantic_action(SemanticAction::Click {
        target: dark_switch
    }));
    frame(&mut source, &mut text, &mut scene);
    assert_eq!(
        source.tree.theme().surface,
        plico_ui::desktop_theme(true).surface
    );
    assert!(!source.has_anim());
}
