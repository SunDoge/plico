use gallery::{Gallery, Page};
use plico::widgets::text;
use plico_desktop::{HostView, Source};
use plico_renderer::{
    FrameSource, KeyEvent, KeyLocation, KeyPhase, Modifiers, Point, PointerButton, PointerEvent,
    PointerPhase, SemanticAction, SemanticRole, SemanticToggleState, TextContext, UiEvent,
};
fn frame(s: &mut Source<Gallery>, tcx: &mut TextContext, width: u32) {
    s.build_frame(tcx, width, 780);
}
fn named(s: &Source<Gallery>, role: SemanticRole, label: &str) -> plico_renderer::SemanticNode {
    let semantics = s.semantics();
    semantics
        .node_by_role(role, label, None)
        .unwrap_or_else(|| {
            panic!(
                "missing {role:?} {label:?}; visible nodes: {:?}",
                semantics
                    .nodes
                    .iter()
                    .map(|node| (node.role, node.label.clone()))
                    .collect::<Vec<_>>()
            )
        })
        .clone()
}
fn pointer(phase: PointerPhase, x: f64, y: f64) -> UiEvent {
    UiEvent::Pointer(PointerEvent {
        phase,
        position: Point { x, y },
        button: Some(PointerButton::Primary),
        buttons: if phase == PointerPhase::Down { 1 } else { 0 },
        modifiers: Modifiers::empty(),
        properties: Default::default(),
    })
}
fn click(s: &mut Source<Gallery>, tcx: &mut TextContext, role: SemanticRole, label: &str) {
    let b = named(s, role, label).bounds;
    let (x, y) = (((b[0] + b[2]) / 2.) as f64, ((b[1] + b[3]) / 2.) as f64);
    s.handle_event(pointer(PointerPhase::Down, x, y));
    s.prepare_for_event(tcx).unwrap();
    s.handle_event(pointer(PointerPhase::Up, x, y));
    s.prepare_for_event(tcx).unwrap();
    frame(s, tcx, 920);
}
fn key(key: &str, shift: bool) -> UiEvent {
    UiEvent::Key(KeyEvent {
        phase: KeyPhase::Down,
        key: key.into(),
        key_without_modifiers: key.into(),
        code: key.into(),
        text: None,
        text_with_all_modifiers: None,
        location: KeyLocation::Standard,
        modifiers: if shift {
            Modifiers::SHIFT
        } else {
            Modifiers::empty()
        },
        repeat: false,
        synthetic: false,
    })
}
#[test]
fn real_pointer_counter_reset_and_disabled() {
    let mut s = Source::new(Gallery {
        router: plico::Router::new(Page::Controls),
        ..Default::default()
    });
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx, 920);
    click(&mut s, &mut tcx, SemanticRole::Button, "Increment");
    assert_eq!(s.view().count, 1);
    click(&mut s, &mut tcx, SemanticRole::Button, "Disabled");
    assert_eq!(s.view().count, 1);
    click(&mut s, &mut tcx, SemanticRole::Button, "Reset");
    assert_eq!(s.view().count, 0);
}
#[test]
fn controlled_toggles_publish_text_style_and_theme_same_frame() {
    let mut s = Source::new(Gallery {
        router: plico::Router::new(Page::Controls),
        ..Default::default()
    });
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx, 920);
    click(&mut s, &mut tcx, SemanticRole::Switch, "Notifications");
    assert!(s.view().notifications);
    assert_eq!(
        named(&s, SemanticRole::Switch, "Notifications")
            .states
            .checked,
        Some(SemanticToggleState::On)
    );
    named(&s, SemanticRole::Label, "Notifications are enabled");
    click(
        &mut s,
        &mut tcx,
        SemanticRole::CheckBox,
        "Save automatically",
    );
    assert!(s.view().autosave);
    click(&mut s, &mut tcx, SemanticRole::CheckBox, "Large text");
    assert!(s.view().large);
    click(&mut s, &mut tcx, SemanticRole::Switch, "Dark theme");
    assert!(s.view().dark);
    assert_eq!(s.theme(), s.view().theme());
}
#[test]
fn unchanged_frame_reuses_backend_and_writes_nothing() {
    let mut s = Source::new(Gallery {
        router: plico::Router::new(Page::Controls),
        ..Default::default()
    });
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx, 920);
    let id = s
        .placed_nodes()
        .iter()
        .find(|p| p.depth == 0)
        .unwrap()
        .node_id;
    frame(&mut s, &mut tcx, 920);
    assert_eq!(
        s.placed_nodes()
            .iter()
            .find(|p| p.depth == 0)
            .unwrap()
            .node_id,
        id
    );
    let b = s.frame_diagnostics().backend;
    assert_eq!(
        (
            b.created,
            b.removed,
            b.style_writes,
            b.paint_writes,
            b.child_writes
        ),
        (0, 0, 0, 0, 0)
    );
    assert_eq!(s.frame_diagnostics().declaration.measure_calls, 0);
    assert_eq!(s.frame_diagnostics().declaration.layout_runs, 0);
}
#[test]
fn theme_changes_paint_without_layout_style_writes() {
    let mut s = Source::new(Gallery {
        router: plico::Router::new(Page::Controls),
        ..Default::default()
    });
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx, 920);
    s.update(|view| view.dark = true);
    frame(&mut s, &mut tcx, 920);
    assert_eq!(s.frame_diagnostics().backend.style_writes, 0);
    assert!(s.frame_diagnostics().backend.paint_writes > 0);
}
#[test]
fn tab_space_shift_tab_and_disabled_skipping() {
    let mut s = Source::new(Gallery {
        router: plico::Router::new(Page::Controls),
        ..Default::default()
    });
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx, 920);
    let dark = named(&s, SemanticRole::Switch, "Dark theme").id;
    for _ in 0..s.semantics().nodes.len() {
        s.handle_event(key("Tab", false));
        if s.semantics().focus == Some(dark) {
            break;
        }
    }
    assert_eq!(s.semantics().focus, Some(dark));
    s.handle_event(key(" ", false));
    frame(&mut s, &mut tcx, 920);
    assert!(s.view().dark);
    s.handle_event(key("Tab", false));
    s.handle_event(key(" ", false));
    frame(&mut s, &mut tcx, 920);
    assert!(s.view().large);
    let increment = named(&s, SemanticRole::Button, "Increment").id;
    for _ in 0..s.semantics().nodes.len() {
        s.handle_event(key("Tab", false));
        if s.semantics().focus == Some(increment) {
            break;
        }
    }
    assert_eq!(s.semantics().focus, Some(increment));
    s.handle_event(key("Enter", false));
    frame(&mut s, &mut tcx, 920);
    assert_eq!(s.view().count, 1);
    s.handle_event(key("Tab", false));
    s.handle_event(key("Tab", false));
    assert_eq!(
        s.semantics().focus,
        Some(named(&s, SemanticRole::Button, "Quick settings").id)
    );
    s.handle_event(key("Tab", false));
    let snapshot = s.semantics();
    assert_eq!(
        snapshot.focus,
        Some(named(&s, SemanticRole::Switch, "Notifications").id)
    );
    s.handle_event(key("Tab", true));
    assert_eq!(
        s.semantics().focus,
        Some(named(&s, SemanticRole::Button, "Quick settings").id)
    );
    s.handle_event(key("Tab", true));
    let snapshot = s.semantics();
    assert_eq!(
        snapshot.focus,
        Some(named(&s, SemanticRole::Button, "Reset").id)
    );
}
#[test]
fn release_outside_cancel_and_secondary_do_not_activate() {
    let mut s = Source::new(Gallery {
        router: plico::Router::new(Page::Controls),
        ..Default::default()
    });
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx, 920);
    let b = named(&s, SemanticRole::Button, "Increment").bounds;
    let x = (b[0] + 2.) as f64;
    let y = (b[1] + 2.) as f64;
    s.handle_event(pointer(PointerPhase::Down, x, y));
    s.handle_event(pointer(PointerPhase::Up, 0., 0.));
    frame(&mut s, &mut tcx, 920);
    assert_eq!(s.view().count, 0);
    s.handle_event(pointer(PointerPhase::Down, x, y));
    s.handle_event(pointer(PointerPhase::Cancel, x, y));
    s.handle_event(pointer(PointerPhase::Up, x, y));
    frame(&mut s, &mut tcx, 920);
    assert_eq!(s.view().count, 0);
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        let UiEvent::Pointer(mut p) = pointer(phase, x, y) else {
            unreachable!()
        };
        p.button = Some(PointerButton::Secondary);
        s.handle_event(UiEvent::Pointer(p));
    }
    frame(&mut s, &mut tcx, 920);
    assert_eq!(s.view().count, 0);
}
#[test]
fn semantic_actions_route_through_controlled_state() {
    let mut s = Source::new(Gallery {
        router: plico::Router::new(Page::Controls),
        ..Default::default()
    });
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx, 920);
    let target = named(&s, SemanticRole::Switch, "Notifications").id;
    assert!(s.handle_semantic_action(SemanticAction::Click { target }));
    frame(&mut s, &mut tcx, 920);
    assert!(s.view().notifications);
    let target = named(&s, SemanticRole::Button, "Disabled").id;
    assert!(!s.handle_semantic_action(SemanticAction::Click { target }));
}
#[test]
fn real_layout_fits_normal_and_minimum_viewports() {
    let mut s = Source::new(Gallery {
        router: plico::Router::new(Page::Controls),
        ..Default::default()
    });
    let mut tcx = TextContext::new();
    for width in [640, 920] {
        for large in [false, true] {
            s.update(|view| view.large = large);
            frame(&mut s, &mut tcx, width);
            for p in s.placed_nodes() {
                let mut r = p.rect;
                assert!(r.iter().all(|n| n.is_finite()));
                // Scroll content may extend beyond the viewport; its visible
                // intersection must remain bounded by the scrollport.
                if let Some(clip) = p.clip {
                    r = [
                        r[0].max(clip[0]),
                        r[1].max(clip[1]),
                        r[2].min(clip[2]),
                        r[3].min(clip[3]),
                    ];
                    if r[0] >= r[2] || r[1] >= r[3] {
                        continue;
                    }
                }
                assert!(
                    r[0] >= -0.5 && r[1] >= -0.5 && r[2] <= width as f32 + 0.5 && r[3] <= 780.5,
                    "{r:?}"
                );
            }
            let items = s.semantics();
            for n in items.nodes.iter().filter(|n| {
                matches!(
                    n.role,
                    SemanticRole::Button | SemanticRole::Switch | SemanticRole::CheckBox
                )
            }) {
                assert!(
                    n.bounds[3] - n.bounds[1] >= s.view().theme().metrics.space(4) as f32 - 0.1,
                    "{:?} {:?} has bounds {:?}",
                    n.role,
                    n.label,
                    n.bounds
                );
            }
        }
    }
}

