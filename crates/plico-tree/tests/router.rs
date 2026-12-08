use plico_renderer::FrameSource;
use plico_tree::{TreeTester, prelude::*};

#[derive(Default)]
struct Navigation {
    router: Router<bool>,
    home_declarations: usize,
}

impl TreeView for Navigation {
    fn on_unhandled_key(&mut self, event: &plico::KeyEvent, _: std::time::Duration) -> bool {
        self.router.handle_key_event(event)
    }

    fn show(&mut self, ui: &mut Ui<'_>) {
        self.router.show(ui, |ui, detail| {
            column().size_full().align(Align::Start).show(ui, |ui| {
                if detail {
                    text("Details").show(ui);
                } else {
                    self.home_declarations += 1;
                    ui.local(String::new, |value, ui| {
                        text_input("Draft", value).show(ui);
                    });
                }
            });
        });
    }
}

#[test]
fn back_restores_the_cached_page_local_value_and_focus() {
    let mut tester = TreeTester::new(Navigation::default());
    let draft = tester.find("Draft").unwrap().id;
    tester.click("Draft");
    tester.source.dispatch(
        &mut tester.text,
        plico_renderer::UiEvent::TextInput("hello".into()),
    );
    tester.frame();
    let declarations = tester.view().home_declarations;
    tester.view_mut().router.history.go(true);
    tester.source.request_rebuild();
    tester.frame();
    assert!(tester.find("Draft").is_none());
    assert!(tester.has_text("Details"));
    assert_eq!(tester.view().home_declarations, declarations);
    assert!(tester.source.system_back());
    tester.frame();
    let node = tester.find("Draft").unwrap();
    assert_eq!(node.id, draft);
    assert_eq!(node.value.as_deref(), Some("hello"));
    assert_eq!(tester.semantics().focus, Some(draft));
}

fn focus(ui: &mut TreeTester<impl TreeView>, target: u64) {
    assert!(
        ui.source
            .handle_semantic_action(plico_renderer::SemanticAction::Focus { target })
    );
    ui.frame();
}

