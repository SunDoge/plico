use plico::prelude::*;
use plico_desktop::{HostView, Source};
use plico_renderer::{
    FrameSource, KeyEvent, KeyLocation, KeyPhase, Modifiers, Point, PointerButton, PointerEvent,
    PointerPhase, SemanticAction, SemanticRole, TextContext, UiEvent,
};
use std::time::Duration;
#[derive(Default)]
struct Demo {
    dialog: ModalState,
    nested: ModalState,
    edits: TextBuffer,
    background: usize,
    confirmed: usize,
    shows: usize,
    locked: bool,
}
impl HostView for Demo {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        self.shows += 1;
        column(cx)
            .width(160.)
            .height(90.)
            .clip(true)
            .padding(10)
            .children(|cx| {
                if button(cx).text("Open").clicked() {
                    self.dialog.open();
                }
                if button(cx).text("Background").clicked() {
                    self.background += 1;
                }
                modal(cx, &mut self.dialog)
                    .title("Edit project")
                    .dismiss_on_escape(!self.locked)
                    .dismiss_on_backdrop(!self.locked)
                    .children(|cx| {
                        text_input(cx, "Project name", &self.edits);
                        if button(cx).text("Nested").clicked() {
                            self.nested.open();
                        }
                        modal(cx, &mut self.nested)
                            .title("Confirm change")
                            .children(|cx| {
                                if button(cx).text("Confirm").clicked() {
                                    self.confirmed += 1;
                                    cx.close_modal();
                                }
                            });
                        if button(cx).text("Cancel").clicked() {
                            cx.close_modal();
                        }
                    });
            })
    }
}
fn key(value: &str, modifiers: Modifiers) -> UiEvent {
    UiEvent::Key(KeyEvent {
        phase: KeyPhase::Down,
        key: value.into(),
        code: value.into(),
        key_without_modifiers: value.into(),
        text: None,
        text_with_all_modifiers: None,
        location: KeyLocation::Standard,
        modifiers,
        repeat: false,
        synthetic: false,
    })
}
fn click(s: &mut Source<Demo>, name: &str) -> bool {
    let id = s
        .semantics()
        .node_by_role(SemanticRole::Button, name, None)
        .unwrap()
        .id;
    s.handle_semantic_action(SemanticAction::Click { target: id })
}
fn pointer(phase: PointerPhase, x: f64, y: f64) -> UiEvent {
    UiEvent::Pointer(PointerEvent {
        phase,
        position: Point { x, y },
        button: Some(PointerButton::Primary),
        buttons: 1,
        modifiers: Modifiers::empty(),
        properties: Default::default(),
    })
}
#[test]
fn portal_escapes_clip_traps_focus_and_restores_after_animated_nested_close() {
    let clock = plico::VirtualClock::default();
    let mut s = Source::with_clock(Demo::default(), clock.clone());
    let mut text = TextContext::new();
    s.build_frame(&mut text, 600, 500);
    let background_id = s
        .semantics()
        .node_by_role(SemanticRole::Button, "Background", None)
        .unwrap()
        .id;
    let opener = s
        .semantics()
        .node_by_role(SemanticRole::Button, "Open", None)
        .unwrap()
        .id;
    assert!(s.handle_semantic_action(SemanticAction::Focus { target: opener }));
    assert!(click(&mut s, "Open"));
    s.build_frame(&mut text, 600, 500);
    let semantics = s.semantics();
    let dialog = semantics
        .node_by_role(SemanticRole::Dialog, "Edit project", None)
        .unwrap();
    assert_eq!(semantics.modal_root, Some(dialog.id));
    assert!(dialog.bounds[0] > 70. && dialog.bounds[2] > 400.);
    assert!(!s.handle_semantic_action(SemanticAction::Click {
        target: background_id
    }));
    let input = semantics
        .node_by_role(SemanticRole::TextInput, "Project name", None)
        .unwrap()
        .id;
    assert_eq!(semantics.focus, Some(input));
    for _ in 0..9 {
        s.handle_event(key("Tab", Modifiers::empty()));
        s.build_frame(&mut text, 600, 500);
        assert_ne!(s.semantics().focus, Some(opener));
    }
    let nested_opener = s
        .semantics()
        .node_by_role(SemanticRole::Button, "Nested", None)
        .unwrap()
        .id;
    assert!(s.handle_semantic_action(SemanticAction::Focus {
        target: nested_opener
    }));
    assert!(click(&mut s, "Nested"));
    s.build_frame(&mut text, 600, 500);
    assert!(s.view().nested.is_open());
    s.handle_event(key("Escape", Modifiers::empty()));
    s.build_frame(&mut text, 600, 500);
    assert!(!s.view().nested.is_open());
    assert!(s.view().dialog.is_open());
    assert_eq!(s.semantics().focus, Some(nested_opener));
    assert!(s.has_anim());
    let shows = s.view().shows;
    clock.advance(Duration::from_millis(70)).unwrap();
    s.build_frame(&mut text, 600, 500);
    assert_eq!(s.view().shows, shows);
    assert!(
        s.placed_nodes()
            .iter()
            .any(|node| node.paint.text.as_deref() == Some("Confirm change"))
    );
    clock.advance(Duration::from_millis(100)).unwrap();
    s.build_frame(&mut text, 600, 500);
    assert!(
        !s.placed_nodes()
            .iter()
            .any(|node| node.paint.text.as_deref() == Some("Confirm change"))
    );
    s.handle_event(key("Escape", Modifiers::empty()));
    s.build_frame(&mut text, 600, 500);
    clock.advance(Duration::from_millis(150)).unwrap();
    s.build_frame(&mut text, 600, 500);
    assert_eq!(s.semantics().focus, Some(opener));
    assert_eq!(s.view().background, 0);
}
#[test]
fn backdrop_dismisses_without_click_through_and_close_button_unmounts() {
    let clock = plico::VirtualClock::default();
    let mut s = Source::with_clock(Demo::default(), clock.clone());
    let mut text = TextContext::new();
    s.build_frame(&mut text, 600, 500);
    click(&mut s, "Open");
    s.build_frame(&mut text, 600, 500);
    s.handle_event(pointer(PointerPhase::Down, 5., 5.));
    s.handle_event(pointer(PointerPhase::Cancel, 5., 5.));
    s.handle_event(pointer(PointerPhase::Up, 5., 5.));
    s.build_frame(&mut text, 600, 500);
    assert!(s.view().dialog.is_open());
    s.handle_event(pointer(PointerPhase::Down, 5., 5.));
    s.handle_event(pointer(PointerPhase::Up, 5., 5.));
    s.build_frame(&mut text, 600, 500);
    assert!(!s.view().dialog.is_open());
    assert_eq!(s.view().background, 0);
    clock.advance(Duration::from_millis(150)).unwrap();
    s.build_frame(&mut text, 600, 500);
    assert_eq!(s.semantics().modal_root, None);
    click(&mut s, "Open");
    s.build_frame(&mut text, 600, 500);
    click(&mut s, "Close dialog");
    s.build_frame(&mut text, 600, 500);
    assert!(!s.view().dialog.is_open());
}

