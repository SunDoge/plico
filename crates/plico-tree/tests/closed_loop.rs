//! Minimal closed-loop verification for `plico-tree`:
//! - Compile-time component identity across branches and repeated helpers
//! - True O(1) hierarchical `ui.memo` (0 descendant visits)
//! - Owned builders + pointer/keyboard interaction (`button`, `switch`, `text_input`)
//! - Single-pass open custom `Widget::layout` (`form`, `aspect_fit`)
//! - Scoped `ui.provide` / `ui.env` & `ui.local` lifecycle

use plico_renderer::{
    FrameSource, KeyEvent, KeyPhase, Modifiers, Point as RendererPoint, PointerButton,
    PointerEvent, PointerPhase, PointerProperties, TextContext, UiEvent,
};
use plico_tree::{
    Size, Tree, TreeSource, TreeView, Ui,
    prelude::*,
    widgets::{AspectFitWidget, ButtonWidget, FormWidget, TextInputWidget, ToggleWidget},
};

fn pointer_event(phase: PointerPhase, x: f32, y: f32, button: Option<PointerButton>) -> UiEvent {
    UiEvent::Pointer(PointerEvent {
        phase,
        position: RendererPoint {
            x: f64::from(x),
            y: f64::from(y),
        },
        button,
        buttons: if button.is_some() && phase == PointerPhase::Down {
            1
        } else {
            0
        },
        modifiers: Modifiers::empty(),
        properties: PointerProperties::default(),
    })
}

fn click_at(source: &mut TreeSource<impl TreeView>, tcx: &mut TextContext, x: f32, y: f32) {
    source.dispatch(
        tcx,
        pointer_event(PointerPhase::Down, x, y, Some(PointerButton::Primary)),
    );
    source.dispatch(
        tcx,
        pointer_event(PointerPhase::Up, x, y, Some(PointerButton::Primary)),
    );
}

fn counter_card<'a>(title: &'a str, count: &'a mut i32) -> impl Component<Response = ()> + 'a {
    component_view(move |ui| {
        column()
            .padding(16.)
            .gap(12.)
            .radius(12.)
            .background(Color::Panel)
            .border(1., Color::Border)
            .show(ui, |ui| {
                text(title).font_size(16.).weight(600).show(ui);
                fmt!("{count}").font_size(36.).show(ui);
                divider().show(ui);
                row().gap(8.).show(ui, |ui| {
                    if button("−").ghost().show(ui).clicked() {
                        *count -= 1;
                    }
                    if button("+").primary().show(ui).clicked() {
                        *count += 1;
                    }
                    if button("Reset").show(ui).clicked() {
                        *count = 0;
                    }
                });
            });
    })
}

#[test]
fn component_identity_survives_branches_and_reuse() {
    let mut tree = Tree::new();
    #[component]
    fn show(ui: &mut Ui<'_>, expanded: bool) {
        if expanded {
            text("Expanded Details").show(ui);
        }
        button("Sibling").show(ui);
        let mut a = 0;
        let mut b = 0;
        counter_card("Counter A", &mut a).show(ui);
        counter_card("Counter B", &mut b).show(ui);
    }

    tree.declare(|ui| show(ui, false));
    let sib1 = tree
        .find_widget::<ButtonWidget>(|b| b.label == "Sibling")
        .unwrap();

    tree.declare(|ui| show(ui, true));
    let sib2 = tree
        .find_widget::<ButtonWidget>(|b| b.label == "Sibling")
        .unwrap();

    assert_eq!(sib1, sib2);
}

#[test]
fn true_o1_memo_skips_all_descendants() {
    let mut tree = Tree::new();
    let labels: Vec<String> = (0..1000).map(|i| format!("Row {i}")).collect();

    let mut run = |tick: usize| {
        tree.declare(|ui| {
            ui.memo((), |ui| {
                for (i, label) in labels.iter().enumerate() {
                    row().key(i).gap(8.).show(ui, |ui| {
                        text(label.as_str()).show(ui);
                        text("Idle").show(ui);
                    });
                }
            });
            fmt!("Tick {tick}").show(ui);
        })
    };

    let first = run(0);
    assert_eq!(first.visited, 1 + 1000 * 3 + 1);

    // Memo hit: visits ONLY the memo node + sibling formatted text (2 nodes, NOT 3,002!)
    let second = run(1);
    assert_eq!(second.visited, 2);
    assert_eq!(second.created, 0);
    assert_eq!(second.removed, 0);
}

