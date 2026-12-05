use plico::prelude::*;
use plico_renderer::{
    FrameSource, ImeEvent, Point, PointerButton, PointerPhase, Scene, SemanticAction, SemanticRole,
    TextContext, UiEvent, WheelDeltaMode,
};
use plico_runtime::{HostView, Source};
use std::sync::Arc;

#[path = "../../../tests/support/pointer.rs"]
mod pointer_events;
#[path = "../../../tests/support/wheel.rs"]
mod wheel_events;
struct Form {
    buffers: Vec<TextBuffer>,
    offset: f32,
    width: f32,
    placeholder: &'static str,
    selectable: bool,
    scroll: bool,
    dark: bool,
    checked: bool,
    font: u16,
}
impl Form {
    fn new(count: usize) -> Self {
        Self {
            buffers: (0..count).map(|_| TextBuffer::new()).collect(),
            offset: 10.,
            width: 250.,
            placeholder: "Hint",
            selectable: false,
            scroll: false,
            dark: false,
            checked: false,
            font: 14,
        }
    }
}
impl HostView for Form {
    fn theme(&self) -> Theme {
        if self.dark {
            Theme::dark()
        } else {
            Theme::light()
        }
    }
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        let form = column(cx).gap(8);
        let form = if self.scroll {
            form.height(240.).scroll_y(true)
        } else {
            form
        };
        form.children(|cx| {
            column(cx).height(self.offset).children(|_| {});
            column(cx).selectable(self.selectable).children(|cx| {
                text(cx, "Selectable label");
            });
            checkbox(cx, "Unrelated toggle", &mut self.checked);
            for (index, buffer) in self.buffers.iter().enumerate() {
                cx.keyed(index as u64, |cx| {
                    text_input(cx, format!("Field {index}"), buffer)
                        .width(self.width)
                        .height(36.)
                        .font_size(self.font)
                        .placeholder(self.placeholder);
                });
            }
        });
    }
}
fn frame(s: &mut Source<Form>, text: &mut TextContext) {
    s.render_frame(&mut Scene::new(), text, (600, 2200), 1.)
        .unwrap();
}
fn stats<V: HostView>(source: &Source<V>) -> plico_runtime::BackendStats {
    source.frame_diagnostics().backend
}
fn input<'a>(s: &'a Source<Form>, label: &str) -> &'a plico_renderer::layout::PlacedNode {
    let bounds = s
        .semantics()
        .node_by_role(SemanticRole::TextInput, label, None)
        .unwrap()
        .bounds;
    s.placed_nodes()
        .iter()
        .find(|n| n.rect == bounds && n.paint.widget.is_some())
        .unwrap()
}