#[test]
fn page_focus_anchors_tab_order_and_announces_only_when_focus_stays_outside() {
    use plico::{DisplayPreferences, KeyEvent, KeyPhase, Modifiers, RouterTransition};
    use plico_renderer::{SemanticRole, UiEvent};

    struct Routes(Router<u8>);
    impl TreeView for Routes {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().show(ui, |ui| {
                button("Outside").show(ui);
                self.0.history.set_title(if self.0.history.current() == 0 {
                    "First"
                } else {
                    "Second"
                });
                column().grow(1.).height(0.).show(ui, |ui| {
                    self.0.show(ui, |ui, page| {
                        column().size_full().align(Align::Start).show(ui, |ui| {
                            button(if page == 0 {
                                "First page"
                            } else {
                                "Second page"
                            })
                            .show(ui);
                        });
                    });
                });
                button("After pages").show(ui);
            });
        }
    }

    for (transition, reduce_motion) in [
        (RouterTransition::None, false),
        (RouterTransition::Slide, true),
        (RouterTransition::Fade, false),
    ] {
        let mut router = Router::new(0);
        router.history.transition = transition;
        let mut ui = TreeTester::new(Routes(router));
        ui.set_accessibility_enabled(true);
        ui.source.tree.set_display_preferences(DisplayPreferences {
            reduce_motion,
            ..Default::default()
        });
        ui.frame();
        assert!(ui.take_accessibility_announcements().is_empty());
        let first = ui.find("First page").unwrap().id;
        let outside = ui.find("Outside").unwrap().id;
        let after = ui.find("After pages").unwrap().id;
        focus(&mut ui, first);
        ui.source.update(|view| view.0.history.go(1));
        ui.frame();

        assert!(ui.take_accessibility_announcements().is_empty());
        let page = ui
            .semantics()
            .node_by_role(SemanticRole::Group, "Second", None)
            .unwrap()
            .clone();
        assert!(page.states.focus_target);
        assert_eq!(ui.semantics().focus, Some(page.id));
        let second = ui.find("Second page").unwrap().id;
        let go_tab = |ui: &mut TreeTester<Routes>, modifiers, expected| {
            let event = UiEvent::Key(KeyEvent::logical(KeyPhase::Down, "Tab", modifiers));
            assert!(ui.source.dispatch(&mut ui.text, event).handled);
            ui.frame();
            assert_eq!(ui.semantics().focus, Some(expected));
        };

        go_tab(&mut ui, Modifiers::SHIFT, outside);
        go_tab(&mut ui, Modifiers::empty(), second);
        focus(&mut ui, page.id);
        go_tab(&mut ui, Modifiers::empty(), second);
        go_tab(&mut ui, Modifiers::empty(), after);
        go_tab(&mut ui, Modifiers::SHIFT, second);

        ui.source.update(|view| {
            view.0.history.back();
        });
        ui.frame();
        assert_eq!(ui.semantics().focus, Some(first));
        ui.source.update(|view| {
            view.0.history.forward();
        });
        ui.frame();
        assert_eq!(ui.semantics().focus, Some(second));

        focus(&mut ui, outside);
        ui.source.update(|view| {
            view.0.history.back();
        });
        ui.frame();
        assert_eq!(ui.semantics().focus, Some(outside));
        assert_eq!(ui.take_accessibility_announcements(), ["First"]);
        ui.source.update(|view| view.0.history.go(1));
        ui.frame();
        assert_eq!(ui.semantics().focus, Some(outside));
        assert_eq!(ui.take_accessibility_announcements(), ["Second"]);
        ui.source.update(|view| view.0.history.go(2));
        ui.frame();
        assert_eq!(ui.take_accessibility_announcements(), ["Second"]);
        ui.frame();
        assert!(ui.take_accessibility_announcements().is_empty());

        ui.source.set_semantics_enabled(false);
        ui.source.update(|view| view.0.history.go(0));
        ui.frame();
        ui.source.set_semantics_enabled(true);
        ui.frame();
        assert!(ui.take_accessibility_announcements().is_empty());
    }
}

#[test]
fn navigation_from_a_popup_focuses_the_destination_without_reannouncing_its_title() {
    use plico::{DisplayPreferences, Motion};
    use plico_renderer::{SemanticAction, SemanticRole};

    #[derive(Default)]
    struct Routes {
        open: bool,
        router: Router<bool>,
    }

    impl TreeView for Routes {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().show(ui, |ui| {
                if anchored_popover("Go to", &mut self.open)
                    .motion(Motion::None)
                    .show(ui, |ui| button("Open details").show(ui).clicked())
                    == Some(true)
                {
                    self.open = false;
                    self.router.history.go(true);
                    ui.request_rebuild();
                }

                self.router
                    .history
                    .set_title(if self.router.history.current() {
                        "Details"
                    } else {
                        "Home"
                    });
                column().grow(1.).height(0.).show(ui, |ui| {
                    self.router.show(ui, |ui, detail| {
                        text(if detail { "Detailed view" } else { "Home view" }).show(ui);
                    });
                });
            });
        }
    }

    let mut ui = TreeTester::new(Routes::default());
    ui.set_accessibility_enabled(true);
    ui.source.tree.set_display_preferences(DisplayPreferences {
        reduce_motion: true,
        ..Default::default()
    });
    ui.frame();
    ui.click_button("Go to");
    let item = ui.find("Open details").unwrap().id;
    focus(&mut ui, item);
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Click { target: item })
    );
    ui.frame();
    let semantics = ui.semantics();
    let destination = semantics
        .node_by_role(SemanticRole::Group, "Details", None)
        .unwrap();
    assert_eq!(semantics.focus, Some(destination.id));
    assert!(ui.take_accessibility_announcements().is_empty());
}
