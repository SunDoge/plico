//! The MyGO ports must project their roles into the semantic tree, where the
//! native accessibility bridges read them.
use plico::UiContext;
use plico::widgets::text;
use plico::widgets::{
    MeterLevels, breadcrumbs_named, link, meter, progress, sidebar, sidebar_item, sidebar_section,
    split, stepper,
};
use plico_renderer::{FrameSource, SemanticCurrent, SemanticRole, TextContext};
use plico_runtime::{HostView, Source};

#[test]
fn rating_previews_the_hit_star_and_keeps_one_rtl_slider_focus() {
    use plico::prelude::*;
    use plico_renderer::PaintCommand;
    use plico_runtime::testing::{Command, Tester};

    struct Rating {
        disabled: bool,
        value: u8,
        changes: usize,
    }
    impl HostView for Rating {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .disabled(self.disabled)
                .direction(Direction::Rtl)
                .children(|cx| {
                    if rating_labeled(cx, "Review", &mut self.value, 5) {
                        self.changes += 1;
                    }
                });
            button(cx).text("Done");
        }
    }

    let mut ui = Tester::new(
        Rating {
            disabled: false,
            value: 1,
            changes: 0,
        },
        320,
        160,
    )
    .unwrap();
    let rating = |ui: &Tester<Rating>| ui.get_by_role(SemanticRole::Slider, "Review").unwrap();
    let [left, top, right, bottom] = rating(&ui).bounds;
    let size = bottom - top;
    let gap = ((right - left) - 5. * size) / 4.;
    assert!(gap > 0., "rating bounds must include four star gaps");
    let third = f64::from(right - 2. * (size + gap) - size / 2.);
    let first_gap = f64::from(right - size - gap / 2.);
    let y = f64::from((top + bottom) / 2.);
    let fills = |ui: &Tester<Rating>| {
        ui.placed_nodes()
            .iter()
            .find(|node| node.rect == [left, top, right, bottom] && node.paint.widget.is_some())
            .and_then(|node| node.paint.widget.as_ref())
            .unwrap()
            .commands
            .iter()
            .filter(|command| matches!(command, PaintCommand::Fill { .. }))
            .count()
    };
    assert_eq!(fills(&ui), 1);
    ui.move_pointer(third, y).unwrap();
    assert_eq!(fills(&ui), 3);
    assert_eq!(rating(&ui).numeric_value, Some(1.));
    ui.move_pointer(first_gap, y).unwrap();
    assert_eq!(fills(&ui), 1);
    assert_eq!(ui.view().changes, 0);

    for (value, changes) in [(3, 1), (0, 2)] {
        let snapshot = ui.press_at(third, y).unwrap();
        assert_eq!(snapshot.focus, Some(rating(&ui).id));
        ui.release_at(third, y).unwrap();
        assert_eq!(ui.view().value, value);
        assert_eq!(ui.view().changes, changes);
    }
    for (key, value) in [
        ("ArrowLeft", 1),
        ("ArrowUp", 2),
        ("ArrowRight", 1),
        ("End", 5),
        ("Home", 0),
    ] {
        ui.key(key).unwrap();
        assert_eq!(ui.view().value, value, "{key}");
    }
    ui.execute(Command::SetValue {
        label: "Review".into(),
        value: 4.,
    })
    .unwrap();
    let node = rating(&ui);
    assert_eq!(
        (
            node.min_numeric_value,
            node.max_numeric_value,
            node.numeric_value
        ),
        (Some(0.), Some(5.), Some(4.))
    );
    assert!(node.children.is_empty());
    let snapshot = ui.key("Tab").unwrap();
    assert_eq!(
        snapshot.focus,
        Some(ui.get_by_role(SemanticRole::Button, "Done").unwrap().id)
    );

    ui.move_pointer(third, y).unwrap();
    assert_eq!(fills(&ui), 3);
    ui.update_view(|view| view.disabled = true).unwrap();
    assert_eq!(
        fills(&ui),
        4,
        "disabling a hovered rating clears its preview"
    );
    ui.press_at(third, y).unwrap();
    ui.release_at(third, y).unwrap();
    assert_eq!(ui.view().value, 4);
}