fn focus(s: &mut Source<Form>, label: &str) {
    let id = s
        .semantics()
        .node_by_role(SemanticRole::TextInput, label, None)
        .unwrap()
        .id;
    assert!(s.handle_semantic_action(SemanticAction::Focus { target: id }));
}
#[test]
fn moving_unchanged_inputs_reuses_local_fragments_and_focus_geometry() {
    let mut s = Source::new(Form::new(20));
    s.set_reduced_motion(true);
    let mut text = TextContext::new();
    frame(&mut s, &mut text);
    assert_eq!(stats(&s).input_rebuilds, 20);
    assert_eq!(stats(&s).selection_visits, 0);
    assert_eq!(stats(&s).slider_visits, 0);
    assert_eq!(stats(&s).shader_visits, 0);
    focus(&mut s, "Field 0");
    frame(&mut s, &mut text);
    let caret = s.ime_state().unwrap().cursor_area;
    let fragment = input(&s, "Field 0").paint.widget.clone().unwrap();
    s.update(|view| view.offset += 40.);
    frame(&mut s, &mut text);
    assert!(stats(&s).layout_runs > 0);
    assert_eq!(stats(&s).input_rebuilds, 0);
    assert_eq!(stats(&s).input_reuses, 20);
    assert!(Arc::ptr_eq(
        &fragment,
        input(&s, "Field 0").paint.widget.as_ref().unwrap()
    ));
    let next = s.ime_state().unwrap().cursor_area;
    assert!((next[1] - caret[1] - 40.).abs() < 1.);
    assert!((next[3] - caret[3] - 40.).abs() < 1.);
    assert!(s.handle_event(UiEvent::TextInput("中文".into())).handled);
    frame(&mut s, &mut text);
    assert_eq!(
        stats(&s).input_rebuilds,
        1,
        "editing one buffer must not repaint the other 19"
    );
    assert_eq!(
        stats(&s).input_reuses,
        0,
        "fixed-size editing does not even visit unrelated inputs"
    );
    assert_eq!(s.view().buffers[0].text().as_deref(), Some("中文"));
    assert!(!Arc::ptr_eq(
        &fragment,
        input(&s, "Field 0").paint.widget.as_ref().unwrap()
    ));
    let fragment = input(&s, "Field 0").paint.widget.clone().unwrap();
    s.handle_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "候補".into(),
        cursor: None,
    }));
    frame(&mut s, &mut text);
    assert!(stats(&s).input_rebuilds >= 1);
    assert!(!Arc::ptr_eq(
        &fragment,
        input(&s, "Field 0").paint.widget.as_ref().unwrap()
    ));
}
#[test]
fn parent_scroll_reuses_unfocused_inputs_and_moves_the_focused_caret() {
    let mut form = Form::new(20);
    form.scroll = true;
    let mut source = Source::new(form);
    let mut text = TextContext::new();
    frame(&mut source, &mut text);
    focus(&mut source, "Field 0");
    frame(&mut source, &mut text);

    let fragment = input(&source, "Field 1").paint.widget.clone().unwrap();
    let caret = source.ime_state().unwrap().cursor_area;
    assert!(
        source
            .handle_event(wheel_events::scroll(
                Point { x: 300., y: 120. },
                [0., 12.25],
                WheelDeltaMode::Pixel,
            ))
            .handled
    );
    frame(&mut source, &mut text);
    assert_eq!(stats(&source).layout_runs, 0);
    assert_eq!(stats(&source).input_rebuilds, 0);
    assert_eq!(stats(&source).input_scroll_reuses, 19);
    assert!(Arc::ptr_eq(
        input(&source, "Field 1").paint.widget.as_ref().unwrap(),
        &fragment,
    ));
    let next = source.ime_state().unwrap().cursor_area;
    assert!((next[1] - caret[1] + 12.25).abs() < 1.);
    assert!((next[3] - caret[3] + 12.25).abs() < 1.);
}

#[test]
fn input_fragment_cache_invalidates_for_context_style_size_and_buffer_rebinding() {
    let mut s = Source::new(Form::new(2));
    s.set_reduced_motion(true);
    let mut text = TextContext::new();
    frame(&mut s, &mut text);
    let first = input(&s, "Field 0").paint.widget.clone().unwrap();
    s.update(|view| {
        view.buffers[0] = TextBuffer::new();
        view.offset += 1.;
    });
    frame(&mut s, &mut text);
    assert_eq!(
        stats(&s).input_rebuilds,
        1,
        "different empty buffers still have different caret/revision identity"
    );
    assert!(!Arc::ptr_eq(
        &first,
        input(&s, "Field 0").paint.widget.as_ref().unwrap()
    ));
    for change in 0..7 {
        match change {
            0 => s.update(|view| view.placeholder = "New hint"),
            1 => s.update(|view| view.width = 210.),
            2 => s.update(|view| view.dark = true),
            3 => text.clear_caches(),
            4 => text = TextContext::new(),
            5 => s.set_font_family("monospace"),
            _ => s.update(|view| view.font = 20),
        }
        s.update(|view| view.offset += 1.);
        frame(&mut s, &mut text);
        assert_eq!(stats(&s).input_rebuilds, 2, "cache invalidation {change}");
    }
}
#[test]
fn enabling_and_removing_last_selectable_owner_updates_selection_index() {
    let mut s = Source::new(Form::new(1));
    let mut text = TextContext::new();
    frame(&mut s, &mut text);
    assert_eq!(stats(&s).selection_visits, 0);
    s.update(|view| view.selectable = true);
    frame(&mut s, &mut text);
    assert!(stats(&s).selection_visits > 0);
    s.update(|view| view.selectable = false);
    frame(&mut s, &mut text);
    // The previous selectable paragraph is invalidated once; later paint/layout
    // work must no longer rebuild an empty selection model.
    s.update(|view| view.offset += 1.);
    frame(&mut s, &mut text);
    assert_eq!(stats(&s).selection_visits, 0);
    assert!(s.selected_text().is_none());
}