#[derive(Default)]
struct InteractiveApp {
    count: i32,
    notifications: bool,
    query: String,
}

impl TreeView for InteractiveApp {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().padding(20.).gap(12.).show(ui, |ui| {
            fmt!("Count: {}", self.count).font_size(20.).show(ui);
            if button("Increment").primary().show(ui).clicked() {
                self.count += 1;
            }
            switch("Notifications", &mut self.notifications).show(ui);
            text_input("Search", &mut self.query)
                .placeholder("Type here")
                .show(ui);
        });
    }
}

#[test]
fn button_switch_and_text_input_closed_loop() {
    let mut tcx = TextContext::new();
    let mut source = TreeSource::new(InteractiveApp::default());
    source.prepare_for_event(&mut tcx).unwrap();
    source.tree.layout(&mut tcx, Size::new(640., 480.));

    // 1. Click Increment button
    let btn_id = source
        .tree
        .find_widget::<ButtonWidget>(|b| b.label == "Increment")
        .unwrap();
    let btn_rect = source.tree.rect_of(btn_id).expect("laid-out widget");
    click_at(
        &mut source,
        &mut tcx,
        btn_rect.center().x as f32,
        btn_rect.center().y as f32,
    );
    assert_eq!(source.view.count, 1);

    // 2. Click Notifications switch
    let sw_id = source
        .tree
        .find_widget::<ToggleWidget>(|t| t.label == "Notifications")
        .unwrap();
    let sw_rect = source.tree.rect_of(sw_id).expect("laid-out widget");
    click_at(
        &mut source,
        &mut tcx,
        sw_rect.center().x as f32,
        sw_rect.center().y as f32,
    );
    assert!(source.view.notifications);

    // 3. Focus TextInput and type "hi" + Backspace
    let input_id = source
        .tree
        .find_widget::<TextInputWidget>(|t| t.label == "Search")
        .unwrap();
    let input_rect = source.tree.rect_of(input_id).expect("laid-out widget");
    click_at(
        &mut source,
        &mut tcx,
        input_rect.center().x as f32,
        input_rect.center().y as f32,
    );
    for key in ["h", "i"] {
        source.dispatch(
            &mut tcx,
            UiEvent::Key(KeyEvent::logical(KeyPhase::Down, key, Modifiers::empty())),
        );
    }
    assert_eq!(source.view.query, "hi");
    source.dispatch(
        &mut tcx,
        UiEvent::Key(KeyEvent::logical(
            KeyPhase::Down,
            "Backspace",
            Modifiers::empty(),
        )),
    );
    assert_eq!(source.view.query, "h");
}

#[test]
fn single_pass_form_label_column_and_aspect_fit() {
    let mut tcx = TextContext::new();
    let mut tree = Tree::new();
    let mut email = String::new();
    let mut notify = false;

    tree.declare(|ui| {
        column().size_full().padding(16.).gap(16.).show(ui, |ui| {
            form().show(ui, |ui| {
                field("Email").show(ui, |ui| {
                    text_input("Email", &mut email).show(ui);
                });
                field("Notifications").show(ui, |ui| {
                    switch("Enable", &mut notify).show(ui);
                });
            });
            aspect_fit(16. / 9.).show(ui, |ui| {
                box_().size_full().background(Color::Panel).show(ui);
            });
        });
    });

    tree.layout(&mut tcx, Size::new(800., 600.));

    let form_id = tree.find_widget::<FormWidget>(|_| true).unwrap();
    let form_rect = tree.rect_of(form_id).expect("laid-out widget");
    assert!(form_rect.height() > 50.);

    let aspect_id = tree.find_widget::<AspectFitWidget>(|_| true).unwrap();
    let aspect_rect = tree.rect_of(aspect_id).expect("laid-out widget");
    assert!(aspect_rect.width() > 700.);
}