#[test]
fn indeterminate_progress_animates_only_while_visible_without_redeclaring() {
    use plico::VirtualClock;
    use plico::prelude::*;
    use plico_renderer::{PaintCommand, Scene};
    use std::time::Duration;

    struct Progress {
        value: f32,
        hidden: bool,
        reverse: bool,
        declarations: usize,
    }
    impl HostView for Progress {
        fn show(&mut self, cx: &mut UiContext) {
            self.declarations += 1;
            column(cx)
                .width(240.)
                .height(64.)
                .clip(true)
                .children(|cx| {
                    if self.hidden {
                        column(cx).height(100.).shrink(0.).end();
                    }
                    column(cx)
                        .width(240.)
                        .height(40.)
                        .shrink(0.)
                        .direction(Direction::Rtl)
                        .children(|cx| {
                            progress_with(
                                cx,
                                "Connecting",
                                self.value,
                                ProgressOptions {
                                    reverse: self.reverse,
                                    ..ProgressOptions::default()
                                },
                            );
                        });
                });
        }
    }

    let clock = VirtualClock::default();
    let mut source = Source::with_clock(
        Progress {
            value: -1.,
            hidden: true,
            reverse: false,
            declarations: 0,
        },
        clock.clone(),
    );
    let mut text_context = TextContext::new();
    let frame = |source: &mut Source<Progress>, text: &mut TextContext| {
        let mut scene = Scene::new();
        source
            .render_frame(&mut scene, text, (300, 180), 1.)
            .unwrap();
        scene.flattened().commands.into_iter().find_map(|command| {
            if let PaintCommand::Shader { effect, .. } = command {
                Some(effect.uniform_words())
            } else {
                None
            }
        })
    };
    assert!(frame(&mut source, &mut text_context).is_none());
    assert!(!source.has_anim());
    source.update(|view| view.hidden = false);
    let first = frame(&mut source, &mut text_context).unwrap();
    assert_eq!(first[2], 0., "the sweep begins outside the track");
    assert_eq!(first[8], 1., "RTL starts on the right");
    assert!(source.has_anim());
    assert!(source.shader_diagnostics().next().is_none());
    let snapshot = source.semantics();
    let busy = snapshot
        .node_by_role(SemanticRole::ProgressBar, "Connecting", None)
        .unwrap();
    assert_eq!(busy.numeric_value, None);
    assert!(busy.children.is_empty());
    let declarations = source.view().declarations;
    clock.advance(Duration::from_millis(350)).unwrap();
    let second = frame(&mut source, &mut text_context).unwrap();
    assert!((second[2] - first[2] - 0.35).abs() < 0.001);
    assert_eq!(source.view().declarations, declarations);

    source.update(|view| view.reverse = true);
    let reversed = frame(&mut source, &mut text_context).unwrap();
    assert_eq!(reversed[8], 0., "reverse cancels the RTL flip");
    source.set_reduced_motion(true);
    let paused = frame(&mut source, &mut text_context).unwrap();
    assert_eq!(paused[2], 0.7, "the stationary thumb stays visible");
    clock.advance(Duration::from_millis(900)).unwrap();
    assert_eq!(frame(&mut source, &mut text_context).unwrap()[2], paused[2]);
    assert!(!source.has_anim());

    source.set_reduced_motion(false);
    source.update(|view| view.hidden = true);
    frame(&mut source, &mut text_context);
    assert!(!source.has_anim());
    clock.advance(Duration::from_secs(10)).unwrap();
    source.update(|view| {
        view.hidden = false;
        view.value = 0.25;
    });
    assert!(frame(&mut source, &mut text_context).is_none());
    assert!(!source.has_anim());
    let snapshot = source.semantics();
    let complete = snapshot
        .node_by_role(SemanticRole::ProgressBar, "Connecting", None)
        .unwrap();
    assert_eq!(complete.numeric_value, Some(0.25));
}

struct Trails {
    disk: f64,
}