#[test]
fn scrolling_read_only_text_reuses_local_selection_and_moves_hit_geometry() {
    struct Document(&'static str);
    impl HostView for Document {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .width(240.)
                .height(150.)
                .scroll_y(true)
                .selectable(true)
                + |cx| {
                    text(cx, "First paragraph").height(30.).shrink(0.);
                    text(cx, self.0).height(30.).shrink(0.);
                    for row in 0_u64..30 {
                        text(cx, "Ordinary row").key(row).height(30.).shrink(0.);
                    }
                };
        }
    }

    let mut source = Source::new(Document("Second paragraph"));
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let paragraph = |source: &Source<Document>, label| {
        source
            .placed_nodes()
            .iter()
            .position(|node| node.paint.text.as_deref() == Some(label))
            .unwrap()
    };
    let drag = |source: &mut Source<Document>, text: &mut TextContext, label, end| {
        let node = &source.placed_nodes()[paragraph(source, label)];
        let layout = plico_renderer::scene::layout_node_paragraph(text, node).unwrap();
        let caret = |byte| {
            let rect = layout.caret_rect(byte).unwrap();
            Point {
                x: f64::from(node.content_origin[0] + rect[0]) + 0.1,
                y: f64::from(node.content_origin[1] + (rect[1] + rect[3]) * 0.5),
            }
        };
        let (start, end) = (caret(0), caret(end));
        for (phase, position, button, buttons) in [
            (PointerPhase::Down, start, Some(PointerButton::Primary), 1),
            (PointerPhase::Move, end, None, 1),
            (PointerPhase::Up, end, Some(PointerButton::Primary), 0),
        ] {
            source.handle_event(pointer_events::event(
                phase,
                position,
                button,
                buttons,
                Modifiers::empty(),
            ));
        }
    };

    source
        .render_frame(&mut scene, &mut text, (300, 180), 1.)
        .unwrap();
    drag(&mut source, &mut text, "First paragraph", 5);
    source
        .render_frame(&mut scene, &mut text, (300, 180), 1.)
        .unwrap();
    assert_eq!(source.selected_text().as_deref(), Some("First"));
    let first = paragraph(&source, "First paragraph");
    let local = source.placed_nodes()[first].paint.selection_rects.clone();
    let origin = source.placed_nodes()[first].content_origin;
    assert!(!local.is_empty());

    assert!(
        source
            .handle_event(wheel_events::scroll(
                Point { x: 210., y: 100. },
                [0., 15.25],
                WheelDeltaMode::Pixel,
            ))
            .handled
    );
    source
        .render_frame(&mut scene, &mut text, (300, 180), 1.)
        .unwrap();
    assert!(stats(&source).flatten_visits > 0);
    assert_eq!(stats(&source).selection_visits, 0);
    assert_eq!(source.selected_text().as_deref(), Some("First"));
    let node = &source.placed_nodes()[first];
    assert_eq!(node.content_origin[1], origin[1] - 15.25);
    assert!(Arc::ptr_eq(&node.paint.selection_rects, &local));

    drag(&mut source, &mut text, "Second paragraph", 6);
    assert_eq!(source.selected_text().as_deref(), Some("Second"));
    source
        .render_frame(&mut scene, &mut text, (300, 180), 1.)
        .unwrap();
    assert_eq!(stats(&source).selection_visits, 0);
    assert!(
        source.placed_nodes()[first]
            .paint
            .selection_rects
            .is_empty()
    );
    let second = paragraph(&source, "Second paragraph");
    assert!(
        !source.placed_nodes()[second]
            .paint
            .selection_rects
            .is_empty()
    );
    source.update(|view| view.0 = "Replacement");
    source
        .render_frame(&mut scene, &mut text, (300, 180), 1.)
        .unwrap();
    assert!(stats(&source).selection_visits > 0);
    assert!(source.selected_text().is_none());
}

#[test]
fn shader_registry_tracks_mount_and_unmount_without_gpu_rasterization() {
    static EFFECT: ShaderAsset =
        ShaderAsset::new("fn plico_effect(_uv: vec2<f32>) -> vec4<f32> { return vec4<f32>(1.0); }");
    struct Demo {
        present: bool,
    }
    impl HostView for Demo {
        #[component]
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx).children(|cx| {
                for index in 0..100 {
                    cx.keyed(index as u64, |cx| {
                        text(cx, "Unrelated text");
                    });
                }
                if self.present {
                    shader(cx, &EFFECT).width(32.).height(32.);
                }
            });
        }
    }
    let mut source = Source::new(Demo { present: true });
    let mut text = TextContext::new();
    source
        .render_frame(&mut Scene::new(), &mut text, (600, 2200), 1.)
        .unwrap();
    assert_eq!(stats(&source).shader_visits, 1);
    source.update(|view| view.present = false);
    source
        .render_frame(&mut Scene::new(), &mut text, (600, 2200), 1.)
        .unwrap();
    assert_eq!(stats(&source).shader_visits, 0);
    assert!(source.shader_diagnostics().next().is_none());
}

