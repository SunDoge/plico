#![cfg(feature = "host")]

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{FrameSource, PaintCommand, Point, Scene, SemanticAction, SemanticRole};
use plico_tree::{Size, TreeTester};
use std::time::Duration;

type GalleryTester = TreeTester<RetainedGallery>;

fn gallery() -> GalleryTester {
    TreeTester::with_viewport(RetainedGallery::default(), Size::new(1120., 820.))
}

fn heading_x(driver: &GalleryTester) -> f32 {
    driver
        .semantics()
        .node_by_role(SemanticRole::Label, "Workspace / Gallery", None)
        .expect("Workspace / Gallery disappeared")
        .bounds[0]
}

#[test]
fn sidebar_moves_content_in_one_direction_per_toggle() {
    let mut ui = gallery();
    let expanded = heading_x(&ui);
    for (direction, label) in [(-1., "collapse"), (1., "expand")] {
        let start = heading_x(&ui);
        ui.click("Toggle navigation");
        let mut previous = start;
        let mut moving_frames = 0;
        for _ in 0..30 {
            ui.advance(Duration::from_millis(10));
            let current = heading_x(&ui);
            let progress = direction * (current - previous);
            assert!(
                progress >= -0.01,
                "{label}: heading moved from {previous} to {current} DIP"
            );
            moving_frames += usize::from(progress > 0.01);
            previous = current;
        }
        let end = heading_x(&ui);
        assert!(
            (direction * (end - start) - 160.).abs() < 1.,
            "{label}: expected 160 DIP travel, got {start} to {end}"
        );
        assert!(moving_frames > 1, "{label}: jumped to the endpoint");
        assert!(!ui.frame_pending());
    }
    assert_eq!(heading_x(&ui), expanded);
}

#[test]
fn expanding_never_squeezes_the_header_title() {
    let mut ui = gallery();
    let expanded = ui.text_bounds("plico").expect("expanded title");
    assert!(expanded.width() >= 40., "expanded title is too narrow");
    ui.click("Toggle navigation");
    assert!(ui.settle_for(40, Duration::from_millis(10)));
    ui.click("Toggle navigation");
    for _ in 0..25 {
        ui.advance(Duration::from_millis(10));
        let title = ui.text_bounds("plico").expect("mounted title");
        assert_eq!(
            title.width(),
            expanded.width(),
            "title reflowed during sidebar expansion"
        );
    }
    assert_eq!(ui.text_bounds("plico"), Some(expanded));
}

#[test]
fn gallery_navigation_matches_a_cold_replay() {
    let mut live = gallery();
    let steps: [fn(&mut GalleryTester); 4] = [
        |ui| {
            let snapshot = ui.semantics();
            let target = snapshot
                .node_by_role(SemanticRole::TreeItem, "Controls", None)
                .unwrap()
                .id;
            assert!(
                ui.source
                    .handle_semantic_action(SemanticAction::Click { target })
            );
            ui.frame();
        },
        |ui| ui.advance(Duration::from_millis(80)),
        |ui| ui.resize(960, 720),
        |ui| assert!(ui.settle_for(30, Duration::from_millis(10))),
    ];
    let project = |ui: &GalleryTester| {
        let snapshot = ui.semantics();
        snapshot
            .nodes
            .iter()
            .map(|node| {
                let [x0, y0, x1, y1] = node.bounds;
                let hit = ui.source.hit_test(Point {
                    x: f64::from((x0 + x1) * 0.5),
                    y: f64::from((y0 + y1) * 0.5),
                });
                let hit_index =
                    hit.and_then(|id| snapshot.nodes.iter().position(|n| n.id == id.raw()));
                (
                    node.role,
                    node.label.clone(),
                    node.bounds,
                    node.disabled,
                    node.states,
                    hit_index,
                )
            })
            .collect::<Vec<_>>()
    };
    for (index, step) in steps.iter().enumerate() {
        step(&mut live);
        let mut replay = gallery();
        for step in &steps[..=index] {
            step(&mut replay);
        }
        assert_eq!(
            project(&live),
            project(&replay),
            "semantics and hit testing after step {index}"
        );
        assert_same_commands(&live.scene, &replay.scene);
    }
    assert_eq!(live.view().shell.navigation.page(), Page::Controls);
    assert!(
        live.semantics()
            .node_by_role(SemanticRole::Button, "Increment", None)
            .is_some()
    );
}

fn assert_same_commands(left: &Scene, right: &Scene) {
    let left = left.flattened();
    let right = right.flattened();
    assert_eq!(left.commands.len(), right.commands.len());
    for (index, (left, right)) in left.commands.iter().zip(right.commands.iter()).enumerate() {
        let describe = |command: &PaintCommand| {
            let desc = format!("{command:?}");
            if let PaintCommand::GlyphRun { font, .. } = command {
                // Independent font caches assign separate IDs to the same font bytes.
                desc.replace(&format!("Blob {{ id: {},", font.data.id()), "Blob { id: _,")
            } else {
                desc
            }
        };
        if let (PaintCommand::GlyphRun { font: a, .. }, PaintCommand::GlyphRun { font: b, .. }) =
            (left, right)
        {
            assert!(
                a.data.as_ref() == b.data.as_ref(),
                "glyph font changed at command {index}"
            );
        }
        assert_eq!(describe(left), describe(right), "paint command {index}");
    }
}

#[cfg(feature = "inspector")]
#[test]
fn f12_toggles_the_inspector_alongside_the_gallery() {
    use gallery::Gallery;
    use plico_desktop::testing::Tester;
    let mut ui = Tester::new(Gallery::default(), 1120, 820).unwrap();
    assert!(ui.get_by_role(SemanticRole::Tree, "Elements").is_err());
    ui.key("F12").unwrap();
    assert!(ui.get_by_role(SemanticRole::Tree, "Elements").is_ok());
    ui.key("F12").unwrap();
    assert!(ui.get_by_role(SemanticRole::Tree, "Elements").is_err());
}

#[cfg(feature = "inspector")]
#[test]
fn pick_shortcut_opens_the_closed_dock_and_escape_disarms_it() {
    use gallery::Gallery;
    use plico::{KeyEvent, KeyPhase, Modifiers};
    use plico_desktop::testing::Command;
    use plico_desktop::testing::Tester;
    let mut ui = Tester::new(Gallery::default(), 1120, 820).unwrap();
    ui.execute(Command::KeyEvent {
        event: KeyEvent::logical(
            KeyPhase::Down,
            "c",
            Modifiers::SHIFT.union(if cfg!(target_os = "macos") {
                Modifiers::META
            } else {
                Modifiers::CONTROL
            }),
        ),
    })
    .unwrap();
    let picked = |ui: &Tester<Gallery>| {
        ui.get_by_role(SemanticRole::Button, "Pick element")
            .unwrap()
            .states
            .pressed
    };
    use plico_renderer::SemanticToggleState::{Off, On};
    assert_eq!(picked(&ui), Some(On));
    ui.key("Escape").unwrap();
    assert_eq!(picked(&ui), Some(Off));
}