#[test]
fn ime_escape_cancels_composition_first_and_dismissal_policy_is_respected() {
    let mut s = Source::new(Demo::default());
    let mut text = TextContext::new();
    s.build_frame(&mut text, 600, 500);
    click(&mut s, "Open");
    s.build_frame(&mut text, 600, 500);
    s.handle_event(UiEvent::Ime(plico_renderer::ImeEvent::Preedit {
        text: "合成".into(),
        cursor: None,
    }));
    s.handle_event(key("Escape", Modifiers::empty()));
    s.build_frame(&mut text, 600, 500);
    assert!(s.view().dialog.is_open());
    assert!(!s.view().edits.is_composing());
    s.update(|view| view.locked = true);
    s.build_frame(&mut text, 600, 500);
    s.handle_event(key("Escape", Modifiers::empty()));
    s.build_frame(&mut text, 600, 500);
    assert!(s.view().dialog.is_open());
    s.handle_event(pointer(PointerPhase::Down, 5., 5.));
    s.handle_event(pointer(PointerPhase::Up, 5., 5.));
    s.build_frame(&mut text, 600, 500);
    assert!(s.view().dialog.is_open());
    click(&mut s, "Cancel");
    s.build_frame(&mut text, 600, 500);
    assert!(!s.view().dialog.is_open());
}

#[test]
fn small_window_scrolls_dialog_content_without_scrolling_background() {
    struct Tall {
        state: ModalState,
    }
    impl HostView for Tall {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .width(120.)
                .height(100.)
                .scroll_y(true)
                .children(|cx| {
                    for i in 0..20 {
                        cx.keyed(i as u64, |cx| {
                            text(cx, "Background row");
                        });
                    }
                    modal(cx, &mut self.state)
                        .title("Long settings")
                        .children(|cx| {
                            for i in 0..30 {
                                cx.keyed(i as u64, |cx| {
                                    button(cx).text("Setting").height(30.);
                                });
                            }
                        });
                })
        }
    }
    let mut state = ModalState::default();
    state.open();
    let clock = plico::VirtualClock::default();
    let mut s = Source::with_clock(Tall { state }, clock.clone());
    let mut text = TextContext::new();
    s.build_frame(&mut text, 320, 240);
    clock.advance(Duration::from_millis(150)).unwrap();
    s.build_frame(&mut text, 320, 240);
    let semantics = s.semantics();
    let dialog = semantics
        .node_by_role(SemanticRole::Dialog, "Long settings", None)
        .unwrap();
    assert!(
        dialog.bounds[0] >= 19.
            && dialog.bounds[1] >= 19.
            && dialog.bounds[2] <= 301.
            && dialog.bounds[3] <= 221.
    );
    let wheel = |x, y| {
        UiEvent::Wheel(plico_renderer::WheelEvent {
            position: Point { x, y },
            delta_x: 0.,
            delta_y: 70.,
            delta_mode: plico_renderer::WheelDeltaMode::Pixel,
            phase: plico_renderer::GesturePhase::Changed,
            modifiers: Modifiers::empty(),
        })
    };
    s.handle_event(wheel(5., 5.));
    s.build_frame(&mut text, 320, 240);
    assert!(s.placed_nodes().iter().all(|p| p.scroll.offset[1] == 0.));
    s.handle_event(wheel(160., 120.));
    s.build_frame(&mut text, 320, 240);
    assert_eq!(
        s.placed_nodes()
            .iter()
            .filter(|p| p.scroll.offset[1] > 0.)
            .count(),
        1
    );
}