#[test]
fn scoped_provide_env_and_local_state_lifecycle() {
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    struct AccentTag(&'static str);

    let mut tree = Tree::new();
    let mut seen = Vec::new();
    let mut local_val = 0;

    fn show(ui: &mut Ui<'_>, seen: &mut Vec<Option<AccentTag>>, local_val: &mut u32) {
        seen.push(ui.env::<AccentTag>().copied());
        ui.provide(AccentTag("gold"), |ui| {
            seen.push(ui.env::<AccentTag>().copied());
            ui.local(
                || 41_u32,
                |n, _ui| {
                    *n += 1;
                    *local_val = *n;
                },
            );
        });
        seen.push(ui.env::<AccentTag>().copied());
    }

    tree.declare(|ui| show(ui, &mut seen, &mut local_val));
    assert_eq!(seen, vec![None, Some(AccentTag("gold")), None]);
    assert_eq!(local_val, 42);

    // Next frame: local state persists and increments to 43
    tree.declare(|ui| show(ui, &mut seen, &mut local_val));
    assert_eq!(local_val, 43);
}

#[test]
fn grid_slider_and_scroll_without_rebuild() {
    use plico_renderer::{GesturePhase, WheelDeltaMode, WheelEvent};
    use plico_tree::widgets::{ScrollWidget, SliderWidget};

    struct GridScrollApp {
        volume: f64,
        show_runs: usize,
    }

    impl TreeView for GridScrollApp {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.show_runs += 1;
            grid()
                .size_full()
                .padding(16.)
                .gap(12.)
                .grid_columns([fr(1.), fr(1.)])
                .grid_rows([fr(1.)])
                .show(ui, |ui| {
                    column().gap(8.).show(ui, |ui| {
                        slider("Volume", &mut self.volume, 0.0..=100.0)
                            .step(5.)
                            .show(ui);
                    });
                    scroll().height(120.).width_full().gap(4.).show(ui, |ui| {
                        for i in 0..30 {
                            text("Scroll item").key(i).show(ui);
                        }
                    });
                });
        }
    }

    let mut tcx = TextContext::new();
    let mut source = TreeSource::new(GridScrollApp {
        volume: 50.,
        show_runs: 0,
    });
    source.prepare_for_event(&mut tcx).unwrap();
    source.tree.layout(&mut tcx, Size::new(600., 300.));
    let runs_after_init = source.view.show_runs;

    // 1. Wheel scroll over the scroll viewport does NOT re-run show()!
    let scroll_id = source.tree.find_widget::<ScrollWidget>(|_| true).unwrap();
    let scroll_rect = source.tree.rect_of(scroll_id).expect("laid-out widget");
    source.dispatch(
        &mut tcx,
        UiEvent::Wheel(WheelEvent {
            position: RendererPoint {
                x: scroll_rect.center().x,
                y: scroll_rect.center().y,
            },
            delta_x: 0.,
            delta_y: 48.,
            delta_mode: WheelDeltaMode::Pixel,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::empty(),
        }),
    );
    assert_eq!(
        source.view.show_runs, runs_after_init,
        "scrolling must NOT re-run show()!"
    );

    // 2. Focus slider & press ArrowRight to step by +5
    let slider_id = source.tree.find_widget::<SliderWidget>(|_| true).unwrap();
    let slider_rect = source.tree.rect_of(slider_id).expect("laid-out widget");
    click_at(
        &mut source,
        &mut tcx,
        slider_rect.center().x as f32,
        slider_rect.center().y as f32,
    );
    let after_click = source.view.volume;
    source.dispatch(
        &mut tcx,
        UiEvent::Key(KeyEvent::logical(
            KeyPhase::Down,
            "ArrowRight",
            Modifiers::empty(),
        )),
    );
    assert!((source.view.volume - (after_click + 5.)).abs() < 1e-6);
}