#[test]
fn prepare_event_commits_new_geometry_before_next_pointer_event() {
    let mut s = Source::new(Gallery {
        router: plico::Router::new(Page::Controls),
        ..Default::default()
    });
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx, 920);
    let before = named(&s, SemanticRole::RadioButton, "Nightly").bounds;
    let target = named(&s, SemanticRole::CheckBox, "Large text").id;
    s.handle_semantic_action(SemanticAction::Click { target });
    s.prepare_for_event(&mut tcx).unwrap();
    let after = named(&s, SemanticRole::RadioButton, "Nightly").bounds;
    assert!(after[3] - after[1] > before[3] - before[1]);
}

#[test]
fn declaration_errors_preserve_last_geometry_instead_of_panicking() {
    struct Invalid(bool);
    impl HostView for Invalid {
        fn show(&mut self, ui: &mut plico::UiContext<'_>) {
            text(ui, "first").key("a");
            if self.0 {
                text(ui, "second").key("a");
            }
        }
    }
    let mut source = Source::new(Invalid(false));
    let mut tcx = TextContext::new();
    let good = source.try_build_frame(&mut tcx, 640, 740).unwrap();
    let good_retained = source.placed_nodes().len();
    source.update(|view| view.0 = true);
    let error = match source.try_build_frame(&mut tcx, 640, 740) {
        Err(error) => error,
        Ok(_) => panic!("duplicate keys unexpectedly produced a frame"),
    };
    assert_eq!(good.len(), good_retained);
    assert_eq!(source.placed_nodes().len(), good_retained);
    assert!(matches!(
        error,
        plico_desktop::SourceError::Declaration { .. }
    ));
    source.update(|view| view.0 = false);
    source.try_build_frame(&mut tcx, 640, 740).unwrap();
}

