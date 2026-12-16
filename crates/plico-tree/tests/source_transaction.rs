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
                ui.alert("Rejected", "Do not show");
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
    assert!(source.prepare_layout(&mut text, 400, 300).is_err());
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

mod dialogs {
    use super::*;
    use plico_renderer::platform::{
        EffectCompletion, EffectPayload, EffectRequest, EffectResult, EffectScope,
    };
    use plico_tree::{TreeTester, dialogs::*};

    fn answer(request: &EffectRequest, result: EffectResult) -> EffectCompletion {
        EffectCompletion {
            id: request.id,
            op: request.payload.op(),
            result,
        }
    }

    #[derive(Default)]
    struct Confirm {
        pending: NativeDialog<bool>,
        replies: Vec<Result<bool, DialogError>>,
    }

    impl TreeView for Confirm {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            if let Some(reply) = self.pending.take() {
                self.replies.push(reply);
            }
            if button("Delete").show(ui).clicked() {
                self.pending = ui.confirm("Delete?", "Cannot undo");
            }
        }
    }

    #[test]
    fn confirm_is_window_scoped_and_only_explicit_ok_accepts_once() {
        let mut app = TreeTester::new(Confirm::default());
        for result in [
            EffectResult::DialogMessage("ok".into()),
            EffectResult::DialogMessage("cancel".into()),
            EffectResult::Cancelled,
            EffectResult::Error {
                code: EffectErrorCode::Unsupported,
                message: "no host".into(),
            },
            EffectResult::DialogMessage("unexpected".into()),
        ] {
            app.click_button("Delete");
            let request = app.source.take_effect().unwrap();
            assert!(matches!(request.scope, EffectScope::Window(_)));
            assert!(matches!(&request.payload, EffectPayload::DialogMessage(msg)
                if msg.title.as_deref() == Some("Delete?") && msg.message == "Cannot undo"
                    && msg.buttons == MessageDialogButtons::OkCancel));
            app.frame();
            assert!(app.view().pending.is_pending());
            assert!(app.source.take_effect().is_none());
            app.source.complete_effect(answer(&request, result));
            app.source
                .complete_effect(answer(&request, EffectResult::DialogMessage("ok".into())));
            app.frame();
            assert!(!app.view().pending.is_pending());
        }
        assert_eq!(app.view().replies[..3], [Ok(true), Ok(false), Ok(false)]);
        assert_eq!(app.view().replies.len(), 5);
        assert_eq!(
            app.view().replies[3].as_ref().unwrap_err().code,
            EffectErrorCode::Unsupported
        );
        assert_eq!(
            app.view().replies[4].as_ref().unwrap_err().code,
            EffectErrorCode::PlatformFailure
        );
    }

    #[derive(Default)]
    struct Pickers {
        opened: bool,
        notice: NativeDialog<DialogChoice>,
        files: NativeDialog<Option<Vec<String>>>,
        save: NativeDialog<Option<String>>,
        folder: NativeDialog<Option<String>>,
    }

    impl TreeView for Pickers {
        fn show(&mut self, ui: &mut Ui<'_>) {
            if !self.opened {
                self.opened = true;
                self.notice = ui.alert("Import", "Choose files");
                self.files = ui.open_files(OpenDialogRequest {
                    multiple: true,
                    ..Default::default()
                });
                self.save = ui.save_file(Default::default());
                self.folder = ui.pick_directory(Default::default());
            }
        }
    }

    #[test]
    fn concurrent_replies_follow_the_request_not_the_completion_order() {
        let mut app = TreeTester::new(Pickers::default());
        let [notice, files, save, folder] =
            std::array::from_fn(|_| app.source.take_effect().unwrap());
        assert!(
            matches!(&notice.payload, EffectPayload::DialogMessage(msg) if msg.buttons == MessageDialogButtons::Ok)
        );
        assert!(matches!(&files.payload, EffectPayload::DialogOpen(req) if req.multiple));
        assert!(matches!(save.payload, EffectPayload::DialogSave(_)));
        assert!(matches!(
            folder.payload,
            EffectPayload::DialogPickDirectory(_)
        ));
        let selected = vec!["a".into(), "b".into()];
        for (request, result) in [
            (folder, EffectResult::DialogPaths(None)),
            (save, EffectResult::DialogPaths(Some(vec!["out".into()]))),
            (files, EffectResult::DialogPaths(Some(selected.clone()))),
            (notice, EffectResult::DialogMessage("ok".into())),
        ] {
            app.source.complete_effect(answer(&request, result));
        }
        let view = app.view_mut();
        assert_eq!(view.files.take(), Some(Ok(Some(selected))));
        assert_eq!(view.files.take(), None);
        assert_eq!(view.save.take(), Some(Ok(Some("out".into()))));
        assert_eq!(view.folder.take(), Some(Ok(None)));
        assert_eq!(view.notice.take(), Some(Ok(DialogChoice::Ok)));
    }
}