#[test]
fn fades_sample_in_host_without_redeclaring_and_reopen_reverses_the_exit() {
    let clock = plico::VirtualClock::default();
    let mut s = Source::with_clock(Demo::default(), clock.clone());
    let mut text = TextContext::new();
    s.build_frame(&mut text, 600, 500);
    click(&mut s, "Open");
    s.build_frame(&mut text, 600, 500);
    let opacity = |s: &Source<Demo>| {
        s.placed_nodes()
            .iter()
            .find(|p| p.depth == 1 && p.rect == [0., 0., 600., 500.])
            .unwrap()
            .paint
            .opacity
    };
    assert_eq!(opacity(&s), 0.);
    let shows = s.view().shows;
    clock.advance(Duration::from_millis(70)).unwrap();
    s.build_frame(&mut text, 600, 500);
    assert!(opacity(&s) > 0. && opacity(&s) < 1.);
    assert_eq!(s.view().shows, shows);
    clock.advance(Duration::from_millis(100)).unwrap();
    s.build_frame(&mut text, 600, 500);
    assert_eq!(opacity(&s), 1.);
    assert_eq!(
        s.placed_nodes()
            .iter()
            .filter(|p| p.paint.text.as_deref() == Some("Edit project"))
            .count(),
        1
    );
    s.handle_event(key("Escape", Modifiers::empty()));
    s.build_frame(&mut text, 600, 500);
    let shows = s.view().shows;
    clock.advance(Duration::from_millis(70)).unwrap();
    s.build_frame(&mut text, 600, 500);
    let halfway = opacity(&s);
    assert!(halfway > 0. && halfway < 1.);
    assert_eq!(s.view().shows, shows);
    s.update(|view| view.dialog.open());
    s.build_frame(&mut text, 600, 500);
    assert!((opacity(&s) - halfway).abs() < 0.001);
    clock.advance(Duration::from_millis(150)).unwrap();
    s.build_frame(&mut text, 600, 500);
    assert_eq!(opacity(&s), 1.);
    assert!(s.view().dialog.is_open());
}

#[test]
fn dialog_uses_one_entrance_progress_and_freezes_content_during_exit() {
    #[derive(Default)]
    struct Atomic {
        state: ModalState,
        label: String,
        builds: usize,
    }
    impl HostView for Atomic {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            modal(cx, &mut self.state)
                .title("Atomic dialog")
                .material(plico::LiquidGlass::default())
                .children(|cx| {
                    self.builds += 1;
                    let local = cx.state(|| self.builds);
                    text(cx, &self.label);
                    text!(cx, "Local {}", local.get());
                    button(cx).text("Commit").clicked();
                });
        }
    }
    let mut view = Atomic {
        label: "Original body".into(),
        ..Default::default()
    };
    view.state.open();
    let clock = plico::VirtualClock::default();
    let mut s = Source::with_clock(view, clock.clone());
    let mut text = TextContext::new();
    s.build_frame(&mut text, 600, 500);
    let builds = s.view().builds;
    for ms in [16, 35, 70, 140] {
        clock.set(Duration::from_millis(ms)).unwrap();
        s.build_frame(&mut text, 600, 500);
        let progress = s
            .placed_nodes()
            .iter()
            .find(|p| p.depth == 1 && p.rect == [0., 0., 600., 500.])
            .unwrap()
            .paint
            .opacity;
        let y = s
            .placed_nodes()
            .iter()
            .find(|p| p.depth == 2 && p.rect != [0., 0., 600., 500.])
            .expect("dialog panel stays mounted throughout entrance")
            .paint
            .runtime_transform
            .map_or(0., |transform| transform[5]);
        assert!(
            (y - 8. * (1. - progress)).abs() < 0.001,
            "overlay and panel desynchronised at {ms}: progress={progress} y={y}"
        );
        assert_eq!(s.view().builds, builds);
    }
    let commit_id = s
        .semantics()
        .node_by_role(SemanticRole::Button, "Commit", None)
        .unwrap()
        .id;
    s.update(|view| {
        view.state.close();
        view.label.clear();
    });
    s.build_frame(&mut text, 600, 500);
    assert_eq!(
        s.view().builds,
        builds,
        "exit evaluated application content"
    );
    assert!(
        s.semantics()
            .node_by_role(SemanticRole::Button, "Commit", None)
            .is_none()
    );
    assert!(!s.handle_semantic_action(SemanticAction::Click { target: commit_id }));
    for ms in [140, 210] {
        clock.set(Duration::from_millis(ms)).unwrap();
        s.build_frame(&mut text, 600, 500);
        assert_eq!(s.view().builds, builds);
        assert!(
            s.placed_nodes()
                .iter()
                .any(|p| p.paint.text.as_deref() == Some("Original body"))
        );
        assert!(
            s.semantics()
                .node_by_role(SemanticRole::Label, "Original body", None)
                .is_none()
        );
    }
    // Reopening an exit retains component-local editor state as well.
    s.update(|view| {
        view.state.open();
        view.label = "Fresh body".into();
    });
    s.build_frame(&mut text, 600, 500);
    assert!(
        s.semantics()
            .node_by_role(SemanticRole::Label, "Local 1", None)
            .is_some()
    );
    assert!(
        s.semantics()
            .node_by_role(SemanticRole::Label, "Fresh body", None)
            .is_some()
    );
}