#[test]
fn expanded_motion_card_fits_minimum_viewport_and_large_text() {
    for width in [640, 920] {
        let mut source = Source::new(Gallery {
            router: plico::Router::new(Page::Motion),
            expanded: true,
            large: true,
            ..Default::default()
        });
        let mut tcx = TextContext::new();
        let nodes = source.build_frame(&mut tcx, width, 780);
        for node in nodes {
            // Scroll content can extend beyond the viewport; only its clipped
            // visible bounds must fit, as in the all-routes layout regression.
            let mut rect = node.rect;
            if let Some(clip) = node.clip {
                rect = [
                    rect[0].max(clip[0]),
                    rect[1].max(clip[1]),
                    rect[2].min(clip[2]),
                    rect[3].min(clip[3]),
                ];
                if rect[0] >= rect[2] || rect[1] >= rect[3] {
                    continue;
                }
            }
            assert!(
                rect.iter().all(|v| v.is_finite())
                    && rect[0] >= -0.5
                    && rect[1] >= -0.5
                    && rect[2] <= width as f32 + 0.5
                    && rect[3] <= 780.5,
                "{:?}",
                rect
            );
        }
    }
}

#[test]
fn typed_routes_unmount_pages_and_keep_application_state() {
    fn navigate(source: &mut Source<Gallery>, text: &mut TextContext, label: &str) {
        let target = named(source, SemanticRole::TreeItem, label).id;
        assert!(source.handle_semantic_action(SemanticAction::Click { target }));
        frame(source, text, 920);
    }

    let mut s = Source::new(Gallery::default());
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx, 920);
    assert!(s.view().router.show(Page::Workspace));
    navigate(&mut s, &mut tcx, "Controls");
    click(&mut s, &mut tcx, SemanticRole::Button, "Increment");
    click(&mut s, &mut tcx, SemanticRole::Switch, "Notifications");
    navigate(&mut s, &mut tcx, "Motion");
    assert!(s.view().router.show(Page::Motion));
    assert!(
        s.semantics()
            .node_by_role(SemanticRole::Button, "Increment", None)
            .is_none()
    );
    navigate(&mut s, &mut tcx, "Controls");
    assert_eq!(s.view().count, 1);
    assert!(s.view().notifications);
    let snapshot = serde_json::to_value(s.view()).unwrap();
    let mut restored: Gallery = serde_json::from_value(snapshot.clone()).unwrap();
    assert_eq!(serde_json::to_value(&restored).unwrap(), snapshot);
    assert_eq!(
        restored.router.history(),
        &[
            Page::Workspace,
            Page::Controls,
            Page::Motion,
            Page::Controls
        ]
    );
    assert_eq!(restored.router.back(), Page::Motion);
    assert_eq!(restored.router.forward(), Page::Controls);
    assert_eq!(restored.count, 1);
    assert!(restored.notifications);
}