impl HostView for Trails {
    fn show(&mut self, cx: &mut UiContext) {
        let mut chosen = 1;
        breadcrumbs_named(
            cx,
            "Folder path",
            &["Home", "Users", "Documents"],
            &mut chosen,
        );
        meter(
            cx,
            "Disk",
            self.disk,
            0.0..=100.0,
            MeterLevels {
                warning: Some(80.),
                critical: Some(95.),
            },
        );
        progress(cx, "Download", 0.25);
        let mut value = 4.0;
        stepper(cx, &mut value, 1.0..=99.0, 1.0);
        let mut pane = 120.0;
        split(
            cx,
            &mut pane,
            |cx| {
                text(cx, "Left");
            },
            |cx| {
                text(cx, "Right");
            },
        );
        let mut open = true;
        let _ = sidebar(cx).width(200.).height(120.)
            + |cx| {
                sidebar_section(cx, "Section", Some(&mut open), |cx| {
                    let _ = sidebar_item(cx, "Item", true, None);
                });
            };
    }
}

#[test]
fn breadcrumbs_and_meter_project_their_semantic_roles() {
    let mut source = Source::new(Trails { disk: 90. });
    let mut text = TextContext::new();
    let _ = source.build_frame(&mut text, 500, 500);
    let semantics = source.semantics();
    let count = |role: SemanticRole| semantics.nodes.iter().filter(|n| n.role == role).count();
    assert_eq!(count(SemanticRole::Navigation), 1);
    let path = semantics
        .nodes
        .iter()
        .find(|n| n.role == SemanticRole::Navigation)
        .unwrap();
    assert_eq!(path.label.as_deref(), Some("Folder path"));
    assert_eq!(path.children.len(), 3, "the chevrons are decorative");
    let current = semantics
        .nodes
        .iter()
        .find(|n| n.states.current == Some(SemanticCurrent::Page))
        .unwrap();
    assert_eq!(current.role, SemanticRole::Label);
    assert_eq!(current.label.as_deref(), Some("Documents"));
    assert_eq!(count(SemanticRole::Link), 2);
    assert_eq!(count(SemanticRole::Meter), 1);
    assert_eq!(count(SemanticRole::ProgressBar), 1);
    assert!(count(SemanticRole::SpinButton) >= 1);
    assert_eq!(count(SemanticRole::Separator), 1);
    assert_eq!(count(SemanticRole::Tree), 1);
    assert!(count(SemanticRole::TreeItem) >= 2);
    assert!(
        semantics
            .nodes
            .iter()
            .any(|n| n.role == SemanticRole::Link && n.label.as_deref() == Some("Users")),
        "breadcrumb links keep their accessible name"
    );
    let meter = semantics
        .nodes
        .iter()
        .find(|node| node.role == SemanticRole::Meter)
        .unwrap();
    assert_eq!(meter.label.as_deref(), Some("Disk"));
    assert_eq!(meter.numeric_value, Some(90.));
    assert_eq!(meter.min_numeric_value, Some(0.));
    assert_eq!(meter.max_numeric_value, Some(100.));
    assert!(
        meter.children.is_empty(),
        "visual labels are not announced twice"
    );
    let progress = semantics
        .nodes
        .iter()
        .find(|node| node.role == SemanticRole::ProgressBar)
        .unwrap();
    assert_eq!(progress.label.as_deref(), Some("Download"));
    assert_eq!(progress.numeric_value, Some(0.25));
    assert_eq!(progress.min_numeric_value, Some(0.));
    assert_eq!(progress.max_numeric_value, Some(1.));
    assert!(
        progress.children.is_empty(),
        "visual labels are not announced twice"
    );

    source.update(|view| view.disk = 25.);
    let _ = source.build_frame(&mut text, 500, 500);
    let semantics = source.semantics();
    assert_eq!(
        semantics
            .nodes
            .iter()
            .find(|node| node.role == SemanticRole::Meter)
            .unwrap()
            .numeric_value,
        Some(25.),
        "retained semantic caches receive numeric-only updates"
    );
}