#[test]
fn duplicate_key_diagnostics_and_clean_frame_layout_paint_cache() {
    use plico_renderer::Scene;

    let mut dup_tree = Tree::new();
    let stats = dup_tree.declare(|ui| {
        text("A").key("duplicate").show(ui);
        text("B").key("duplicate").show(ui);
    });
    assert_eq!(stats.duplicate_keys, 1);

    // 2. Clean-frame layout & paint caching + sparse hover repaint
    let mut tcx = TextContext::new();
    let mut scene = Scene::new();
    let mut tree = Tree::new();
    let viewport = Size::new(500., 300.);

    let show = |ui: &mut Ui<'_>| {
        row().gap(12.).padding(16.).show(ui, |ui| {
            column().gap(4.).show(ui, |ui| {
                for i in 0..10 {
                    text("Sibling").key(i).show(ui);
                }
            });
            button("Target").primary().show(ui);
        });
    };

    tree.declare(show);
    tree.layout(&mut tcx, viewport);
    tree.paint(&mut scene, &mut tcx, viewport);
    let initial_paint_runs = tree.last_paint_runs();
    assert!(initial_paint_runs >= 10);

    // Re-layout & re-paint with NO changes: 0 layout runs and 0 paint runs!
    tree.layout(&mut tcx, viewport);
    tree.paint(&mut scene, &mut tcx, viewport);
    assert_eq!(tree.last_layout_runs(), 0, "clean frame must skip layout");
    assert_eq!(
        tree.last_paint_runs(),
        0,
        "clean frame must replay cached root scene"
    );

    // Hover over Target button: 0 layout runs, only Target + its ancestors repaint (NOT the 10 siblings!)
    let btn_id = tree
        .find_widget::<ButtonWidget>(|b| b.label == "Target")
        .unwrap();
    let btn_rect = tree.rect_of(btn_id).expect("laid-out widget");
    tree.handle_event(&pointer_event(
        PointerPhase::Move,
        btn_rect.center().x as f32,
        btn_rect.center().y as f32,
        None,
    ));
    tree.layout(&mut tcx, viewport);
    tree.paint(&mut scene, &mut tcx, viewport);
    assert_eq!(tree.last_layout_runs(), 0, "hover must not trigger layout");
    assert!(
        tree.last_paint_runs() <= 4 && tree.last_paint_runs() > 0,
        "hover should only repaint Target + ancestor chain, got {} paint runs (initial was {})",
        tree.last_paint_runs(),
        initial_paint_runs
    );
}

#[test]
fn portal_modal_escapes_clip_blocks_background_and_exposes_semantics() {
    use plico_renderer::SemanticRole;

    struct ModalApp {
        open: bool,
        bg_clicks: usize,
        confirm_clicks: usize,
    }

    impl TreeView for ModalApp {
        fn show(&mut self, ui: &mut Ui<'_>) {
            scroll().size_full().padding(20.).gap(12.).show(ui, |ui| {
                if button("Background Action").show(ui).clicked() {
                    self.bg_clicks += 1;
                }
                if modal("Confirm Delete", self.open)
                    .show(ui, |ui| {
                        text("Are you sure?").show(ui);
                        if button("Confirm").primary().show(ui).clicked() {
                            self.confirm_clicks += 1;
                            self.open = false;
                        }
                    })
                    .dismissed()
                {
                    self.open = false;
                }
            });
        }
    }

    let mut tcx = TextContext::new();
    let mut source = TreeSource::new(ModalApp {
        open: true,
        bg_clicks: 0,
        confirm_clicks: 0,
    });
    source.set_semantics_enabled(true);
    source.prepare_for_event(&mut tcx).unwrap();
    let mut scene = plico_renderer::Scene::new();
    source
        .render_frame(&mut scene, &mut tcx, (600, 400), 1.)
        .unwrap();

    let modal_root = source.semantic_snapshot().unwrap().modal_root;
    assert!(modal_root.is_some());

    source
        .render_frame(&mut scene, &mut tcx, (600, 400), 1.)
        .unwrap();
    assert_eq!(source.tree.last_layout_runs(), 0);

    // A cached frame must still expose the same modal and block background input.
    let sem = source.semantic_snapshot().expect("semantics enabled");
    assert_eq!(sem.modal_root, modal_root);
    assert!(
        sem.nodes
            .iter()
            .any(|n| n.role == SemanticRole::Dialog && n.label.as_deref() == Some("Confirm Delete"))
    );

    // 2. Clicking on Background Action while modal is open must be blocked!
    let bg_id = source
        .tree
        .find_widget::<ButtonWidget>(|b| b.label == "Background Action")
        .unwrap();
    let bg_rect = source.tree.rect_of(bg_id).expect("laid-out widget");
    click_at(
        &mut source,
        &mut tcx,
        bg_rect.center().x as f32,
        bg_rect.center().y as f32,
    );
    assert_eq!(
        source.view.bg_clicks, 0,
        "modal must block background clicks"
    );

    // 3. Re-open and close with Escape
    source.view.open = true;
    source.tree.declare(|ui| source.view.show(ui));
    source.tree.layout(&mut tcx, Size::new(600., 400.));
    source.dispatch(
        &mut tcx,
        UiEvent::Key(KeyEvent::logical(
            KeyPhase::Down,
            "Escape",
            Modifiers::empty(),
        )),
    );
    assert!(!source.view.open, "Escape must dismiss modal");
}