#[test]
fn all_gallery_routes_fit_minimum_and_regular_windows() {
    for width in [640, 920, 1120] {
        for page in [
            Page::Workspace,
            Page::Layout,
            Page::Controls,
            Page::Motion,
            Page::Lists,
            Page::DataTable,
            Page::TreeView,
        ] {
            let mut s = Source::new(Gallery {
                router: plico::Router::new(page),
                large: true,
                expanded: true,
                wrapped: true,
                release_details: true,
                ..Default::default()
            });
            let mut tcx = TextContext::new();
            s.build_frame(&mut tcx, width, 740);
            for n in s.placed_nodes() {
                let mut r = n.rect;
                if let Some(clip) = n.clip {
                    r = [
                        r[0].max(clip[0]),
                        r[1].max(clip[1]),
                        r[2].min(clip[2]),
                        r[3].min(clip[3]),
                    ];
                    if r[0] >= r[2] || r[1] >= r[3] {
                        continue;
                    }
                }
                assert!(
                    r.iter().all(|n| n.is_finite())
                        && r[0] >= -0.5
                        && r[1] >= -0.5
                        && r[2] <= width as f32 + 0.5
                        && r[3] <= 740.5,
                    "{page:?} {width} {r:?}"
                );
            }
        }
    }
}

#[test]
fn workspace_preserves_drafts_across_selection_and_commits_or_resets_explicitly() {
    let mut s = Source::new(Gallery::default());
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx, 920);
    let save = named(&s, SemanticRole::Button, "Save changes").id;
    assert!(!s.handle_semantic_action(SemanticAction::Click { target: save }));
    click(
        &mut s,
        &mut tcx,
        SemanticRole::Switch,
        "Project notifications",
    );
    assert!(!s.view().workspace.projects[0].draft.notifications);
    click(&mut s, &mut tcx, SemanticRole::Button, "Docs");
    assert_eq!(s.view().workspace.selected, 2);
    assert!(s.view().workspace.projects[1].draft.notifications);
    click(&mut s, &mut tcx, SemanticRole::Button, "Plico");
    assert!(!s.view().workspace.projects[0].draft.notifications);
    let app_state = serde_json::to_value(s.view()).unwrap();
    let mut restored = Source::new(serde_json::from_value::<Gallery>(app_state).unwrap());
    frame(&mut restored, &mut tcx, 920);
    let project = &restored.view().workspace.projects[0];
    assert!(!project.draft.notifications);
    assert!(project.saved.notifications);
    let save = named(&restored, SemanticRole::Button, "Save changes").id;
    assert!(restored.handle_semantic_action(SemanticAction::Click { target: save }));
    frame(&mut restored, &mut tcx, 920);
    assert!(!restored.view().workspace.projects[0].saved.notifications);
    click(&mut s, &mut tcx, SemanticRole::Button, "Save changes");
    assert!(!s.view().workspace.projects[0].saved.notifications);
    click(
        &mut s,
        &mut tcx,
        SemanticRole::CheckBox,
        "Save automatically",
    );
    click(&mut s, &mut tcx, SemanticRole::Button, "Reset changes");
    assert!(!s.view().workspace.projects[0].draft.autosave);
    let snapshot = serde_json::to_value(s.view()).unwrap();
    let restored: Gallery = serde_json::from_value(snapshot.clone()).unwrap();
    assert_eq!(serde_json::to_value(&restored).unwrap(), snapshot);
    assert_eq!(restored.workspace, s.view().workspace);
}
#[test]
fn workspace_archive_empty_state_and_restore_keep_project_data() {
    let mut s = Source::new(Gallery::default());
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx, 920);
    for _ in 0..3 {
        click(&mut s, &mut tcx, SemanticRole::Button, "Archive project");
    }
    assert_eq!(s.view().workspace.selected, 0);
    assert!(s.view().workspace.projects.iter().all(|p| p.archived));
    named(&s, SemanticRole::Label, "No active projects");
    click(&mut s, &mut tcx, SemanticRole::Button, "Restore projects");
    assert_eq!(s.view().workspace.selected, 1);
    assert!(s.view().workspace.projects.iter().all(|p| !p.archived));
}
#[test]
fn theme_density_changes_shared_widget_geometry_and_stabilizes() {
    let mut s = Source::new(Gallery::default());
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx, 920);
    let before = named(&s, SemanticRole::Button, "Save changes").bounds;
    click(&mut s, &mut tcx, SemanticRole::CheckBox, "Compact");
    assert_eq!(s.theme().metrics, plico::Metrics::compact());
    let after = named(&s, SemanticRole::Button, "Save changes").bounds;
    assert!(after[3] - after[1] < before[3] - before[1]);
    frame(&mut s, &mut tcx, 920);
    assert_eq!(s.frame_diagnostics().backend.layout_runs, 0);
}