#[test]
fn mixed_checkbox_group_projects_state_and_applies_accessible_activation() {
    use plico::prelude::{CheckboxGroupItem, checkbox_group};
    use plico_renderer::{SemanticAction, SemanticToggleState};

    struct Choices {
        mail: bool,
        calendar: bool,
        group_changed: bool,
    }

    impl HostView for Choices {
        fn show(&mut self, cx: &mut UiContext) {
            self.group_changed = checkbox_group(
                cx,
                "Notifications",
                &mut [
                    CheckboxGroupItem::new("mail", "Mail", &mut self.mail),
                    CheckboxGroupItem::new("calendar", "Calendar", &mut self.calendar),
                ],
            );
        }
    }
    let mut source = Source::new(Choices {
        mail: true,
        calendar: false,
        group_changed: false,
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 320, 240);
    let group_node = |source: &Source<Choices>| {
        let tree = source.semantics();
        let node = tree
            .node_by_role(SemanticRole::CheckBox, "Notifications", None)
            .unwrap();
        (node.id, node.states.checked)
    };
    let (group, checked) = group_node(&source);
    assert_eq!(checked, Some(SemanticToggleState::Mixed));
    let semantics = source.semantics();
    let children = semantics
        .node_by_role(SemanticRole::Group, "Notifications", None)
        .unwrap();
    assert_eq!(children.children.len(), 2);

    assert!(source.handle_semantic_action(SemanticAction::Click { target: group }));
    source.build_frame(&mut text, 320, 240);
    assert!(source.view().mail && source.view().calendar);
    assert_eq!(group_node(&source).1, Some(SemanticToggleState::On));

    assert!(source.handle_semantic_action(SemanticAction::Click { target: group }));
    source.build_frame(&mut text, 320, 240);
    assert!(!source.view().mail && !source.view().calendar);
    assert_eq!(group_node(&source).1, Some(SemanticToggleState::Off));

    let target = source
        .semantics()
        .node_by_role(SemanticRole::CheckBox, "Mail", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Click { target }));
    source.build_frame(&mut text, 320, 240);
    assert!(source.view().mail && !source.view().calendar);
    if group_node(&source).1 != Some(SemanticToggleState::Mixed) {
        source.build_frame(&mut text, 320, 240);
    }
    assert_eq!(group_node(&source).1, Some(SemanticToggleState::Mixed));
}

struct NumericControls {
    copies: f64,
    amount: String,
}

impl HostView for NumericControls {
    #[plico::component]
    fn show(&mut self, cx: &mut UiContext) {
        use plico::widgets::{button, decimal_input, stepper_labeled};

        stepper_labeled(cx, "Copies", &mut self.copies, 0. ..=0.95, 0.1);
        button(cx).text("Document");
        decimal_input(
            cx,
            "Amount",
            &mut self.amount,
            "0",
            "9007199254740993.10",
            "0.01",
        );
    }
}

#[test]
fn stepper_owns_one_focus_stop_and_repeats_on_the_injected_clock() {
    use plico_runtime::testing::Tester;
    use std::time::Duration;

    let mut ui = Tester::new(
        NumericControls {
            copies: 0.2,
            amount: "0.00".into(),
        },
        430,
        240,
    )
    .unwrap();
    let stepper = ui.get_by_role(SemanticRole::SpinButton, "Copies").unwrap();
    assert!(stepper.children.is_empty());
    assert_eq!(stepper.numeric_value, Some(0.2));
    assert_eq!(stepper.numeric_value_step, Some(0.1));
    assert_eq!(stepper.min_numeric_value, Some(0.));
    assert_eq!(stepper.max_numeric_value, Some(0.95));
    ui.key("Tab").unwrap();
    assert_eq!(ui.snapshot().focus, Some(stepper.id));
    ui.key("ArrowRight").unwrap();
    assert_eq!(ui.view().copies, 0.3);
    ui.key("End").unwrap();
    assert_eq!(ui.view().copies, 0.9);
    ui.key("Home").unwrap();
    assert_eq!(ui.view().copies, 0.);
    ui.key("Tab").unwrap();
    assert_eq!(
        ui.snapshot().focus,
        Some(ui.get_by_role(SemanticRole::Button, "Document").unwrap().id)
    );

    let [left, top, right, bottom] = stepper.bounds;
    let x = f64::from((left + right) / 2.);
    let y = f64::from(top + (bottom - top) / 4.);
    ui.press_at(x, y).unwrap();
    assert_eq!(ui.snapshot().focus, Some(stepper.id));
    assert_eq!(ui.view().copies, 0.1);
    assert!(ui.animation_deadline().is_some());
    ui.advance(Duration::from_millis(479)).unwrap();
    assert_eq!(ui.view().copies, 0.1);
    ui.advance(Duration::from_millis(1)).unwrap();
    assert_eq!(ui.view().copies, 0.2);
    ui.advance(Duration::from_millis(160)).unwrap();
    assert_eq!(ui.view().copies, 0.4);
    ui.release_at(x, y).unwrap();
    ui.advance(Duration::from_secs(1)).unwrap();
    assert_eq!(ui.view().copies, 0.4, "release does not step twice");
    assert!(ui.animation_deadline().is_none());
}