#[test]
fn host_schedules_tree_animations_and_deferred_rebuilds() {
    use std::time::Duration;

    struct Scheduled {
        ticks: usize,
    }

    impl TreeView for Scheduled {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.ticks += 1;
            if ui.now() < Duration::from_secs(2) {
                ui.request_rebuild_at(Duration::from_secs(2));
            } else if ui.now() < Duration::from_secs(3) {
                ui.request_animation_frame();
            }
        }
    }

    let clock = plico::VirtualClock::default();
    let mut source = TreeSource::with_clock(Scheduled { ticks: 0 }, clock.clone());
    let mut text = TextContext::new();
    source.prepare_layout(&mut text, 320, 200).unwrap();
    assert!(!source.has_anim());
    assert!(source.animation_deadline().is_some());

    clock.set(Duration::from_secs(1)).unwrap();
    source.prepare_layout(&mut text, 320, 200).unwrap();
    assert_eq!(source.view().ticks, 1);

    clock.set(Duration::from_secs(2)).unwrap();
    source.prepare_layout(&mut text, 320, 200).unwrap();
    assert_eq!(source.view().ticks, 2);
    assert!(source.animation_deadline().is_none());
    assert!(source.has_anim());

    clock.set(Duration::from_secs(3)).unwrap();
    source.prepare_layout(&mut text, 320, 200).unwrap();
    assert_eq!(source.view().ticks, 3);
    assert!(source.animation_deadline().is_none());
    assert!(!source.has_anim());
}

#[test]
fn shader_surface_reuses_identity_through_pause_and_scale_changes() {
    use plico_renderer::{PaintCommand, Scene};
    use std::time::Duration;

    struct ShaderApp {
        paused: bool,
    }

    impl TreeView for ShaderApp {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let asset = plico::ShaderAsset::new(
                "fn plico_effect(uv: vec2<f32>) -> vec4<f32> { return vec4<f32>(uv, 0., 1.); }",
            );
            shader(&asset)
                .size_full()
                .values(&[0.25])
                .animated(true)
                .paused(self.paused)
                .show(ui)
                .unwrap();
        }
    }

    fn effect(scene: &Scene) -> plico_renderer::ShaderEffect {
        scene
            .flattened()
            .commands
            .iter()
            .find_map(|command| match command {
                PaintCommand::Shader { effect, .. } => Some(effect.clone()),
                _ => None,
            })
            .expect("the tree should paint a shader effect")
    }

    let clock = plico::VirtualClock::default();
    let mut source = TreeSource::with_clock(ShaderApp { paused: false }, clock.clone());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (120, 80), 1.)
        .unwrap();
    let id = effect(&scene).id();
    assert!(source.has_anim());

    clock.set(Duration::from_secs(1)).unwrap();
    source.update(|view| view.paused = true);
    source
        .render_frame(&mut scene, &mut text, (120, 80), 1.)
        .unwrap();
    assert!(!source.has_anim());
    assert_eq!(effect(&scene).uniform_words()[2], 1.);

    clock.set(Duration::from_secs(4)).unwrap();
    source
        .render_frame(&mut scene, &mut text, (120, 80), 2.)
        .unwrap();
    let paused = effect(&scene);
    assert_eq!(paused.id(), id);
    assert_eq!(paused.uniform_words()[..5], [240., 160., 1., 2., 0.25]);

    source.update(|view| view.paused = false);
    source
        .render_frame(&mut scene, &mut text, (120, 80), 2.)
        .unwrap();
    assert!(source.has_anim());
    clock.set(Duration::from_secs(5)).unwrap();
    source
        .render_frame(&mut scene, &mut text, (120, 80), 2.)
        .unwrap();
    assert_eq!(effect(&scene).uniform_words()[2], 2.);
}

