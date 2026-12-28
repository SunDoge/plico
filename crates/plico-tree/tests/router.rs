use plico_tree::testing::prelude::*;

#[derive(Default)]
struct Navigation {
    router: Router<bool>,
    home_declarations: usize,
}

impl TreeView for Navigation {
    fn on_unhandled_key(&mut self, event: &plico::KeyEvent, _: Duration) -> bool {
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
    let draft = tester.expect("Draft").id;
    tester.click("Draft");
    tester.dispatch_event(UiEvent::TextInput("hello".into()));
    let declarations = tester.view().home_declarations;
    tester.view_mut().router.history.go(true);
    tester.source.request_rebuild();
    tester.frame();
    assert!(tester.find("Draft").is_none());
    assert!(tester.has_text("Details"));
    assert_eq!(tester.view().home_declarations, declarations);
    assert!(tester.source.system_back());
    tester.frame();
    let node = tester.expect("Draft");
    assert_eq!(node.id, draft);
    assert_eq!(node.value.as_deref(), Some("hello"));
    tester.assert_focused(draft);
}

#[test]
fn page_focus_anchors_tab_order_and_announces_only_when_focus_stays_outside() {
    use plico::{DisplayPreferences, Modifiers, RouterTransition};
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
                column().flex_height().show(ui, |ui| {
                    self.0.show(ui, |ui, page| {
                        column()
                            .size_full()
                            .align(Align::Start)
                            .child(button(if page == 0 {
                                "First page"
                            } else {
                                "Second page"
                            }))
                            .show(ui);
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
        let first = ui.expect("First page").id;
        let outside = ui.expect("Outside").id;
        let after = ui.expect("After pages").id;
        ui.focus(first);
        ui.update(|view| view.0.history.go(1));

        assert!(ui.take_accessibility_announcements().is_empty());
        let page = ui.node(SemanticRole::Group, "Second");
        assert!(page.states.focus_target);
        ui.assert_focused(page.id);
        let second = ui.expect("Second page").id;
        let go_tab = |ui: &mut TreeTester<Routes>, modifiers, expected| {
            let event = UiEvent::key_down("Tab", modifiers);
            ui.dispatch_without_frame(event).assert_handled();
            ui.frame();
            ui.assert_focused(expected);
        };

        go_tab(&mut ui, Modifiers::SHIFT, outside);
        go_tab(&mut ui, Modifiers::empty(), second);
        ui.focus(page.id);
        go_tab(&mut ui, Modifiers::empty(), second);
        go_tab(&mut ui, Modifiers::empty(), after);
        go_tab(&mut ui, Modifiers::SHIFT, second);

        ui.update(|view| {
            view.0.history.back();
        });
        ui.assert_focused(first);
        ui.update(|view| {
            view.0.history.forward();
        });
        ui.assert_focused(second);

        ui.focus(outside);
        ui.update(|view| {
            view.0.history.back();
        });
        ui.assert_focused(outside);
        assert_eq!(ui.take_accessibility_announcements(), ["First"]);
        ui.update(|view| view.0.history.go(1));
        ui.assert_focused(outside);
        assert_eq!(ui.take_accessibility_announcements(), ["Second"]);
        ui.update(|view| view.0.history.go(2));
        assert_eq!(ui.take_accessibility_announcements(), ["Second"]);
        ui.frame();
        assert!(ui.take_accessibility_announcements().is_empty());

        ui.source.set_semantics_enabled(false);
        ui.update(|view| view.0.history.go(0));
        ui.source.set_semantics_enabled(true);
        ui.frame();
        assert!(ui.take_accessibility_announcements().is_empty());
    }
}

#[test]
fn navigation_from_a_popup_focuses_the_destination_without_reannouncing_its_title() {
    use plico::Motion;
    use plico_renderer::{SemanticAction, SemanticRole};

    #[derive(Default)]
    struct Routes {
        open: bool,
        router: Router<bool>,
    }

    impl TreeView for Routes {
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().show(ui, |ui| {
                if anchored_popover("Go to", &mut self.open).motion(Motion::None)
                    .show(ui, |ui| button("Open details").show(ui).clicked())
                    == Some(true)
                {
                    self.open = false;
                    self.router.history.go(true);
                    ui.request_rebuild();
                }

                self.router.history.set_title(if self.router.history.current() { "Details" } else { "Home" });
                column().flex_height().show(ui, |ui| {
                    self.router.show(ui, |ui, detail| {
                        text(if detail { "Detailed view" } else { "Home view" }).show(ui);
                    });
                });
            });
        }
    }

    let mut ui = TreeTester::new(Routes::default());
    ui.set_accessibility_enabled(true);
    ui.set_reduced_motion(true);
    ui.click_button("Go to");
    let item = ui.expect("Open details").id;
    ui.focus(item);
    ui.perform_action(SemanticAction::Click { target: item });
    let semantics = ui.semantics();
    let destination = semantics.expect_node(SemanticRole::Group, "Details");
    assert_eq!(semantics.focus, Some(destination.id));
    assert!(ui.take_accessibility_announcements().is_empty());
}