#[test]
fn release_choices_and_disclosure_work_with_pointer_keyboard_and_semantics() {
    let mut s = Source::new(Gallery {
        router: plico::Router::new(Page::Controls),
        ..Default::default()
    });
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx, 920);
    click(&mut s, &mut tcx, SemanticRole::RadioButton, "Beta");
    assert_eq!(
        named(&s, SemanticRole::RadioButton, "Beta").states.selected,
        Some(true)
    );
    // The channel now lives in component-local persisted state; it must
    // survive leaving and re-entering the page without a view-struct field.
    s.update(|view| view.router.go(Page::Layout));
    frame(&mut s, &mut tcx, 920);
    s.update(|view| view.router.back());
    frame(&mut s, &mut tcx, 920);
    assert_eq!(
        named(&s, SemanticRole::RadioButton, "Beta").states.selected,
        Some(true)
    );
    let app_state = serde_json::to_value(s.view()).unwrap();
    let local_state = s.persisted_snapshot().unwrap();
    let mut restored = Source::new(serde_json::from_value::<Gallery>(app_state).unwrap());
    restored.restore_persisted(&local_state);
    frame(&mut restored, &mut tcx, 920);
    assert_eq!(
        named(&restored, SemanticRole::RadioButton, "Beta")
            .states
            .selected,
        Some(true)
    );
    let details = named(&s, SemanticRole::Button, "Channel details");
    assert_eq!(details.states.expanded, Some(false));
    assert!(s.handle_semantic_action(SemanticAction::Focus { target: details.id }));
    s.handle_event(key("Enter", false));
    s.prepare_for_event(&mut tcx).unwrap();
    frame(&mut s, &mut tcx, 920);
    assert!(s.view().release_details);
    assert_eq!(
        named(&s, SemanticRole::Button, "Channel details")
            .states
            .expanded,
        Some(true)
    );
    assert!(
        (named(&s, SemanticRole::ProgressBar, "Validation coverage")
            .numeric_value
            .unwrap()
            - 0.75)
            .abs()
            < 1e-6
    );
    click(&mut s, &mut tcx, SemanticRole::ComboBox, "Channel");
    click(&mut s, &mut tcx, SemanticRole::Option, "Nightly");
    assert!(
        (named(&s, SemanticRole::ProgressBar, "Validation coverage")
            .numeric_value
            .unwrap()
            - 0.4)
            .abs()
            < 1e-6
    );
    click(&mut s, &mut tcx, SemanticRole::Button, "Channel details");
    assert!(!s.view().release_details);
}