#[test]
fn remounted_widgets_reject_stale_and_foreign_handles() {
    use plico_renderer::SemanticAction;

    #[derive(Default)]
    struct Demo {
        visible: bool,
        clicks: usize,
    }

    impl TreeView for Demo {
        fn show(&mut self, ui: &mut Ui<'_>) {
            if self.visible && button("Count").key("persistent-key").show(ui).clicked() {
                self.clicks += 1;
            }
        }
    }

    let mut tester = plico_tree::TreeTester::new(Demo {
        visible: true,
        ..Demo::default()
    });
    let widget = |tree: &Tree| {
        tree.find_widget::<ButtonWidget>(|widget| widget.label == "Count")
            .expect("retained Count button")
    };
    let original = widget(&tester.source.tree);
    let original_semantics = tester.find("Count").unwrap().id;
    tester.source.request_rebuild();
    tester.frame();
    assert_eq!(widget(&tester.source.tree), original);

    tester.source.update(|view| view.visible = false);
    tester.frame();
    assert_eq!(tester.source.tree.rect_of(original), None);
    tester.source.update(|view| view.visible = true);
    tester.frame();

    let current = widget(&tester.source.tree);
    let current_semantics = tester.find("Count").unwrap().id;
    assert_ne!(current, original);
    // Low bits deliberately identify the reused arena slot.
    assert_eq!(current.raw() as u32, original.raw() as u32);
    assert_eq!(tester.source.tree.rect_of(original), None);
    assert!(tester.source.tree.rect_of(current).is_some());

    let mut other = Tree::new();
    other.declare(|ui| {
        let (id, _) = ui.widget(button("Count"));
        assert_eq!(ui.rect_of(id), None);
        assert_eq!(ui.rect_of(current), None);
    });
    assert_ne!(widget(&other), current);
    assert_eq!(other.rect_of(current), None);
    assert_eq!(tester.source.tree.rect_of(widget(&other)), None);

    assert!(
        !tester.source.handle_semantic_action(SemanticAction::Click {
            target: original_semantics,
        })
    );
    assert!(
        !tester.source.handle_semantic_action(SemanticAction::Focus {
            target: original_semantics,
        })
    );
    assert_eq!(tester.view().clicks, 0);
    assert!(tester.source.handle_semantic_action(SemanticAction::Focus {
        target: current_semantics,
    }));
    assert_eq!(tester.source.focused(), Some(current));
    assert!(tester.source.handle_semantic_action(SemanticAction::Click {
        target: current_semantics,
    }));
    assert_eq!(tester.view().clicks, 1);
}

#[test]
fn native_web_view_uses_clipped_geometry_and_directional_tab_stops() {
    use plico::EmbeddedViewKey;
    use plico_renderer::{Scene, platform::EmbeddedViewFocus};

    struct Demo {
        view: EmbeddedViewKey,
        shown: bool,
    }

    impl TreeView for Demo {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().padding(12.).gap(8.).show(ui, |ui| {
                button("Before").show(ui);
                scroll().width_full().height(110.).show(ui, |ui| {
                    if self.shown {
                        web_view(self.view)
                            .aria_label("Embedded browser")
                            .width(200.)
                            .height(180.)
                            .radius(14.)
                            .show(ui, |ui| {
                                row()
                                    .absolute(20., 8.)
                                    .size(80., 32.)
                                    .background(Color::Accent)
                                    .show(ui, |_| {});
                            });
                    }
                });
                button("After").show(ui);
            });
        }
    }

    let key = EmbeddedViewKey::from_parts(1, 1).unwrap();
    let mut source = TreeSource::new(Demo {
        view: key,
        shown: true,
    });
    source.set_embedded_view_underlays(&[key]);
    source.set_semantics_enabled(true);
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    source
        .render_frame(&mut scene, &mut text, (320, 260), 1.5)
        .unwrap();
    let placements = source.composited_embedded_views();
    let [placement] = placements.as_slice() else {
        panic!("expected one placement")
    };
    assert_eq!(placement.key, key);
    assert_eq!(placement.layout_size, [200., 180.]);
    assert_eq!(placement.radii, [14.; 4]);
    assert_eq!(placement.clip[3] - placement.clip[1], 110.);
    assert_eq!(placement.covers.len(), 1);
    assert_eq!(placement.covers[0][2] - placement.covers[0][0], 80.);
    assert!(placement.interactive);
    let snapshot = source.semantic_snapshot().unwrap();
    let semantic = snapshot
        .nodes
        .iter()
        .find(|node| node.label.as_deref() == Some("Embedded browser"))
        .unwrap();
    assert_eq!(
        source.embedded_view_for_semantic_focus(semantic.id),
        Some(key)
    );

    source.set_embedded_view_tab_stops(&[key]);
    let tab = |modifiers| UiEvent::Key(KeyEvent::logical(KeyPhase::Down, "Tab", modifiers));
    assert!(source.dispatch(&mut text, tab(Modifiers::empty())).handled);
    let response = source.dispatch(&mut text, tab(Modifiers::empty()));
    assert_eq!(
        response.embedded_view_focus,
        Some(EmbeddedViewFocus {
            key,
            backwards: false
        })
    );
    let response = source.dispatch(
        &mut text,
        UiEvent::EmbeddedViewTabExit(EmbeddedViewFocus {
            key,
            backwards: false,
        }),
    );
    assert!(response.handled && response.embedded_view_focus.is_none());
    let response = source.dispatch(&mut text, tab(Modifiers::SHIFT));
    assert_eq!(
        response.embedded_view_focus,
        Some(EmbeddedViewFocus {
            key,
            backwards: true
        })
    );

    source.update(|view| view.shown = false);
    source
        .render_frame(&mut scene, &mut text, (320, 260), 1.5)
        .unwrap();
    assert!(source.composited_embedded_views().is_empty());
    assert_eq!(source.embedded_view_for_semantic_focus(semantic.id), None);
}