#[test]
fn exact_decimal_accessibility_steps_and_relates_errors_to_the_editor() {
    use plico_renderer::{ImeEvent, SemanticAction, UiEvent};
    use plico_runtime::testing::Tester;

    let controls = || NumericControls {
        copies: 0.8,
        amount: "9007199254740992.01".into(),
    };
    let mut source = Source::new(controls());
    let mut text = TextContext::new();
    source.build_frame(&mut text, 430, 240);
    let snapshot = source.semantics();
    let stepper = snapshot
        .node_by_role(SemanticRole::SpinButton, "Copies", None)
        .unwrap()
        .id;
    let amount = snapshot
        .node_by_role(SemanticRole::TextInput, "Amount", None)
        .unwrap();
    assert!(amount.states.steppable_text);
    assert_eq!(amount.numeric_value_step, Some(0.01));
    assert_eq!(amount.value.as_deref(), Some("9007199254740992.01"));
    assert_eq!(amount.min_numeric_value, Some(0.));
    assert!(amount.max_numeric_value.is_some());
    let amount_id = amount.id;
    assert!(
        source.handle_semantic_action(SemanticAction::SetNumericValue {
            target: stepper,
            value: 0.95,
        })
    );
    for action in [
        SemanticAction::Increment { target: amount_id },
        SemanticAction::Increment { target: amount_id },
        SemanticAction::Decrement { target: amount_id },
    ] {
        assert!(source.handle_semantic_action(action));
    }
    source.build_frame(&mut text, 430, 240);
    assert_eq!(source.view().copies, 0.9);
    assert_eq!(source.view().amount, "9007199254740992.02");

    let mut ui = Tester::new(controls(), 430, 240).unwrap();
    ui.click("Amount").unwrap();
    ui.key("Home").unwrap();
    ui.key("ArrowUp").unwrap();
    assert_eq!(ui.view().amount, "9007199254740992.02");
    ui.execute(plico_runtime::testing::Command::KeyEvent {
        event: plico::KeyEvent {
            phase: plico::KeyPhase::Down,
            key: "Home".into(),
            key_without_modifiers: "Home".into(),
            code: "Home".into(),
            text: None,
            text_with_all_modifiers: None,
            location: plico::KeyLocation::Standard,
            modifiers: plico::Modifiers::SHIFT,
            repeat: false,
            synthetic: false,
        },
    })
    .unwrap();
    ui.dispatch_event(UiEvent::Ime(ImeEvent::Commit("2.001".into())))
        .unwrap();
    let editor = ui.get_by_role(SemanticRole::TextInput, "Amount").unwrap();
    assert!(editor.states.invalid);
    assert!(editor.described_by.is_empty());
    assert_eq!(
        editor.relations.unwrap().description.as_deref(),
        Some("Use at most 2 decimal places")
    );
    assert!(
        ui.get_by_role(SemanticRole::Label, "Use at most 2 decimal places")
            .is_err()
    );
    assert_eq!(editor.value.as_deref(), Some("2.001"));
    assert_eq!(ui.view().amount, "9007199254740992.02");
    ui.key("ArrowDown").unwrap();
    let editor = ui.get_by_role(SemanticRole::TextInput, "Amount").unwrap();
    assert!(!editor.states.invalid);
    assert!(editor.described_by.is_empty());
    assert_eq!(ui.view().amount, "9007199254740992.01");
}