#[test]
fn unrelated_leaf_paint_does_not_rebuild_selectable_paragraphs() {
    let mut s = Source::new(Form::new(1));
    s.update(|view| view.selectable = true);
    s.set_reduced_motion(true);
    let mut text = TextContext::new();
    frame(&mut s, &mut text);
    assert!(stats(&s).selection_visits > 0);
    let target = s
        .semantics()
        .node_by_role(SemanticRole::CheckBox, "Unrelated toggle", None)
        .unwrap()
        .id;
    assert!(s.handle_semantic_action(SemanticAction::Click { target }));
    frame(&mut s, &mut text);
    assert!(s.view().checked);
    assert_eq!(stats(&s).layout_runs, 0);
    assert_eq!(stats(&s).selection_visits, 0);
}

#[test]
fn scroll_feedback_uses_only_scroll_ports_and_clears_after_disabling_scroll() {
    struct Demo {
        checked: bool,
        scroll: bool,
    }
    impl HostView for Demo {
        #[component]
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx).children(|cx| {
                checkbox(cx, "Toggle", &mut self.checked);
                column(cx)
                    .height(120.)
                    .scroll_y(self.scroll)
                    .children(|cx| {
                        for index in 0..200_u64 {
                            cx.keyed(index, |cx| {
                                text!(cx, "Row {index}");
                            });
                        }
                    });
            });
        }
    }
    let mut s = Source::new(Demo {
        checked: false,
        scroll: true,
    });
    s.set_reduced_motion(true);
    let mut text = TextContext::new();
    s.render_frame(&mut Scene::new(), &mut text, (600, 600), 1.)
        .unwrap();
    assert_eq!(stats(&s).scroll_visits, 1);
    let before = s.batch_stats().scroll_viewport_visits;
    let target = s
        .semantics()
        .node_by_role(SemanticRole::CheckBox, "Toggle", None)
        .unwrap()
        .id;
    assert!(s.handle_semantic_action(SemanticAction::Click { target }));
    s.render_frame(&mut Scene::new(), &mut text, (600, 600), 1.)
        .unwrap();
    assert_eq!(s.batch_stats().scroll_viewport_visits - before, 1);
    assert_eq!(stats(&s).scroll_visits, 1);
    assert_eq!(stats(&s).layout_runs, 0);
    let port = s
        .placed_nodes()
        .iter()
        .find(|p| p.scroll.scrollable[1])
        .unwrap();
    let port_id = port.node_id;
    let [x, y, ..] = port.scroll.port;
    assert!(
        s.handle_event(UiEvent::Wheel(plico_renderer::WheelEvent {
            position: plico_renderer::Point {
                x: f64::from(x + 2.),
                y: f64::from(y + 2.)
            },
            delta_x: 0.,
            delta_y: 32.,
            delta_mode: plico_renderer::WheelDeltaMode::Pixel,
            phase: plico_renderer::GesturePhase::Changed,
            modifiers: Default::default(),
        }))
        .handled
    );
    s.render_frame(&mut Scene::new(), &mut text, (600, 600), 1.)
        .unwrap();
    let offset = |source: &Source<Demo>| {
        source
            .placed_nodes()
            .iter()
            .find(|p| p.node_id == port_id)
            .unwrap()
            .scroll
            .offset[1]
    };
    assert_eq!(offset(&s), 32.);
    s.update(|view| view.scroll = false);
    s.render_frame(&mut Scene::new(), &mut text, (600, 600), 1.)
        .unwrap();
    assert_eq!(offset(&s), 0.);
    assert_eq!(stats(&s).scroll_visits, 0);
    let before = s.batch_stats().scroll_viewport_visits;
    s.request_rebuild();
    s.render_frame(&mut Scene::new(), &mut text, (600, 600), 1.)
        .unwrap();
    assert_eq!(s.batch_stats().scroll_viewport_visits, before);
}