#[test]
fn motion_page_spring_overshoots_settles_and_returns_to_idle() {
    use plico::VirtualClock;
    use std::time::Duration;
    let clock = VirtualClock::default();
    let mut s = plico_desktop::Source::with_clock(
        Gallery {
            router: plico::Router::new(Page::Motion),
            ..Default::default()
        },
        clock.clone(),
    );
    let mut tcx = TextContext::new();
    // The Motion page keeps an animated shader running, so has_anim is always
    // true here; the spring's own idle scheduling is covered by the
    // plico-motion unit tests. This test asserts the rendered value path.
    let chip_width = |s: &Source<Gallery>| {
        s.placed_nodes()
            .iter()
            .find(|p| p.paint.text.as_deref() == Some("Overshoot, then settle."))
            .map(|label| {
                s.placed_nodes()
                    .iter()
                    .find(|chip| chip.node_id == label.parent_node_id.expect("chip parent"))
                    .expect("chip placed")
                    .rect
            })
            .map(|rect| rect[2] - rect[0])
            .unwrap()
    };
    frame(&mut s, &mut tcx, 920);
    assert_eq!(chip_width(&s), 200.);

    s.handle_semantic_action(SemanticAction::Click {
        target: named(&s, SemanticRole::Button, "Animate spring").id,
    });
    frame(&mut s, &mut tcx, 920); // settle the click at t=0

    // Past the first overshoot peak: wider than the target it is heading for.
    clock.set(Duration::from_millis(250)).unwrap();
    frame(&mut s, &mut tcx, 920);
    assert!(
        chip_width(&s) > 330.,
        "underdamped spring must overshoot: {}",
        chip_width(&s)
    );

    // Settled exactly on the target.
    clock.set(Duration::from_secs(3)).unwrap();
    frame(&mut s, &mut tcx, 920);
    assert_eq!(chip_width(&s), 320.);
}