#[test]
fn link_underline_paints_without_moving_the_label_and_enter_activates() {
    use plico::widgets::column;
    use plico_runtime::testing::Tester;

    #[derive(Default)]
    struct Links {
        opens: usize,
    }
    impl HostView for Links {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .width(180.)
                .height(120.)
                .scroll_y(true)
                .children(|cx| {
                    if link(cx, "guide/examples").clicked() {
                        self.opens += 1;
                    }
                    column(cx).height(500.).shrink(0.).children(|_| {});
                });
        }
    }

    let mut ui = Tester::new(Links::default(), 280, 220).unwrap();
    let rest = ui
        .get_by_role(SemanticRole::Link, "guide/examples")
        .unwrap();
    let underline = |ui: &Tester<Links>| {
        ui.placed_nodes()
            .iter()
            .find(|n| n.paint.text.as_deref() == Some("guide/examples"))
            .unwrap()
            .paint
            .flags
            .contains(plico_renderer::style::PaintFlags::UNDERLINE)
    };
    let scene_before = ui.scene_snapshot().unwrap();
    assert!(!underline(&ui));
    ui.move_to("guide/examples").unwrap();
    assert!(underline(&ui));
    let hovered = ui
        .get_by_role(SemanticRole::Link, "guide/examples")
        .unwrap();
    assert_eq!(hovered.bounds, rest.bounds);
    let scene_hovered = ui.scene_snapshot().unwrap();
    assert!(scene_hovered.commands.len() > scene_before.commands.len());
    ui.move_pointer(240., 190.).unwrap();
    assert!(!underline(&ui));
    ui.key("Tab").unwrap();
    ui.key("Space").unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().opens, 0);
    assert!(
        ui.placed_nodes()
            .iter()
            .any(|node| node.scroll.offset[1] > 0.)
    );
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().opens, 1);
}

#[test]
fn breadcrumb_items_shrink_and_follow_rtl_direction() {
    use plico::Direction;
    use plico::widgets::column;
    use plico_runtime::testing::Tester;

    struct NarrowTrail {
        chosen: usize,
        activations: Vec<usize>,
    }
    impl HostView for NarrowTrail {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .width(250.)
                .direction(Direction::Rtl)
                .children(|cx| {
                    if breadcrumbs_named(
                        cx,
                        "Folders",
                        &[
                            "A very long name for the home directory",
                            "Another very long parent directory",
                            "The current and also very long directory",
                        ],
                        &mut self.chosen,
                    ) {
                        self.activations.push(self.chosen);
                    }
                });
        }
    }

    let mut ui = Tester::new(
        NarrowTrail {
            chosen: usize::MAX,
            activations: Vec::new(),
        },
        300,
        120,
    )
    .unwrap();
    let track = ui.get_by_role(SemanticRole::Navigation, "Folders").unwrap();
    let first = ui
        .get_by_role(
            SemanticRole::Link,
            "A very long name for the home directory",
        )
        .unwrap();
    let last = ui
        .get_by_role(
            SemanticRole::Label,
            "The current and also very long directory",
        )
        .unwrap();
    assert!(
        last.bounds[0] < first.bounds[0],
        "RTL puts the current page to the left"
    );
    assert!(last.bounds[0] >= track.bounds[0] - 0.5);
    assert!(first.bounds[2] <= track.bounds[2] + 0.5);
    assert!(
        ui.placed_nodes()
            .iter()
            .filter(|n| n.paint.text_ellipsis)
            .all(|n| n.content_size[0] < 165.)
    );
    assert!(ui.view().activations.is_empty());
    for _ in 0..2 {
        ui.key("Tab").unwrap();
        ui.key("Enter").unwrap();
    }
    assert_eq!(ui.view().activations, [0, 1]);
    let [x0, y0, x1, y1] = ui
        .get_by_role(
            SemanticRole::Label,
            "The current and also very long directory",
        )
        .unwrap()
        .bounds;
    let x = f64::from((x0 + x1) / 2.);
    let y = f64::from((y0 + y1) / 2.);
    ui.press_at(x, y).unwrap();
    ui.release_at(x, y).unwrap();
    assert_eq!(ui.view().activations, [0, 1]);
}