#[test]
fn geometry_alignment_only_visits_controls_and_reuses_metrics_without_origin_drift() {
    let mut s = Source::new(Form::new(20));
    s.set_reduced_motion(true);
    let mut text = TextContext::new();
    frame(&mut s, &mut text);
    assert_eq!(stats(&s).control_metric_builds, 1);
    let origin = s
        .placed_nodes()
        .iter()
        .find(|n| n.paint.text.as_deref() == Some("Unrelated toggle"))
        .unwrap()
        .content_origin;
    for _ in 0..3 {
        s.update(|view| view.offset += 40.);
        frame(&mut s, &mut text);
        assert_eq!(stats(&s).control_align_checks, 1);
        assert_eq!(stats(&s).input_align_checks, 20);
        assert_eq!(stats(&s).control_metric_builds, 0);
        assert_eq!(stats(&s).control_metric_reuses, 1);
    }
    let next = s
        .placed_nodes()
        .iter()
        .find(|n| n.paint.text.as_deref() == Some("Unrelated toggle"))
        .unwrap()
        .content_origin;
    assert_eq!(next[0], origin[0]);
    assert!((next[1] - origin[1] - 120.).abs() < 0.01);
    s.update(|view| view.dark = true);
    frame(&mut s, &mut text);
    assert_eq!(stats(&s).control_metric_builds, 1);
    text.clear_caches();
    s.update(|view| view.offset += 1.);
    frame(&mut s, &mut text);
    assert_eq!(stats(&s).control_metric_builds, 1);
}

#[derive(Clone)]
struct Controls {
    visible: bool,
    label: &'static str,
    width: f32,
    font: u16,
    checked: bool,
}
impl HostView for Controls {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        column(cx).children(|cx| {
            if self.visible {
                checkbox(cx, self.label, &mut self.checked)
                    .width(self.width)
                    .font_size(self.font);
            }
        });
    }
}
#[test]
fn control_metric_invalidation_matches_fresh_layout_and_cleans_unmounted_membership() {
    let mut s = Source::new(Controls {
        visible: true,
        label: "A label that wraps when the control becomes narrow",
        width: 300.,
        font: 14,
        checked: false,
    });
    s.set_reduced_motion(true);
    let mut text = TextContext::new();
    let draw = |s: &mut Source<Controls>, text: &mut TextContext| {
        s.render_frame(&mut Scene::new(), text, (600, 600), 1.)
            .unwrap();
    };
    draw(&mut s, &mut text);
    for change in 0..3 {
        match change {
            0 => s.update(|view| view.width = 120.),
            1 => s.update(|view| view.font = 24),
            _ => s.update(|view| view.label = "New label"),
        }
        draw(&mut s, &mut text);
        assert_eq!(stats(&s).control_metric_builds, 1);
        let mut fresh = Source::new(s.view().clone());
        fresh.set_reduced_motion(true);
        draw(&mut fresh, &mut text);
        let actual = s
            .placed_nodes()
            .iter()
            .find(|n| n.paint.text.as_deref() == Some(s.view().label))
            .unwrap();
        let expected = fresh
            .placed_nodes()
            .iter()
            .find(|n| n.paint.text.as_deref() == Some(s.view().label))
            .unwrap();
        assert_eq!(actual.rect, expected.rect);
        assert_eq!(actual.content_origin, expected.content_origin);
        assert_eq!(actual.content_size, expected.content_size);
    }
    s.update(|view| view.visible = false);
    draw(&mut s, &mut text);
    assert_eq!(stats(&s).control_align_checks, 0);
    assert_eq!(stats(&s).control_metric_reuses, 0);
    s.update(|view| view.visible = true);
    draw(&mut s, &mut text);
    assert_eq!(stats(&s).control_align_checks, 1);
    assert_eq!(stats(&s).control_metric_builds, 1);
}

#[test]
fn shader_diagnostics_follow_asset_path_changes_and_recover() {
    struct Demo {
        path: &'static str,
        valid: bool,
    }
    impl HostView for Demo {
        #[component]
        fn show(&mut self, cx: &mut UiContext<'_>) {
            let code = if self.valid {
                "fn plico_effect(uv: vec2f) -> vec4f { return vec4f(uv, 0., 1.); }"
            } else {
                "invalid WGSL"
            };
            let asset = ShaderAsset::new(code).with_source_path(self.path);
            shader(cx, &asset).width(32.).height(32.);
        }
    }
    let mut source = Source::new(Demo {
        path: "effects/first.wgsl",
        valid: false,
    });
    let mut text = TextContext::new();
    for path in ["effects/first.wgsl", "effects/second.wgsl"] {
        source.update(|view| view.path = path);
        source
            .render_frame(&mut Scene::new(), &mut text, (100, 100), 1.)
            .unwrap();
        let errors: Vec<_> = source.shader_diagnostics().collect();
        assert_eq!(errors.len(), 1);
        assert!(errors[0].starts_with(&format!("{path}: ")), "{}", errors[0]);
    }
    source.update(|view| view.valid = true);
    source
        .render_frame(&mut Scene::new(), &mut text, (100, 100), 1.)
        .unwrap();
    assert!(source.shader_diagnostics().next().is_none());
}