#[test]
fn tree_tester_settles_motion_with_the_host_clock_and_resizes_at_the_same_time() {
    use std::time::Duration;

    #[derive(Default)]
    struct Animation {
        sample: plico::FrameTime,
        viewport: Size,
    }

    impl TreeView for Animation {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.sample = ui.time();
            let [width, height] = ui.viewport_size();
            self.viewport = Size::new(width, height);
            if self.sample.now < Duration::from_millis(30) {
                ui.request_animation_frame();
            }
        }
    }

    let mut tester = plico_tree::TreeTester::new(Animation::default());
    let ten_ms = Duration::from_millis(10);
    assert!(tester.frame_pending());
    assert!(!tester.settle_for(2, ten_ms));
    assert_eq!(tester.view().sample.now, ten_ms * 2);
    assert_eq!(tester.view().sample.delta, ten_ms);
    tester.resize(401, 301);
    assert_eq!(tester.view().viewport, Size::new(401., 301.));
    assert_eq!(tester.view().sample.now, ten_ms * 2);
    assert!(tester.settle_for(1, ten_ms));
    assert!(tester.settle_for(1, ten_ms));
    assert_eq!(tester.view().sample.now, ten_ms * 3);
}

#[test]
fn frame_scales_scene_roots_and_keeps_layout_and_input_logical() {
    use kurbo::{Affine, Shape};
    use plico_renderer::{Scene, SemanticRole, paint::PaintCommand};

    fn face_bounds(scene: &Scene, scale: f64) -> kurbo::Rect {
        let flat = scene.flattened();
        let mut fills = flat.commands.iter().filter_map(|command| match command {
            PaintCommand::Fill {
                transform, shape, ..
            } => Some((*transform, shape)),
            _ => None,
        });
        assert_eq!(fills.next().unwrap().0, Affine::scale(scale));
        let (transform, shape) = fills.next().expect("checkbox face");
        transform.transform_rect_bbox(shape.bounding_box())
    }

    struct View(bool);
    impl TreeView for View {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().padding(12.).show(ui, |ui| {
                checkbox("Include logs", &mut self.0).show(ui);
            });
        }
    }

    let mut source = TreeSource::new(View(false));
    let mut text = TextContext::default();
    let mut scene = Scene::new();
    source.set_semantics_enabled(true);
    source
        .render_frame(&mut scene, &mut text, (200, 100), 1.)
        .unwrap();
    let face = face_bounds(&scene, 1.);
    let bounds = source
        .semantics()
        .node_by_role(SemanticRole::CheckBox, "Include logs", None)
        .unwrap()
        .bounds;

    source
        .render_frame(&mut scene, &mut text, (200, 100), 2.)
        .unwrap();
    // The checkbox can carry its internal offset in the path or its transform.
    assert_eq!(face.x0, 12.);
    assert_eq!(
        face_bounds(&scene, 2.),
        Affine::scale(2.).transform_rect_bbox(face)
    );
    assert_eq!(
        source
            .semantics()
            .node_by_role(SemanticRole::CheckBox, "Include logs", None)
            .unwrap()
            .bounds,
        bounds
    );
    let [x0, y0, x1, y1] = bounds;
    click_at(&mut source, &mut text, (x0 + x1) / 2., (y0 + y1) / 2.);
    assert!(source.view().0);
}