#[test]
fn links_handoff_external_urls_and_navigate_typed_routes() {
    use plico::prelude::{Router, link_url, route_link};
    use plico_renderer::platform::{EffectCompletion, EffectPayload, EffectResult, EffectScope};
    use plico_runtime::testing::{Command, Tester};

    const URL: &str = "https://example.com/guide";
    #[derive(Clone, Copy, Eq, PartialEq)]
    enum Page {
        Home,
        Guide,
    }
    struct Guide(Router<Page>);
    impl HostView for Guide {
        #[plico::component]
        fn show(&mut self, cx: &mut UiContext<'_>) {
            self.0.view().show(cx, |cx, page| match page {
                Page::Home => {
                    route_link(cx, "Guide page", &mut self.0, Page::Guide);
                    link_url(cx, "External guide", URL);
                }
                Page::Guide => {
                    text(cx, "Guide contents");
                }
            });
        }
    }

    let mut router = Router::new(Page::Home);
    router.transition = plico::RouterTransition::None;
    let mut ui = Tester::new(Guide(router), 360, 160).unwrap();
    assert!(ui.take_effect().is_none());
    for action in [
        Command::PointerClick {
            role: "link".into(),
            label: "External guide".into(),
            occurrence: None,
        },
        Command::Click {
            role: "link".into(),
            label: "External guide".into(),
            occurrence: None,
        },
        Command::Key {
            key: "Enter".into(),
        },
    ] {
        ui.execute(Command::Focus {
            role: "link".into(),
            label: "External guide".into(),
            occurrence: None,
        })
        .unwrap();
        ui.execute(action).unwrap();
        let effect = ui.take_effect().unwrap();
        assert!(matches!(effect.scope, EffectScope::Window(_)));
        assert_eq!(effect.payload, EffectPayload::OpenUrl { url: URL.into() });
        ui.complete_effect(EffectCompletion {
            id: effect.id,
            op: effect.payload.op(),
            result: EffectResult::Unit,
        })
        .unwrap();
        assert!(ui.take_effect().is_none());
    }

    ui.click("Guide page").unwrap();
    assert!(ui.view().0.current() == Page::Guide && ui.view().0.can_back());
    assert!(
        ui.get_by_role(SemanticRole::Label, "Guide contents")
            .is_ok()
    );
    assert!(ui.take_effect().is_none());
}

