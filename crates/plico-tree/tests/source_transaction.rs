use plico_renderer::{FrameSource, Scene, SemanticAction, SemanticRole, TextContext};
use plico_tree::prelude::*;

struct Repair {
    width: f32,
    invalid: bool,
    calls: usize,
}

impl TreeView for Repair {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        column().show(ui, |ui| {
            ui.memo(self.invalid, |ui| {
                button("Box").key("box").width(self.width).show(ui);
                if self.invalid {
                    button("Duplicate").key("box").show(ui);
                }
            });
            if self.invalid {
                ui.announce("Rejected announcement");
                assert!(ui.open_url("https://example.com/rejected".into()));
            }
        });
    }
}

#[test]
fn duplicate_keys_preserve_the_published_frame_and_retry_until_repaired() {
    let mut source = TreeSource::new(Repair {
        width: 100.,
        invalid: false,
        calls: 0,
    });
    source.set_semantics_enabled(true);
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (400, 300), 1.)
        .unwrap();
    let good_scene = scene.flattened().commands;
    let good_semantics = source.semantics();
    let bounds = |snapshot: &plico_renderer::SemanticSnapshot| {
        snapshot
            .node_by_role(SemanticRole::Button, "Box", None)
            .unwrap()
            .bounds
    };
    assert_eq!(
        bounds(&good_semantics)[2] - bounds(&good_semantics)[0],
        100.
    );

    source.update(|view| {
        view.invalid = true;
        view.width = 300.;
    });
    for _ in 0..2 {
        let error = source
            .render_frame(&mut scene, &mut text, (400, 300), 1.)
            .unwrap_err();
        assert!(error.to_string().contains("1 duplicate UI keys"));
        assert_eq!(scene.flattened().commands, good_scene);
        assert_eq!(source.semantics(), good_semantics);
    }
    assert_eq!(source.view().calls, 3);
    assert!(source.try_build_frame(&mut text, 400, 300).is_err());
    assert!(source.prepare_for_event(&mut text).is_err());
    let target = good_semantics
        .node_by_role(SemanticRole::Button, "Box", None)
        .unwrap()
        .id;
    assert!(!source.handle_semantic_action(SemanticAction::Focus { target }));
    assert!(source.take_accessibility_announcements().is_empty());

    source.update(|view| view.invalid = false);
    source
        .render_frame(&mut scene, &mut text, (400, 300), 1.)
        .unwrap();
    assert!(source.take_effect().is_none());
    let repaired = source.semantics();
    assert_eq!(bounds(&repaired)[2] - bounds(&repaired)[0], 300.);
}