#[test]
fn route_history_recalls_focus_with_and_without_page_transitions() {
    use plico::prelude::*;

    struct Routes(plico::Router<u8>);
    impl HostView for Routes {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx)
                .width_percent(100.)
                .height_percent(100.)
                .children(|cx| {
                    button(cx).text("Outside");
                    let title = if self.0.current() == 0 {
                        "First"
                    } else {
                        "Second"
                    };
                    self.0.set_title(title);
                    self.0.view().show(cx, |cx, page| {
                        button(cx).text(if page == 0 {
                            "First page"
                        } else {
                            "Second page"
                        });
                    });
                    button(cx).text("After pages");
                });
        }
    }

    for (transition, reduced_motion) in [
        (plico::RouterTransition::None, false),
        (plico::RouterTransition::Slide, true),
        (plico::RouterTransition::Fade, false),
    ] {
        let mut router = plico::Router::new(0);
        router.transition = transition;
        let mut source = Source::new(Routes(router));
        source.set_reduced_motion(reduced_motion);
        source.set_semantics_enabled(true);
        let mut text = TextContext::new();
        source.build_frame(&mut text, 400, 300);
        assert!(source.take_accessibility_announcements().is_empty());
        let find = |source: &Source<Routes>, label: &str| {
            source
                .semantics()
                .node_by_role(SemanticRole::Button, label, None)
                .unwrap()
                .id
        };
        let first = find(&source, "First page");
        assert!(source.handle_semantic_action(SemanticAction::Focus { target: first }));
        source.build_frame(&mut text, 400, 300);
        assert_eq!(source.semantics().focus, Some(first));

        source.update(|view| view.0.go(1));
        source.build_frame(&mut text, 400, 300);
        assert!(source.take_accessibility_announcements().is_empty());
        let semantics = source.semantics();
        let group = semantics
            .node_by_role(SemanticRole::Group, "Second", None)
            .unwrap();
        assert!(group.states.focus_target);
        assert_eq!(semantics.focus, Some(group.id));
        let outside = find(&source, "Outside");
        let second = find(&source, "Second page");
        let after = find(&source, "After pages");
        source.handle_event(key("Tab", true));
        source.build_frame(&mut text, 400, 300);
        assert_eq!(source.semantics().focus, Some(outside));
        source.handle_event(key("Tab", false));
        source.build_frame(&mut text, 400, 300);
        assert_eq!(source.semantics().focus, Some(second));
        assert!(source.handle_semantic_action(SemanticAction::Focus { target: group.id }));
        source.handle_event(key("Tab", false));
        source.build_frame(&mut text, 400, 300);
        assert_eq!(source.semantics().focus, Some(second));
        source.handle_event(key("Tab", false));
        source.build_frame(&mut text, 400, 300);
        assert_eq!(source.semantics().focus, Some(after));
        source.handle_event(key("Tab", true));
        source.build_frame(&mut text, 400, 300);
        assert_eq!(source.semantics().focus, Some(second));
        source.update(|view| {
            view.0.back();
        });
        source.build_frame(&mut text, 400, 300);
        assert_eq!(
            source.semantics().focus,
            Some(first),
            "{transition:?}, reduced {reduced_motion}"
        );

        source.update(|view| {
            view.0.forward();
        });
        source.build_frame(&mut text, 400, 300);
        assert_eq!(source.semantics().focus, Some(second));
        assert!(source.handle_semantic_action(SemanticAction::Focus { target: outside }));
        source.update(|view| {
            view.0.back();
        });
        source.build_frame(&mut text, 400, 300);
        assert_eq!(source.semantics().focus, Some(outside));
        assert_eq!(source.take_accessibility_announcements(), ["First"]);

        source.update(|view| view.0.go(1));
        source.build_frame(&mut text, 400, 300);
        assert_eq!(source.semantics().focus, Some(outside));
        assert_eq!(source.take_accessibility_announcements(), ["Second"]);

        // Distinct destinations can intentionally have the same accessible name.
        source.update(|view| view.0.go(2));
        source.build_frame(&mut text, 400, 300);
        assert_eq!(source.take_accessibility_announcements(), ["Second"]);
        source.build_frame(&mut text, 400, 300);
        assert!(source.take_accessibility_announcements().is_empty());

        source.set_semantics_enabled(false);
        source.update(|view| view.0.go(0));
        source.build_frame(&mut text, 400, 300);
        source.set_semantics_enabled(true);
        source.build_frame(&mut text, 400, 300);
        assert!(source.take_accessibility_announcements().is_empty());
    }
}