#[test]
fn feedback_tracks_share_rtl_geometry_and_keep_accessible_names() {
    use plico::prelude::*;

    struct Bars;
    impl HostView for Bars {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .width(200.)
                .direction(Direction::Rtl)
                .children(|cx| {
                    meter_with(
                        cx,
                        "Quota",
                        25.,
                        0. ..=100.,
                        MeterLevels {
                            warning: Some(10.),
                            critical: Some(10.),
                        },
                        MeterOptions {
                            normal: Color::Literal(0x175e89),
                            ..MeterOptions::default()
                        },
                    );
                    progress_bar(
                        cx,
                        "Upload",
                        0.25,
                        ProgressOptions {
                            fill: Color::Literal(0x842153),
                            reverse: true,
                            ..ProgressOptions::default()
                        },
                    );
                    badge(cx, "12");
                });
        }
    }
    let mut source = Source::new(Bars);
    source
        .prepare_layout(&mut TextContext::new(), (320, 180))
        .unwrap();
    let bounds = |expected| {
        source
            .placed_nodes()
            .iter()
            .find_map(|node| {
                let rgba = node.paint.background?.to_rgba8();
                (u32::from_be_bytes([0, rgba.r, rgba.g, rgba.b]) == expected).then_some(node.rect)
            })
            .unwrap()
    };
    let meter_fill = bounds(0x175e89);
    let progress_fill = bounds(0x842153);
    assert_eq!([meter_fill[0], meter_fill[2]], [150., 200.]);
    assert_eq!([progress_fill[0], progress_fill[2]], [0., 50.]);
    let snapshot = source.semantics();
    let badge = snapshot
        .node_by_role(SemanticRole::Label, "12", None)
        .unwrap();
    assert_eq!(badge.bounds[2], 200.);
    assert!(badge.bounds[2] - badge.bounds[0] < 40.);
    for (role, name, value) in [
        (SemanticRole::Meter, "Quota", 25.),
        (SemanticRole::ProgressBar, "Upload", 0.25),
    ] {
        let bar = snapshot.node_by_role(role, name, None).unwrap();
        assert_eq!(bar.numeric_value, Some(value));
        assert!(bar.children.is_empty());
    }
    assert!(!source.placed_nodes().iter().any(|node| {
        node.paint
            .text
            .as_ref()
            .is_some_and(|text| text.as_ref() == "25%")
    }));
}

#[test]
fn named_spinner_schedules_only_the_next_visible_spoke() {
    use plico::VirtualClock;
    use plico::prelude::*;
    use plico_renderer::{PaintCommand, Scene};
    use std::time::Duration;

    struct Activity {
        hidden: bool,
        shows: usize,
    }
    impl HostView for Activity {
        fn show(&mut self, cx: &mut UiContext) {
            self.shows += 1;
            column(cx)
                .width(100.)
                .height(32.)
                .clip(true)
                .children(|cx| {
                    column(cx)
                        .height(if self.hidden { 80. } else { 0. })
                        .shrink(0.)
                        .end();
                    spinner_with(cx, "Connecting", 18., Color::Accent);
                });
        }
    }
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(
        Activity {
            hidden: false,
            shows: 0,
        },
        clock.clone(),
    );
    let mut text = TextContext::new();
    let frame = |source: &mut Source<Activity>, text: &mut TextContext| {
        let mut scene = Scene::new();
        source
            .render_frame(&mut scene, text, (180, 100), 1.)
            .unwrap();
        scene.flattened().commands.into_iter().find_map(|command| {
            if let PaintCommand::Shader { effect, .. } = command {
                Some(effect.uniform_words()[2])
            } else {
                None
            }
        })
    };
    assert_eq!(frame(&mut source, &mut text), Some(0.));
    assert!(!source.has_anim());
    let first = source.animation_deadline().unwrap();
    let shows = source.view().shows;
    clock.advance(Duration::from_millis(74)).unwrap();
    assert_eq!(frame(&mut source, &mut text), Some(0.));
    assert_eq!(source.animation_deadline(), Some(first));
    clock.advance(Duration::from_millis(1)).unwrap();
    assert_eq!(frame(&mut source, &mut text), Some(0.075));
    assert_eq!(
        source.animation_deadline(),
        Some(first + Duration::from_millis(75))
    );
    assert_eq!(source.view().shows, shows);
    let snapshot = source.semantics();
    let spinner = snapshot
        .node_by_role(SemanticRole::ProgressBar, "Connecting", None)
        .unwrap();
    assert_eq!(spinner.numeric_value, None);

    source.update(|view| view.hidden = true);
    frame(&mut source, &mut text);
    assert!(source.animation_deadline().is_none());
    clock.advance(Duration::from_secs(1)).unwrap();
    source.update(|view| view.hidden = false);
    assert_eq!(
        frame(&mut source, &mut text),
        Some(0.15),
        "reappearing spinners sample the same global spoke"
    );
    assert_eq!(
        source.animation_deadline(),
        Some(first + Duration::from_millis(1050))
    );
    source.set_reduced_motion(true);
    frame(&mut source, &mut text);
    assert!(source.animation_deadline().is_none());
}