#[test]
fn an_async_local_wakes_once_per_batch_and_stops_after_unmount() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    #[derive(Default)]
    struct AsyncView {
        mounted: bool,
        handle: Option<plico_tree::RebuildHandle>,
    }

    impl TreeView for AsyncView {
        fn show(&mut self, ui: &mut Ui<'_>) {
            if self.mounted {
                ui.local_async(
                    |handle| handle,
                    |handle, ui| {
                        self.handle = Some(handle.clone());
                        text("Mounted").show(ui);
                    },
                );
            }
        }
    }

    let mut tester = plico_tree::TreeTester::new(AsyncView {
        mounted: true,
        ..Default::default()
    });
    let handle = tester.view().handle.clone().unwrap();
    let wakes = Arc::new(AtomicUsize::new(0));
    tester.source.set_wake_callback(Arc::new({
        let wakes = wakes.clone();
        move || {
            wakes.fetch_add(1, Ordering::Relaxed);
        }
    }));

    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| handle.request());
        }
    });
    assert_eq!(wakes.load(Ordering::Relaxed), 1);
    assert!(tester.source.poll_async());
    assert!(!tester.source.poll_async());

    handle.request();
    assert_eq!(wakes.load(Ordering::Relaxed), 2);
    tester.source.update(|view| view.mounted = false);
    tester.frame();
    assert!(!tester.has_text("Mounted"));
    assert!(!tester.source.poll_async());
    handle.request();
    assert_eq!(wakes.load(Ordering::Relaxed), 2);
}

#[test]
fn control_labels_reuse_layout_during_paint() {
    let mut tree = Tree::new();
    let mut text = TextContext::new();
    let viewport = Size::new(400., 200.);
    tree.set_theme(Theme::light());
    tree.declare(|ui| {
        field("Notifications").show(ui, |ui| {
            checkbox("Enabled", &mut false).show(ui);
            button("Save").size(120., 36.).show(ui);
        });
    });
    tree.layout(&mut text, viewport);
    let measured = text.take_text_stats();
    assert!(measured.native + measured.fallbacks() >= 3);
    let mut paint_requests = |tree: &mut Tree| {
        tree.paint(&mut plico_renderer::Scene::new(), &mut text, viewport);
        assert!(tree.last_paint_runs() > 0);
        let stats = text.take_text_stats();
        stats.native + stats.fallbacks()
    };
    assert_eq!(paint_requests(&mut tree), 0);
    tree.set_theme(Theme::dark());
    assert_eq!(paint_requests(&mut tree), 3);
    tree.set_theme(Theme::light());
    tree.set_theme(Theme::dark());
    assert_eq!(paint_requests(&mut tree), 0);
}

#[test]
fn plain_text_keeps_measured_glyphs_until_color_changes() {
    let mut tree = Tree::new();
    let mut context = TextContext::new();
    let viewport = Size::new(400., 80.);
    tree.set_theme(Theme::light());
    tree.declare(|ui| {
        row().show(ui, |ui| {
            text("Stable").wrap(false).show(ui);
        });
    });
    tree.layout(&mut context, viewport);
    let measured = context.take_text_stats();
    assert_eq!(measured.native + measured.fallbacks(), 1);
    tree.paint(&mut plico_renderer::Scene::new(), &mut context, viewport);
    assert_eq!(context.take_text_stats().explicit, 0);
    tree.set_theme(Theme::dark());
    tree.paint(&mut plico_renderer::Scene::new(), &mut context, viewport);
    assert_eq!(context.take_text_stats().explicit, 1);
}