#[test]
fn reduced_motion_material_mounts_and_unmounts_without_partial_frames() {
    #[derive(Default)]
    struct Reduced(ModalState);
    impl HostView for Reduced {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            modal(cx, &mut self.0)
                .title("Reduced")
                .material(plico::LiquidGlass {
                    reduce_motion: true,
                    ..Default::default()
                })
                .children(|cx| {
                    text(cx, "Body");
                });
        }
    }
    let mut view = Reduced::default();
    view.0.open();
    let mut s = Source::new(view);
    let mut text = TextContext::new();
    s.build_frame(&mut text, 600, 500);
    assert!(!s.has_anim());
    s.update(|view| view.0.close());
    s.build_frame(&mut text, 600, 500);
    assert!(
        s.semantics()
            .node_by_role(SemanticRole::Label, "Body", None)
            .is_none()
    );
    assert!(!s.has_anim());
}

#[test]
fn empty_modal_clears_background_focus_and_nested_autofocus_restores_opener() {
    #[derive(Default)]
    struct Empty {
        background: TextBuffer,
        inner: TextBuffer,
        outer: ModalState,
        nested: ModalState,
        autofocus: bool,
    }

    impl HostView for Empty {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            text_input(cx, "Page input", &self.background);
            modal(cx, &mut self.outer)
                .title("Outer")
                .header(false)
                .children(|cx| {
                    if self.autofocus {
                        text_input(cx, "Inner input", &self.inner).request_focus(true);
                    } else {
                        text(cx, "Only text");
                    }
                    modal(cx, &mut self.nested)
                        .title("Inner")
                        .header(false)
                        .children(|cx| {
                            text(cx, "Nested text only");
                        });
                });
        }
    }

    let clock = plico::VirtualClock::default();
    let mut source = Source::with_clock(Empty::default(), clock);
    let mut text = TextContext::new();
    source.build_frame(&mut text, 600, 400);
    let opener = source
        .semantics()
        .node_by_role(SemanticRole::TextInput, "Page input", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Focus { target: opener }));
    source.update(|view| view.outer.open());
    source.build_frame(&mut text, 600, 400);
    assert_eq!(source.semantics().focus, None);
    source.handle_event(UiEvent::TextInput("blocked".into()));
    source.handle_event(key("Tab", Modifiers::empty()));
    assert_eq!(source.view().background.text().as_deref(), Some(""));

    source.update(|view| view.autofocus = true);
    source.build_frame(&mut text, 600, 400);
    let inner_opener = source
        .semantics()
        .node_by_role(SemanticRole::TextInput, "Inner input", None)
        .unwrap()
        .id;
    assert_eq!(source.semantics().focus, Some(inner_opener));
    source.update(|view| view.nested.open());
    source.build_frame(&mut text, 600, 400);
    assert_eq!(source.semantics().focus, None);
    source.handle_event(key("Escape", Modifiers::empty()));
    source.build_frame(&mut text, 600, 400);
    assert_eq!(source.semantics().focus, Some(inner_opener));

    source.handle_event(key("Escape", Modifiers::empty()));
    source.build_frame(&mut text, 600, 400);
    assert_eq!(source.semantics().focus, Some(opener));
}