#[test]
fn navigation_from_a_popup_focuses_the_destination_without_a_title_announcement() {
    use plico::prelude::*;

    struct Routes {
        menu: plico::PopoverState,
        router: plico::Router<bool>,
    }
    impl HostView for Routes {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx).height_percent(100.).children(|cx| {
                popover(cx, &mut self.menu, "Go to").children(|cx| {
                    if button(cx).text("Open details").clicked() {
                        cx.close_popover();
                        self.router.go(true);
                    }
                });
                let label = if self.router.current() {
                    "Details"
                } else {
                    "Home"
                };
                self.router
                    .view()
                    .page_label(label)
                    .show(cx, |cx, detailed| {
                        text(
                            cx,
                            if detailed {
                                "Detailed view"
                            } else {
                                "Home view"
                            },
                        );
                    });
            });
        }
    }

    let mut source = Source::new(Routes {
        menu: plico::PopoverState::default(),
        router: plico::Router::new(false),
    });
    source.set_reduced_motion(true);
    source.set_semantics_enabled(true);
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 300);
    let trigger = source
        .semantics()
        .node_by_role(SemanticRole::Button, "Go to", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Click { target: trigger }));
    source.build_frame(&mut text, 400, 300);
    let item = source
        .semantics()
        .node_by_role(SemanticRole::Button, "Open details", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Focus { target: item }));
    assert!(source.handle_semantic_action(SemanticAction::Click { target: item }));
    source.build_frame(&mut text, 400, 300);
    let snapshot = source.semantics();
    let page = snapshot
        .node_by_role(SemanticRole::Group, "Details", None)
        .unwrap()
        .id;
    assert_eq!(snapshot.focus, Some(page));
    assert!(source.take_accessibility_announcements().is_empty());
}
